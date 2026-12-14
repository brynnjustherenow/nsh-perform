//! Runtime bridge between NSH reactive component trees and `liveactivity` /
//! [`SimulatorBackend`], plus the engine-global detached Live Activity host
//! store (`start_live_activity` / TSX `startLiveActivity`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU64, Ordering};

use nsh_core::element::CallbackHandle;
use nsh_core::prelude::*;

use super::ir::{ActivityScene, CompiledActivity, StructuralKey, compile_scene};
use super::simulator::{SimulatorEvent, shared_simulator};
use super::types::{
    LiveActivityActionEvent, LiveActivityErrorEvent, LiveActivityPhase, LiveActivityStateEvent,
    LiveActivitySummary, LiveAndroidVisibility, LiveCapabilitiesInfo, LiveEndPolicy, LiveFallback,
    LivePermissionKind, LivePermissionsInfo, LivePushTokenEvent,
};

#[cfg(not(target_arch = "wasm32"))]
use liveactivity::{
    ActivityState, AndroidOptions, AndroidVisibility, Backend, Event as LaEvent, FeatureSupport,
    IosOptions, LayoutEndInput, LayoutPush, LayoutReplaceInput, LayoutSnapshot, LayoutStartInput,
    LayoutUpdateInput, LiveActivity as NativeLiveActivity, PermissionKind, PermissionState,
};

// ---- Simulator mode preference --------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
static SIMULATOR_MODE: AtomicBool = AtomicBool::new(false);
static PREVIEW_MOUNTED_COUNT: AtomicU64 = AtomicU64::new(0);

/// Explicitly enables or disables the interactive [`SimulatorBackend`].
///
/// On `wasm32`, simulator mode is always on. On Desktop (`macos`/`windows`/
/// `linux`), mounting `<LiveActivityPreview />` also enables the simulator
/// automatically so components work interactively without an iPhone.
pub fn set_simulator_mode(enabled: bool) {
    #[cfg(target_arch = "wasm32")]
    let _ = enabled;
    #[cfg(not(target_arch = "wasm32"))]
    SIMULATOR_MODE.store(enabled, Ordering::Relaxed);
}

/// Whether the runtime currently routes Live Activity commands to [`SimulatorBackend`].
pub fn is_simulator_active(force_simulator: Option<bool>) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = force_simulator;
        true
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(explicit) = force_simulator {
            return explicit;
        }
        SIMULATOR_MODE.load(Ordering::Relaxed) || PREVIEW_MOUNTED_COUNT.load(Ordering::Relaxed) > 0
    }
}

pub(crate) fn preview_mounted() {
    PREVIEW_MOUNTED_COUNT.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn preview_unmounted() {
    PREVIEW_MOUNTED_COUNT.fetch_sub(1, Ordering::Relaxed);
}

// ---- Detached session options & store (per NSH engine) --------------------

/// Options for starting a detached Live Activity via [`start_live_activity`]
/// (or TSX `startLiveActivity({ activityKey, render, ... })`).
#[derive(Clone)]
pub struct LiveActivityStartOptions {
    /// Application activity key (`^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$`).
    pub activity_key: SharedString,
    /// Optional Lock Screen background tint (color name, hex, or semantic token).
    pub background: Option<SharedString>,
    /// Optional Dynamic Island keyline tint.
    pub keyline: Option<SharedString>,
    /// Optional deep-link URL opened when tapping the activity.
    pub url: Option<SharedString>,
    /// Dismissal behavior when the activity ends.
    pub end_policy: LiveEndPolicy,
    /// Fallback behavior when native presentation is unavailable.
    pub fallback: LiveFallback,
    /// Optional staleness timestamp in epoch milliseconds.
    pub stale_at: Option<u64>,
    /// Optional relevance score (iOS Dynamic Island ordering priority).
    pub relevance: Option<f64>,
    /// Ask iOS ActivityKit for a per-activity APNs push token.
    pub push_token: bool,
    /// Ask iOS 18+ for a transient Dynamic Island activity.
    pub transient: bool,
    /// Android lock screen notification visibility.
    pub android_visibility: LiveAndroidVisibility,
    /// Force simulator backend (`Some(true)`), force native (`Some(false)`), or auto (`None`).
    pub simulator: Option<bool>,
    /// Called when lifecycle state changes (`active`, `stale`, `ended`, `dismissed`, ...).
    pub on_state_change: Option<Rc<dyn Fn(LiveActivityStateEvent)>>,
    /// Called when any `Button` or `Toggle` inside the Live Activity is activated.
    pub on_action: Option<Rc<dyn Fn(LiveActivityActionEvent)>>,
    /// Called when compilation or backend calls report an error.
    pub on_error: Option<Rc<dyn Fn(LiveActivityErrorEvent)>>,
    /// Called when iOS ActivityKit issues an APNs push token.
    pub on_push_token: Option<Rc<dyn Fn(LivePushTokenEvent)>>,
}

impl std::fmt::Debug for LiveActivityStartOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveActivityStartOptions")
            .field("activity_key", &self.activity_key)
            .field("keyline", &self.keyline)
            .field("url", &self.url)
            .field("end_policy", &self.end_policy)
            .field("simulator", &self.simulator)
            .finish()
    }
}

impl LiveActivityStartOptions {
    /// Creates options for a Live Activity keyed by `activity_key`.
    pub fn new(activity_key: impl Into<SharedString>) -> Self {
        Self {
            activity_key: activity_key.into(),
            background: None,
            keyline: None,
            url: None,
            end_policy: LiveEndPolicy::Default,
            fallback: LiveFallback::Notification,
            stale_at: None,
            relevance: None,
            push_token: false,
            transient: false,
            android_visibility: LiveAndroidVisibility::Private,
            simulator: None,
            on_state_change: None,
            on_action: None,
            on_error: None,
            on_push_token: None,
        }
    }

    /// Sets the Lock Screen background tint.
    pub fn background(mut self, color: impl Into<SharedString>) -> Self {
        self.background = Some(color.into());
        self
    }

    /// Sets the Dynamic Island keyline tint.
    pub fn keyline(mut self, color: impl Into<SharedString>) -> Self {
        self.keyline = Some(color.into());
        self
    }

    /// Sets the deep-link URL opened when tapping the activity.
    pub fn url(mut self, url: impl Into<SharedString>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Sets the end policy (`Default` or `Immediate`).
    pub fn end_policy(mut self, policy: LiveEndPolicy) -> Self {
        self.end_policy = policy;
        self
    }

    /// Sets the fallback mode when native Live Activity promotion is unavailable.
    pub fn fallback(mut self, fallback: LiveFallback) -> Self {
        self.fallback = fallback;
        self
    }

    /// Sets the staleness epoch-millisecond timestamp.
    pub fn stale_at(mut self, at_ms: u64) -> Self {
        self.stale_at = Some(at_ms);
        self
    }

    /// Sets the relevance score (higher wins the Dynamic Island slot).
    pub fn relevance(mut self, score: f64) -> Self {
        self.relevance = Some(score);
        self
    }

    /// Requests an APNs push token for this activity on iOS.
    pub fn push_token(mut self, enable: bool) -> Self {
        self.push_token = enable;
        self
    }

    /// Requests a transient Dynamic Island presentation on iOS 18+.
    pub fn transient(mut self, enable: bool) -> Self {
        self.transient = enable;
        self
    }

    /// Sets Android notification lock-screen visibility.
    pub fn android_visibility(mut self, visibility: LiveAndroidVisibility) -> Self {
        self.android_visibility = visibility;
        self
    }

    /// Overrides whether to use [`SimulatorBackend`].
    pub fn simulator(mut self, enabled: bool) -> Self {
        self.simulator = Some(enabled);
        self
    }

    /// Registers a lifecycle state change listener.
    pub fn on_state_change(mut self, cb: impl Fn(LiveActivityStateEvent) + 'static) -> Self {
        self.on_state_change = Some(Rc::new(cb));
        self
    }

    /// Registers an interactive button/toggle action listener.
    pub fn on_action(mut self, cb: impl Fn(LiveActivityActionEvent) + 'static) -> Self {
        self.on_action = Some(Rc::new(cb));
        self
    }

    /// Registers an error listener.
    pub fn on_error(mut self, cb: impl Fn(LiveActivityErrorEvent) + 'static) -> Self {
        self.on_error = Some(Rc::new(cb));
        self
    }

    /// Registers an iOS push token listener.
    pub fn on_push_token(mut self, cb: impl Fn(LivePushTokenEvent) + 'static) -> Self {
        self.on_push_token = Some(Rc::new(cb));
        self
    }
}

/// Detached render payload held inside [`HostEntry`].
#[derive(Clone)]
pub enum RenderFactory {
    /// A TSX function `() => JSX.Element`, executed inside an isolated NSH
    /// reactive root via `Renderer::__js_fn`.
    Js(Rc<dyn CallbackHandle>),
    /// A Rust closure returning an `IntoElement` subtree.
    Rust(Rc<dyn Fn() -> nsh_core::element::AnyElement>),
}

/// One active detached Live Activity entry rendered by `<LiveActivityHost />`.
#[derive(Clone)]
pub struct HostEntry {
    pub slot_id: u64,
    pub activity_key: SharedString,
    pub options: LiveActivityStartOptions,
    pub render: RenderFactory,
    pub end_override: Rc<Cell<Option<LiveEndPolicy>>>,
    pub last_id: Rc<RefCell<Option<SharedString>>>,
}

impl PartialEq for HostEntry {
    fn eq(&self, other: &Self) -> bool {
        self.slot_id == other.slot_id
    }
}

/// Per-engine global registry of detached Live Activities started via
/// `startLiveActivity` / `start_live_activity`.
#[derive(Default)]
pub struct LiveActivityHostStore {
    next_slot: Cell<u64>,
    pub entries: RefCell<Vec<HostEntry>>,
    pub version: Cell<u64>,
    /// How many `<LiveActivityHost />` instances are mounted in this engine.
    pub host_mounts: Cell<u32>,
}

impl Clone for LiveActivityHostStore {
    fn clone(&self) -> Self {
        Self {
            next_slot: Cell::new(self.next_slot.get()),
            entries: RefCell::new(self.entries.borrow().clone()),
            version: Cell::new(self.version.get()),
            host_mounts: Cell::new(self.host_mounts.get()),
        }
    }
}

pub(crate) fn host_store_signal() -> Signal<LiveActivityHostStore> {
    global::<LiveActivityHostStore>()
}

/// Starts a detached Live Activity from Rust using a reactive render closure.
///
/// Mount `<LiveActivityHost />` (or `<LiveActivityPreview />`) once at your app
/// root; navigating between pages will never unmount or interrupt the activity.
pub fn start_live_activity<E: IntoElement + 'static>(
    options: LiveActivityStartOptions,
    render: impl Fn() -> E + 'static,
) -> LiveActivityHandle {
    let factory = RenderFactory::Rust(Rc::new(move || render().into_element()));
    register_host_entry(options, factory)
}

/// Internal entry point shared by both Rust [`start_live_activity`] and TSX `startLiveActivity`.
pub(crate) fn register_host_entry(
    options: LiveActivityStartOptions,
    render: RenderFactory,
) -> LiveActivityHandle {
    let store_sig = host_store_signal();
    let activity_key = options.activity_key.clone();
    let last_id = Rc::new(RefCell::new(None));
    let end_override = Rc::new(Cell::new(None));

    let slot_id = store_sig.with(|store| {
        let next = store.next_slot.get() + 1;
        store.next_slot.set(next);
        let mut entries = store.entries.borrow_mut();
        // Replace any existing detached activity with the same key cleanly.
        entries.retain(|e| e.activity_key != activity_key);
        entries.push(HostEntry {
            slot_id: next,
            activity_key: activity_key.clone(),
            options,
            render,
            end_override: end_override.clone(),
            last_id: last_id.clone(),
        });
        if store.host_mounts.get() == 0 {
            log::warn!(
                "nsh-perform/live-activity: started `{activity_key}` before any <LiveActivityHost /> or <LiveActivityPreview /> was mounted; mount one once at your app root so the reactive Live Activity tree can execute."
            );
        }
        next
    });
    store_sig.update(|s| {
        s.version.set(s.version.get().wrapping_add(1));
    });

    LiveActivityHandle {
        slot_id,
        activity_key,
        last_id,
        end_override,
    }
}

/// Ends and disposes a detached Live Activity by `activity_key`, and ends what the
/// platform still shows under that key — also an activity a previous run of the app
/// left (the app was killed while it was up, and iOS keeps drawing it). So an app
/// calls this once at startup for each of its keys. Returns whether anything was ended.
pub async fn end_live_activity(activity_key: &str, policy: Option<LiveEndPolicy>) -> bool {
    let store_sig = host_store_signal();
    let removed = store_sig.with(|store| {
        let mut entries = store.entries.borrow_mut();
        if let Some(pos) = entries
            .iter()
            .position(|e| e.activity_key.as_str() == activity_key)
        {
            if let Some(p) = policy {
                entries[pos].end_override.set(Some(p));
            }
            entries.remove(pos);
            true
        } else {
            false
        }
    });
    if removed {
        store_sig.update(|s| {
            s.version.set(s.version.get().wrapping_add(1));
        });
    }
    let orphans =
        end_shown_activities(activity_key, policy == Some(LiveEndPolicy::Immediate)).await;
    removed || orphans > 0
}

/// Ends every Live Activity the platform still shows under `activity_key`, whether or
/// not this engine started it, and returns how many were running and are now ended.
///
/// An activity outlives the app that started it: the system draws it, so it is still
/// there after the app was killed while it showed — a clock that went on counting, a
/// "recording" that is not. [`end_live_activity`] calls this; an app calls that at
/// startup, and the controller calls this when a start under a taken key answers
/// `CONFLICT` ([`LiveActivityController::do_start`]).
pub async fn end_shown_activities(activity_key: &str, immediate: bool) -> usize {
    let mut ended = 0;
    if is_simulator_active(None) {
        let sim = shared_simulator();
        let ids: Vec<String> = sim
            .snapshot_activities()
            .into_iter()
            .filter(|activity| {
                activity.activity_key == activity_key
                    && !matches!(
                        activity.state,
                        LiveActivityPhase::Ended | LiveActivityPhase::Dismissed
                    )
            })
            .map(|activity| activity.id)
            .collect();
        for id in ids {
            if sim.sim_end_layout(&id, immediate).is_ok() {
                ended += 1;
            }
        }
        return ended;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Ok(native) = NativeLiveActivity::builder().build() else {
            return ended;
        };
        let Ok(records) = native.list_layout().await else {
            return ended;
        };
        for record in records {
            if record.activity_key != activity_key
                || matches!(
                    record.state,
                    ActivityState::Ended | ActivityState::Dismissed
                )
            {
                continue;
            }
            let input = if immediate {
                LayoutEndInput::immediate(&record.id)
            } else {
                LayoutEndInput::new(&record.id)
            };
            if native.end_layout(input).await.is_ok() {
                ended += 1;
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (activity_key, immediate);
    ended
}

/// Handle returned by [`start_live_activity`] / TSX `startLiveActivity`.
///
/// Calling [`end`](Self::end) ends the Live Activity on the platform and
/// disposes its isolated reactive root (`signal`/`computed`/`effect`).
#[derive(Clone)]
pub struct LiveActivityHandle {
    pub(crate) slot_id: u64,
    pub(crate) activity_key: SharedString,
    pub(crate) last_id: Rc<RefCell<Option<SharedString>>>,
    pub(crate) end_override: Rc<Cell<Option<LiveEndPolicy>>>,
}

impl LiveActivityHandle {
    /// Application activity key.
    pub fn activity_key(&self) -> SharedString {
        self.activity_key.clone()
    }

    /// Latest backend activity handle once started.
    pub fn id(&self) -> Option<SharedString> {
        self.last_id.borrow().clone()
    }

    /// Ends the Live Activity and disposes its reactive render root.
    pub fn end(&self, policy: Option<LiveEndPolicy>) -> bool {
        if let Some(p) = policy {
            self.end_override.set(Some(p));
        }
        let store_sig = host_store_signal();
        let removed = store_sig.with(|store| {
            let mut entries = store.entries.borrow_mut();
            if let Some(pos) = entries.iter().position(|e| e.slot_id == self.slot_id) {
                entries.remove(pos);
                true
            } else {
                false
            }
        });
        if removed {
            store_sig.update(|s| {
                s.version.set(s.version.get().wrapping_add(1));
            });
        }
        removed
    }

    /// Returns the pretty-printed `liveactivity` JSON contract when running on
    /// [`SimulatorBackend`].
    pub fn json(&self) -> Option<String> {
        shared_simulator().inspect_json(Some(self.activity_key.as_str()))
    }
}

// ---- Live Activity Engine Session Controller ------------------------------

/// Internal state of one mounted [`ActivityScene`] driving either native
/// `liveactivity` or [`SimulatorBackend`].
struct SessionState {
    activity_id: Option<String>,
    revision: u64,
    last_structure: Option<StructuralKey>,
    last_values: Option<std::collections::BTreeMap<String, activitykit::Value>>,
    phase: LiveActivityPhase,
    ended: bool,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            activity_id: None,
            revision: 0,
            last_structure: None,
            last_values: None,
            phase: LiveActivityPhase::Idle,
            ended: false,
        }
    }
}

/// Active backend connection owned by one Live Activity session.
enum ActiveClient {
    Simulator(std::sync::Arc<super::simulator::SimulatorBackend>),
    #[cfg(not(target_arch = "wasm32"))]
    Native(NativeLiveActivity),
}

/// Coordinates compiling an [`ActivityScene`] and synchronizing it with the
/// active backend (`liveactivity` on iOS/Android/Desktop or `SimulatorBackend`
/// on Web/Preview) inside the current NSH reactive `Owner`.
pub struct LiveActivityController {
    scene: Rc<ActivityScene>,
    options: LiveActivityStartOptions,
    last_id_slot: Option<Rc<RefCell<Option<SharedString>>>>,
    end_override: Option<Rc<Cell<Option<LiveEndPolicy>>>>,
    state: Rc<RefCell<SessionState>>,
    client: Rc<ActiveClient>,
}

impl LiveActivityController {
    /// Attaches a controller inside the current NSH reactive `Owner`.
    ///
    /// Automatically:
    /// - subscribes to backend events (`Event::Action`, `Event::State`, `Event::PushToken`) on the engine thread,
    /// - watches `scene.version` and coalesces changes into `start_layout` / `update_layout` / `replace_layout`,
    /// - calls `end_layout` on owner cleanup.
    pub fn attach(
        scene: Rc<ActivityScene>,
        options: LiveActivityStartOptions,
        active: impl Fn() -> bool + 'static,
        last_id_slot: Option<Rc<RefCell<Option<SharedString>>>>,
        end_override: Option<Rc<Cell<Option<LiveEndPolicy>>>>,
    ) {
        scene.set_root_options(
            options.background.as_ref().map(|s| s.to_string()),
            options.keyline.as_ref().map(|s| s.to_string()),
            options.url.as_ref().map(|s| s.to_string()),
        );

        let use_sim = is_simulator_active(options.simulator);
        let state = Rc::new(RefCell::new(SessionState::default()));

        let client = if use_sim {
            let sim = shared_simulator();
            let rx = sim.subscribe_events();
            Self::spawn_sim_event_pump(rx, scene.clone(), options.clone(), state.clone());
            Rc::new(ActiveClient::Simulator(sim))
        } else {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let (tx, rx) = activitykit::async_channel::unbounded::<LaEvent>();
                match NativeLiveActivity::builder()
                    .event_sink(move |ev: LaEvent| {
                        let _ = tx.try_send(ev);
                    })
                    .build()
                {
                    Ok(native) => {
                        Self::spawn_native_event_pump(
                            rx,
                            scene.clone(),
                            options.clone(),
                            state.clone(),
                        );
                        Rc::new(ActiveClient::Native(native))
                    }
                    Err(err) => {
                        if let Some(ref on_err) = options.on_error {
                            on_err(LiveActivityErrorEvent {
                                activity_key: options.activity_key.clone(),
                                code: SharedString::from(err.code.clone()),
                                message: SharedString::from(err.message.clone()),
                            });
                        }
                        // Fall back cleanly to simulator-free disabled state without panicking.
                        let sim = shared_simulator();
                        Rc::new(ActiveClient::Simulator(sim))
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                let sim = shared_simulator();
                let rx = sim.subscribe_events();
                Self::spawn_sim_event_pump(rx, scene.clone(), options.clone(), state.clone());
                Rc::new(ActiveClient::Simulator(sim))
            }
        };

        let controller = Rc::new(Self {
            scene: scene.clone(),
            options: options.clone(),
            last_id_slot,
            end_override,
            state,
            client,
        });

        // Serialized, coalescing sync pump owned by the component (never cancelled by
        // effect re-runs): drains bursts within the same tick into a single backend call.
        let (sync_tx, sync_rx) = activitykit::async_channel::unbounded::<()>();
        let active_fn = Rc::new(active);

        let ctrl_pump = controller.clone();
        let active_pump = active_fn.clone();
        spawn(async move {
            while sync_rx.recv().await.is_ok() {
                while sync_rx.try_recv().is_ok() {}
                if active_pump() {
                    ctrl_pump.sync_active().await;
                } else {
                    ctrl_pump.sync_end(None).await;
                }
            }
        });

        let scene_eff = controller.scene.clone();
        let active_eff = active_fn;
        effect(move || {
            let _ = active_eff();
            let _ = scene_eff.version.get();
            let _ = sync_tx.try_send(());
        });

        // Cleanly end the Live Activity when its host slot or component unmounts.
        let ctrl_drop = controller;
        cleanup(move || {
            let policy = ctrl_drop.end_override.as_ref().and_then(|c| c.get());
            ctrl_drop.end_sync_on_cleanup(policy);
        });
    }

    fn spawn_sim_event_pump(
        rx: activitykit::async_channel::Receiver<SimulatorEvent>,
        scene: Rc<ActivityScene>,
        options: LiveActivityStartOptions,
        state: Rc<RefCell<SessionState>>,
    ) {
        spawn(async move {
            while let Ok(ev) = rx.recv().await {
                match ev {
                    SimulatorEvent::Action {
                        activity_id,
                        activity_key,
                        action_id,
                        on,
                    } if activity_key.as_str() == options.activity_key.as_str() => {
                        scene.dispatch_action(&action_id, on);
                        if let Some(ref cb) = options.on_action {
                            cb(LiveActivityActionEvent {
                                activity_key: SharedString::from(activity_key),
                                activity_id: SharedString::from(activity_id),
                                action_id: SharedString::from(action_id),
                                on,
                            });
                        }
                    }
                    SimulatorEvent::State {
                        activity_id,
                        activity_key,
                        state: phase,
                    } if activity_key.as_str() == options.activity_key.as_str() => {
                        let rev = {
                            let mut st = state.borrow_mut();
                            st.phase = phase;
                            st.revision
                        };
                        if let Some(ref cb) = options.on_state_change {
                            cb(LiveActivityStateEvent {
                                activity_key: SharedString::from(activity_key),
                                activity_id: Some(SharedString::from(activity_id)),
                                state: phase,
                                revision: rev,
                            });
                        }
                    }
                    _ => {}
                }
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn spawn_native_event_pump(
        rx: activitykit::async_channel::Receiver<LaEvent>,
        scene: Rc<ActivityScene>,
        options: LiveActivityStartOptions,
        state: Rc<RefCell<SessionState>>,
    ) {
        spawn(async move {
            while let Ok(ev) = rx.recv().await {
                match ev {
                    LaEvent::Action(tap) => {
                        let matches_key = tap.activity_key.as_deref()
                            == Some(options.activity_key.as_str())
                            || state.borrow().activity_id.as_deref()
                                == Some(tap.activity_id.as_str());
                        if matches_key {
                            scene.dispatch_action(&tap.action_id, tap.on);
                            if let Some(ref cb) = options.on_action {
                                cb(LiveActivityActionEvent {
                                    activity_key: options.activity_key.clone(),
                                    activity_id: SharedString::from(tap.activity_id),
                                    action_id: SharedString::from(tap.action_id),
                                    on: tap.on,
                                });
                            }
                        }
                    }
                    LaEvent::State(change) => {
                        let matches_key = change.activity_key.as_deref()
                            == Some(options.activity_key.as_str())
                            || state.borrow().activity_id.as_deref()
                                == Some(change.activity_id.as_str());
                        if matches_key {
                            let phase = map_la_state(change.state);
                            let rev = {
                                let mut st = state.borrow_mut();
                                st.phase = phase;
                                st.revision
                            };
                            if let Some(ref cb) = options.on_state_change {
                                cb(LiveActivityStateEvent {
                                    activity_key: options.activity_key.clone(),
                                    activity_id: Some(SharedString::from(change.activity_id)),
                                    state: phase,
                                    revision: rev,
                                });
                            }
                        }
                    }
                    LaEvent::PushToken(tok) => {
                        if let Some(ref cb) = options.on_push_token {
                            cb(LivePushTokenEvent {
                                activity_key: tok.activity_key.map(SharedString::from),
                                activity_id: Some(SharedString::from(tok.activity_id)),
                                token: SharedString::from(tok.token),
                                push_to_start: false,
                            });
                        }
                    }
                    LaEvent::PushToStartToken(tok) => {
                        if let Some(ref cb) = options.on_push_token {
                            cb(LivePushTokenEvent {
                                activity_key: None,
                                activity_id: None,
                                token: SharedString::from(tok.token),
                                push_to_start: true,
                            });
                        }
                    }
                    _ => {}
                }
            }
        });
    }

    async fn sync_active(&self) {
        if !self.scene.has_lock_screen() {
            // Child components may still be mounting in the initial JS commit.
            return;
        }
        let compiled = match compile_scene(self.options.activity_key.as_str(), &self.scene) {
            Ok(c) => c,
            Err(err) => {
                log::warn!(
                    "nsh-perform/live-activity: failed to compile `{}`: {}",
                    self.options.activity_key,
                    err
                );
                if let Some(ref on_err) = self.options.on_error {
                    on_err(LiveActivityErrorEvent {
                        activity_key: self.options.activity_key.clone(),
                        code: SharedString::from(err.code),
                        message: SharedString::from(err.message),
                    });
                }
                return;
            }
        };

        let existing = {
            let st = self.state.borrow();
            (
                st.activity_id.clone(),
                st.revision,
                st.last_structure.clone(),
                st.last_values.clone(),
            )
        };

        match existing {
            (None, _, _, _) => {
                self.do_start(compiled).await;
            }
            (Some(id), rev, Some(prev_struct), Some(prev_vals)) => {
                if prev_struct == compiled.structure {
                    if prev_vals == compiled.values {
                        return;
                    }
                    self.do_update(&id, rev + 1, compiled).await;
                } else {
                    self.do_replace(&id, rev + 1, compiled).await;
                }
            }
            (Some(id), rev, _, _) => {
                self.do_replace(&id, rev + 1, compiled).await;
            }
        }
    }

    async fn do_start(&self, compiled: CompiledActivity) {
        match &*self.client {
            ActiveClient::Simulator(sim) => {
                match sim.sim_start_layout(
                    self.options.activity_key.to_string(),
                    compiled.layout,
                    compiled.styles,
                    compiled.values.clone(),
                    0,
                    self.options.stale_at,
                ) {
                    Ok(act) => {
                        let mut st = self.state.borrow_mut();
                        st.activity_id = Some(act.id.clone());
                        st.revision = act.revision;
                        st.last_structure = Some(compiled.structure);
                        st.last_values = Some(compiled.values);
                        st.phase = LiveActivityPhase::Active;
                        st.ended = false;
                        if let Some(ref slot) = self.last_id_slot {
                            *slot.borrow_mut() = Some(SharedString::from(act.id));
                        }
                    }
                    Err((code, msg)) => self.report_error(&code, &msg),
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            ActiveClient::Native(native) => {
                // The key may be taken by an activity this engine did not start: one that an
                // earlier run of the app left showing. End what is shown under the key and start
                // over, once.
                let outcome = match native.start_layout(self.start_input(&compiled)).await {
                    Ok(record) => Ok(record),
                    Err(err) if err.code == "CONFLICT" => {
                        end_shown_activities(self.options.activity_key.as_str(), true).await;
                        native.start_layout(self.start_input(&compiled)).await
                    }
                    Err(err) => Err(err),
                };
                match outcome {
                    Ok(record) => {
                        let phase = map_la_state(record.state);
                        let mut st = self.state.borrow_mut();
                        st.activity_id = Some(record.id.clone());
                        st.revision = record.snapshot.revision;
                        st.last_structure = Some(compiled.structure);
                        st.last_values = Some(compiled.values);
                        st.phase = phase;
                        st.ended = false;
                        if let Some(ref slot) = self.last_id_slot {
                            *slot.borrow_mut() = Some(SharedString::from(record.id.clone()));
                        }
                        drop(st);
                        if let Some(ref cb) = self.options.on_state_change {
                            cb(LiveActivityStateEvent {
                                activity_key: self.options.activity_key.clone(),
                                activity_id: Some(SharedString::from(record.id)),
                                state: phase,
                                revision: record.snapshot.revision,
                            });
                        }
                    }
                    Err(err) => {
                        if err.code == "UNSUPPORTED_PLATFORM" {
                            self.state.borrow_mut().phase = LiveActivityPhase::Unsupported;
                        }
                        self.report_error(&err.code, &err.message);
                    }
                }
            }
        }
    }

    /// The start request for a compiled tree, as this activity's options ask for it.
    #[cfg(not(target_arch = "wasm32"))]
    fn start_input(&self, compiled: &CompiledActivity) -> LayoutStartInput {
        let mut snap = LayoutSnapshot::new(0, compiled.values.clone());
        snap.stale_at = self.options.stale_at;
        snap.relevance = self.options.relevance;

        let mut input = LayoutStartInput::new(
            self.options.activity_key.as_str(),
            compiled.layout.clone(),
            snap,
        );
        input.fallback = super::simulator::map_fallback(self.options.fallback);
        if !compiled.styles.is_empty() {
            input.styles = Some(compiled.styles.clone());
        }
        if self.options.push_token {
            input.push = Some(LayoutPush::Token);
        }
        if self.options.transient {
            input.ios = Some(IosOptions::new(true));
        }
        input.android = Some(AndroidOptions::new(match self.options.android_visibility {
            LiveAndroidVisibility::Public => AndroidVisibility::Public,
            LiveAndroidVisibility::Private => AndroidVisibility::Private,
            LiveAndroidVisibility::Secret => AndroidVisibility::Secret,
        }));
        input
    }

    async fn do_update(&self, id: &str, next_rev: u64, compiled: CompiledActivity) {
        match &*self.client {
            ActiveClient::Simulator(sim) => {
                match sim.sim_update_layout(
                    id,
                    compiled.values.clone(),
                    next_rev,
                    self.options.stale_at,
                    None,
                ) {
                    Ok(act) => {
                        let mut st = self.state.borrow_mut();
                        st.revision = act.revision;
                        st.last_values = Some(compiled.values);
                    }
                    Err((code, msg)) => self.report_error(&code, &msg),
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            ActiveClient::Native(native) => {
                let mut snap = LayoutSnapshot::new(next_rev, compiled.values.clone());
                snap.stale_at = self.options.stale_at;
                snap.relevance = self.options.relevance;
                let input = LayoutUpdateInput::new(id, snap);
                match native.update_layout(input).await {
                    Ok(record) => {
                        let mut st = self.state.borrow_mut();
                        st.revision = record.snapshot.revision;
                        st.last_values = Some(compiled.values);
                    }
                    Err(err) => self.report_error(&err.code, &err.message),
                }
            }
        }
    }

    async fn do_replace(&self, id: &str, next_rev: u64, compiled: CompiledActivity) {
        match &*self.client {
            ActiveClient::Simulator(sim) => {
                match sim.sim_replace_layout(
                    id,
                    compiled.layout,
                    compiled.styles,
                    compiled.values.clone(),
                    next_rev,
                    self.options.stale_at,
                    None,
                ) {
                    Ok(act) => {
                        let mut st = self.state.borrow_mut();
                        st.revision = act.revision;
                        st.last_structure = Some(compiled.structure);
                        st.last_values = Some(compiled.values);
                    }
                    Err((code, msg)) => self.report_error(&code, &msg),
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            ActiveClient::Native(native) => {
                let mut snap = LayoutSnapshot::new(next_rev, compiled.values.clone());
                snap.stale_at = self.options.stale_at;
                snap.relevance = self.options.relevance;
                let mut input = LayoutReplaceInput::new(id, compiled.layout, snap);
                if !compiled.styles.is_empty() {
                    input.styles = Some(compiled.styles);
                }
                match native.replace_layout(input).await {
                    Ok(record) => {
                        let mut st = self.state.borrow_mut();
                        st.revision = record.snapshot.revision;
                        st.last_structure = Some(compiled.structure);
                        st.last_values = Some(compiled.values);
                    }
                    Err(err) => self.report_error(&err.code, &err.message),
                }
            }
        }
    }

    async fn sync_end(&self, policy_override: Option<LiveEndPolicy>) {
        let id = {
            let mut st = self.state.borrow_mut();
            if st.ended {
                return;
            }
            let Some(id) = st.activity_id.take() else {
                return;
            };
            st.ended = true;
            st.last_structure = None;
            st.last_values = None;
            id
        };
        let policy = policy_override.unwrap_or(self.options.end_policy);
        let immediate = policy == LiveEndPolicy::Immediate;

        match &*self.client {
            ActiveClient::Simulator(sim) => {
                let _ = sim.sim_end_layout(&id, immediate);
            }
            #[cfg(not(target_arch = "wasm32"))]
            ActiveClient::Native(native) => {
                let input = if immediate {
                    LayoutEndInput::immediate(&id)
                } else {
                    LayoutEndInput::new(&id)
                };
                if let Err(err) = native.end_layout(input).await {
                    self.report_error(&err.code, &err.message);
                }
            }
        }
    }

    fn end_sync_on_cleanup(&self, policy_override: Option<LiveEndPolicy>) {
        let id = {
            let mut st = self.state.borrow_mut();
            if st.ended {
                return;
            }
            let Some(id) = st.activity_id.take() else {
                return;
            };
            st.ended = true;
            id
        };
        let policy = policy_override.unwrap_or(self.options.end_policy);
        let immediate = policy == LiveEndPolicy::Immediate;

        match &*self.client {
            ActiveClient::Simulator(sim) => {
                let _ = sim.sim_end_layout(&id, immediate);
            }
            #[cfg(not(target_arch = "wasm32"))]
            ActiveClient::Native(native) => {
                let native = native.clone();
                let input = if immediate {
                    LayoutEndInput::immediate(&id)
                } else {
                    LayoutEndInput::new(&id)
                };
                // Fire end on a background thread since owner-scoped `spawn` ends with cleanup.
                let _ = std::thread::Builder::new()
                    .name("nsh-liveactivity-end".into())
                    .spawn(move || {
                        let _ = liveactivity::block_on(native.end_layout(input));
                    });
            }
        }
    }

    fn report_error(&self, code: &str, message: &str) {
        log::warn!(
            "nsh-perform/live-activity [{}]: {} ({})",
            self.options.activity_key,
            message,
            code
        );
        if let Some(ref on_err) = self.options.on_error {
            on_err(LiveActivityErrorEvent {
                activity_key: self.options.activity_key.clone(),
                code: SharedString::from(code.to_owned()),
                message: SharedString::from(message.to_owned()),
            });
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn map_la_state(s: ActivityState) -> LiveActivityPhase {
    match s {
        ActivityState::Pending => LiveActivityPhase::Pending,
        ActivityState::Active => LiveActivityPhase::Active,
        ActivityState::Stale => LiveActivityPhase::Stale,
        ActivityState::Ended => LiveActivityPhase::Ended,
        ActivityState::Dismissed => LiveActivityPhase::Dismissed,
        _ => LiveActivityPhase::Idle,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn perm_str(s: PermissionState) -> SharedString {
    match s {
        PermissionState::Granted => SharedString::from("granted"),
        PermissionState::Denied => SharedString::from("denied"),
        PermissionState::Prompt => SharedString::from("prompt"),
        PermissionState::SettingsRequired => SharedString::from("settingsRequired"),
        PermissionState::NotApplicable => SharedString::from("notApplicable"),
        _ => SharedString::from("unknown"),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn backend_str(b: Backend) -> SharedString {
    match b {
        Backend::ActivityKit => SharedString::from("activityKit"),
        Backend::AndroidNotification => SharedString::from("androidNotification"),
        Backend::Unsupported => SharedString::from("unsupported"),
        _ => SharedString::from("unknown"),
    }
}

// ---- Standalone Imperative Service Queries --------------------------------

/// Queries platform Live Activity capabilities (uses simulator when active).
pub async fn capabilities() -> LiveCapabilitiesInfo {
    if is_simulator_active(None) {
        return shared_simulator().capabilities_info();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(native) = NativeLiveActivity::builder().build()
            && let Ok(cap) = native.capabilities().await
        {
            return LiveCapabilitiesInfo {
                platform: SharedString::from(cap.platform),
                backend: backend_str(cap.backend),
                supported: cap.layout == FeatureSupport::Supported,
                actions: cap.actions == FeatureSupport::Supported,
                push: cap.push == FeatureSupport::Supported,
                max_payload_bytes: cap.max_payload_bytes.min(u64::from(u32::MAX)) as u32,
            };
        }
    }
    LiveCapabilitiesInfo {
        platform: SharedString::from(std::env::consts::OS),
        backend: SharedString::from("unsupported"),
        supported: false,
        actions: false,
        push: false,
        max_payload_bytes: 0,
    }
}

/// Queries OS permissions for Live Activities / notifications.
pub async fn permissions() -> LivePermissionsInfo {
    if is_simulator_active(None) {
        return shared_simulator().permissions_info();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(native) = NativeLiveActivity::builder().build()
            && let Ok(p) = native.permissions().await
        {
            return LivePermissionsInfo {
                notifications: perm_str(p.notifications),
                live_activities: perm_str(p.live_activities),
                promotion: perm_str(p.promotion),
                frequent_pushes: perm_str(p.frequent_pushes),
            };
        }
    }
    LivePermissionsInfo {
        notifications: SharedString::from("notApplicable"),
        live_activities: SharedString::from("notApplicable"),
        promotion: SharedString::from("notApplicable"),
        frequent_pushes: SharedString::from("notApplicable"),
    }
}

/// Requests OS permission for notifications / Live Activities / Android promotion.
pub async fn request_permissions(kind: LivePermissionKind) -> Result<LivePermissionsInfo, String> {
    if is_simulator_active(None) {
        return Ok(shared_simulator().permissions_info());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let native = NativeLiveActivity::builder()
            .build()
            .map_err(|e| format!("{}: {}", e.code, e.message))?;
        let la_kind = match kind {
            LivePermissionKind::LiveActivities => PermissionKind::LiveActivities,
            LivePermissionKind::Notifications => PermissionKind::Notifications,
            LivePermissionKind::Promotion => PermissionKind::Promotion,
        };
        let p = native
            .request_permissions(la_kind)
            .await
            .map_err(|e| format!("{}: {}", e.code, e.message))?;
        Ok(LivePermissionsInfo {
            notifications: perm_str(p.notifications),
            live_activities: perm_str(p.live_activities),
            promotion: perm_str(p.promotion),
            frequent_pushes: perm_str(p.frequent_pushes),
        })
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = kind;
        Ok(shared_simulator().permissions_info())
    }
}

/// Opens Android's Live Update promotion settings screen (no-op error on unsupported platforms).
pub async fn open_promotion_settings() -> Result<(), String> {
    if is_simulator_active(None) {
        return Ok(());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let native = NativeLiveActivity::builder()
            .build()
            .map_err(|e| format!("{}: {}", e.code, e.message))?;
        native
            .open_promotion_settings()
            .await
            .map_err(|e| format!("{}: {}", e.code, e.message))
    }
    #[cfg(target_arch = "wasm32")]
    Ok(())
}

/// Stores a PNG image under `name` for `<Image file="..." />` nodes.
pub async fn write_image(name: String, png: Vec<u8>) -> Result<(), String> {
    if is_simulator_active(None) {
        shared_simulator().sim_write_image(name, png);
        return Ok(());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let native = NativeLiveActivity::builder()
            .build()
            .map_err(|e| format!("{}: {}", e.code, e.message))?;
        native
            .write_image(&name, &png)
            .await
            .map_err(|e| format!("{}: {}", e.code, e.message))
    }
    #[cfg(target_arch = "wasm32")]
    {
        shared_simulator().sim_write_image(name, png);
        Ok(())
    }
}

/// Lists active/known layout Live Activities.
pub async fn list_activities() -> Vec<LiveActivitySummary> {
    if is_simulator_active(None) {
        return shared_simulator().list_summaries();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(native) = NativeLiveActivity::builder().build()
            && let Ok(list) = native.list_layout().await
        {
            return list
                .into_iter()
                .map(|r| LiveActivitySummary {
                    id: SharedString::from(r.id),
                    activity_key: SharedString::from(r.activity_key),
                    state: map_la_state(r.state),
                    revision: r.snapshot.revision,
                    backend: backend_str(r.backend),
                })
                .collect();
        }
    }
    Vec::new()
}

/// Flushes queued platform events (Android action/dismiss receipts).
pub async fn sync_events() -> Result<(), String> {
    if is_simulator_active(None) {
        return Ok(());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let native = NativeLiveActivity::builder()
            .build()
            .map_err(|e| format!("{}: {}", e.code, e.message))?;
        native
            .sync_events()
            .await
            .map_err(|e| format!("{}: {}", e.code, e.message))
    }
    #[cfg(target_arch = "wasm32")]
    Ok(())
}

/// Returns the pretty-printed `liveactivity` contract v2 JSON for the given
/// `activity_key` (or latest active simulated activity).
pub fn inspect_json(activity_key: Option<&str>) -> Option<String> {
    shared_simulator().inspect_json(activity_key)
}

#[allow(dead_code)]
pub(crate) fn _keep_hashmap_unused_check() {
    let _: HashMap<String, ()> = HashMap::new();
}
