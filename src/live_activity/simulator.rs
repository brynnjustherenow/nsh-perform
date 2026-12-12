//! Interactive Simulator Backend for Web (`wasm32`), Desktop previews, and
//! headless tests.
//!
//! On non-wasm32 targets this implements [`liveactivity::LiveActivityBackend`],
//! so the exact same validated `liveactivity` contract pipeline drives both real
//! OS backends (iOS ActivityKit / Android Live Updates) and the interactive
//! simulator. On `wasm32`, it runs directly against `activitykit`'s types with
//! zero `wasm-bindgen` / `uuid` dependency.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use activitykit::Value;
use activitykit::contract::LayoutRegions;
use activitykit::layout::Style;
use nsh_core::prelude::SharedString;

use super::types::{
    LiveActivityPhase, LiveActivitySummary, LiveCapabilitiesInfo, LivePermissionsInfo,
};

#[cfg(not(target_arch = "wasm32"))]
use liveactivity::{
    ActionEvent, ActivityRecord, ActivityState, Backend, BackendContext, BackendFuture,
    Capabilities, EndInput, EndPolicy, Error, Event, Fallback, FeatureSupport,
    LayoutActivityRecord, LayoutEndInput, LayoutReplaceInput, LayoutSnapshot, LayoutStartInput,
    LayoutUpdateInput, LiveActivityBackend, PermissionKind, PermissionState, Permissions,
    PromotionState, Result as LaResult, StartInput, StateEvent, UpdateInput, Visibility,
};

/// One simulated layout activity stored by [`SimulatorBackend`].
#[derive(Debug, Clone, PartialEq)]
pub struct SimulatedActivity {
    pub id: String,
    pub activity_key: String,
    pub layout: LayoutRegions,
    pub styles: BTreeMap<String, Style>,
    pub values: BTreeMap<String, Value>,
    pub revision: u64,
    pub state: LiveActivityPhase,
    pub stale_at: Option<u64>,
    pub is_stale_simulated: bool,
    pub last_alert_title: Option<String>,
    pub last_alert_body: Option<String>,
    pub json_contract: String,
}

/// Event pushed out of the simulator to listeners (on `wasm32`, or in addition to
/// `liveactivity`'s `BackendContext` on native targets).
#[derive(Debug, Clone)]
pub enum SimulatorEvent {
    State {
        activity_id: String,
        activity_key: String,
        state: LiveActivityPhase,
    },
    Action {
        activity_id: String,
        activity_key: String,
        action_id: String,
        on: Option<bool>,
    },
}

#[derive(Default)]
struct SimState {
    next_id: u64,
    activities: Vec<SimulatedActivity>,
    images: HashMap<String, Vec<u8>>,
    /// Subscribers notified whenever simulated activities change (used by `<LiveActivityPreview>`).
    change_listeners: Vec<Box<dyn Fn() + Send + Sync>>,
    /// Direct event sink used on wasm32 (and mirrored alongside `BackendContext`).
    direct_events: Vec<activitykit::async_channel::Sender<SimulatorEvent>>,
}

/// In-memory Live Activity backend that stores full `activitykit` layouts,
/// styles, and live values so `<LiveActivityPreview>` can render and interact
/// with Dynamic Island & Lock Screen presentations on Web and Desktop.
pub struct SimulatorBackend {
    state: Mutex<SimState>,
    #[cfg(not(target_arch = "wasm32"))]
    backend_events: Mutex<Option<BackendContext>>,
}

impl Default for SimulatorBackend {
    fn default() -> Self {
        Self::new()
    }
}

/// Process-wide singleton simulator backend shared between the runtime bridge
/// and `<LiveActivityPreview>`.
pub fn shared_simulator() -> Arc<SimulatorBackend> {
    static INSTANCE: OnceLock<Arc<SimulatorBackend>> = OnceLock::new();
    INSTANCE
        .get_or_init(|| Arc::new(SimulatorBackend::new()))
        .clone()
}

fn format_contract_json(
    activity_key: &str,
    layout: &LayoutRegions,
    styles: &BTreeMap<String, Style>,
    values: &BTreeMap<String, Value>,
    revision: u64,
) -> String {
    let mut root = serde_json::Map::new();
    root.insert(
        "activityKey".to_owned(),
        serde_json::Value::String(activity_key.to_owned()),
    );
    root.insert("schemaVersion".to_owned(), serde_json::json!(2));
    root.insert("fallback".to_owned(), serde_json::json!("notification"));
    if let Ok(v) = serde_json::to_value(layout) {
        root.insert("layout".to_owned(), v);
    }
    if !styles.is_empty()
        && let Ok(v) = serde_json::to_value(styles)
    {
        root.insert("styles".to_owned(), v);
    }
    root.insert(
        "snapshot".to_owned(),
        serde_json::json!({
            "revision": revision,
            "values": values,
        }),
    );
    serde_json::to_string_pretty(&serde_json::Value::Object(root)).unwrap_or_default()
}

impl SimulatorBackend {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(SimState::default()),
            #[cfg(not(target_arch = "wasm32"))]
            backend_events: Mutex::new(None),
        }
    }

    fn lock(&self) -> MutexGuard<'_, SimState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn notify_change(&self) {
        let state = self.lock();
        for cb in &state.change_listeners {
            cb();
        }
    }

    fn emit_direct(&self, ev: SimulatorEvent) {
        let senders: Vec<_> = {
            let mut st = self.lock();
            st.direct_events.retain(|tx| !tx.is_closed());
            st.direct_events.clone()
        };
        for tx in senders {
            let _ = tx.try_send(ev.clone());
        }
    }

    /// Registers a callback invoked whenever simulated activities mutate.
    pub fn on_change(&self, cb: impl Fn() + Send + Sync + 'static) {
        self.lock().change_listeners.push(Box::new(cb));
    }

    /// Subscribes to simulator events (used on wasm32 where `liveactivity` isn't linked).
    pub fn subscribe_events(&self) -> activitykit::async_channel::Receiver<SimulatorEvent> {
        let (tx, rx) = activitykit::async_channel::unbounded();
        self.lock().direct_events.push(tx);
        rx
    }

    /// Snapshot of all tracked simulated activities.
    pub fn snapshot_activities(&self) -> Vec<SimulatedActivity> {
        self.lock().activities.clone()
    }

    /// Snapshot of the latest active (or most recent) activity, optionally filtered by key.
    pub fn snapshot_for(&self, activity_key: Option<&str>) -> Option<SimulatedActivity> {
        let state = self.lock();
        if let Some(key) = activity_key {
            state
                .activities
                .iter()
                .rev()
                .find(|a| a.activity_key == key)
                .cloned()
        } else {
            state
                .activities
                .iter()
                .rev()
                .find(|a| {
                    matches!(
                        a.state,
                        LiveActivityPhase::Active
                            | LiveActivityPhase::Stale
                            | LiveActivityPhase::Pending
                    )
                })
                .or_else(|| state.activities.last())
                .cloned()
        }
    }

    /// Pretty-printed `liveactivity` contract JSON for an activity key (or latest active).
    pub fn inspect_json(&self, activity_key: Option<&str>) -> Option<String> {
        self.snapshot_for(activity_key).map(|a| a.json_contract)
    }

    /// Clears all simulated activities (handy in tests).
    pub fn clear(&self) {
        self.lock().activities.clear();
        self.notify_change();
    }

    /// Capabilities reported by the simulator backend.
    pub fn capabilities_info(&self) -> LiveCapabilitiesInfo {
        LiveCapabilitiesInfo {
            platform: SharedString::from("simulator"),
            backend: SharedString::from("simulator"),
            supported: true,
            actions: true,
            push: false,
            max_payload_bytes: 3584,
        }
    }

    /// Permissions reported by the simulator backend.
    pub fn permissions_info(&self) -> LivePermissionsInfo {
        LivePermissionsInfo {
            notifications: SharedString::from("granted"),
            live_activities: SharedString::from("granted"),
            promotion: SharedString::from("granted"),
            frequent_pushes: SharedString::from("notApplicable"),
        }
    }

    /// Lists summaries of simulated activities.
    pub fn list_summaries(&self) -> Vec<LiveActivitySummary> {
        self.lock()
            .activities
            .iter()
            .map(|a| LiveActivitySummary {
                id: SharedString::from(a.id.clone()),
                activity_key: SharedString::from(a.activity_key.clone()),
                state: a.state,
                revision: a.revision,
                backend: SharedString::from("simulator"),
            })
            .collect()
    }

    /// Starts (or reuses) a simulated layout activity.
    pub fn sim_start_layout(
        &self,
        activity_key: String,
        layout: LayoutRegions,
        styles: BTreeMap<String, Style>,
        values: BTreeMap<String, Value>,
        revision: u64,
        stale_at: Option<u64>,
    ) -> Result<SimulatedActivity, (String, String)> {
        let mut state = self.lock();
        if let Some(existing) = state.activities.iter_mut().find(|a| {
            a.activity_key == activity_key
                && matches!(
                    a.state,
                    LiveActivityPhase::Active
                        | LiveActivityPhase::Stale
                        | LiveActivityPhase::Pending
                )
        }) {
            existing.layout = layout;
            existing.styles = styles;
            existing.values = values;
            existing.revision = revision.max(existing.revision + 1);
            existing.stale_at = stale_at;
            existing.json_contract = format_contract_json(
                &existing.activity_key,
                &existing.layout,
                &existing.styles,
                &existing.values,
                existing.revision,
            );
            let cloned = existing.clone();
            drop(state);
            self.notify_change();
            return Ok(cloned);
        }

        state.next_id += 1;
        let id = format!("sim-la-{}", state.next_id);
        let json_contract =
            format_contract_json(&activity_key, &layout, &styles, &values, revision);
        let activity = SimulatedActivity {
            id: id.clone(),
            activity_key: activity_key.clone(),
            layout,
            styles,
            values,
            revision,
            state: LiveActivityPhase::Active,
            stale_at,
            is_stale_simulated: false,
            last_alert_title: None,
            last_alert_body: None,
            json_contract,
        };
        state.activities.push(activity.clone());
        drop(state);

        self.notify_change();
        self.emit_state(&id, &activity_key, LiveActivityPhase::Active);
        Ok(activity)
    }

    /// Updates values only on a running simulated layout activity.
    pub fn sim_update_layout(
        &self,
        id: &str,
        values: BTreeMap<String, Value>,
        revision: u64,
        stale_at: Option<u64>,
        alert: Option<(String, String)>,
    ) -> Result<SimulatedActivity, (String, String)> {
        let mut state = self.lock();
        let Some(act) = state.activities.iter_mut().find(|a| {
            a.id == id
                && !matches!(
                    a.state,
                    LiveActivityPhase::Ended | LiveActivityPhase::Dismissed
                )
        }) else {
            return Err((
                "NOT_FOUND".to_owned(),
                "Unknown simulated activity.".to_owned(),
            ));
        };
        if revision < act.revision {
            return Err((
                "STALE_REVISION".to_owned(),
                "Activity revision is stale.".to_owned(),
            ));
        }
        act.values = values;
        act.revision = revision;
        act.stale_at = stale_at;
        act.is_stale_simulated = false;
        act.state = LiveActivityPhase::Active;
        if let Some((title, body)) = alert {
            act.last_alert_title = Some(title);
            act.last_alert_body = Some(body);
        }
        act.json_contract = format_contract_json(
            &act.activity_key,
            &act.layout,
            &act.styles,
            &act.values,
            act.revision,
        );
        let cloned = act.clone();
        drop(state);
        self.notify_change();
        Ok(cloned)
    }

    /// Replaces the layout, styles, and values on a running simulated activity.
    #[allow(clippy::too_many_arguments)]
    pub fn sim_replace_layout(
        &self,
        id: &str,
        layout: LayoutRegions,
        styles: BTreeMap<String, Style>,
        values: BTreeMap<String, Value>,
        revision: u64,
        stale_at: Option<u64>,
        alert: Option<(String, String)>,
    ) -> Result<SimulatedActivity, (String, String)> {
        let mut state = self.lock();
        let Some(act) = state.activities.iter_mut().find(|a| {
            a.id == id
                && !matches!(
                    a.state,
                    LiveActivityPhase::Ended | LiveActivityPhase::Dismissed
                )
        }) else {
            return Err((
                "NOT_FOUND".to_owned(),
                "Unknown simulated activity.".to_owned(),
            ));
        };
        if revision < act.revision {
            return Err((
                "STALE_REVISION".to_owned(),
                "Activity revision is stale.".to_owned(),
            ));
        }
        act.layout = layout;
        act.styles = styles;
        act.values = values;
        act.revision = revision;
        act.stale_at = stale_at;
        act.is_stale_simulated = false;
        act.state = LiveActivityPhase::Active;
        if let Some((title, body)) = alert {
            act.last_alert_title = Some(title);
            act.last_alert_body = Some(body);
        }
        act.json_contract = format_contract_json(
            &act.activity_key,
            &act.layout,
            &act.styles,
            &act.values,
            act.revision,
        );
        let cloned = act.clone();
        drop(state);
        self.notify_change();
        Ok(cloned)
    }

    /// Ends a simulated layout activity.
    pub fn sim_end_layout(
        &self,
        id: &str,
        immediate: bool,
    ) -> Result<SimulatedActivity, (String, String)> {
        let (cloned, was_running, key) = {
            let mut state = self.lock();
            let Some(pos) = state.activities.iter().position(|a| a.id == id) else {
                return Err((
                    "NOT_FOUND".to_owned(),
                    "Unknown simulated activity.".to_owned(),
                ));
            };
            let was_running = !matches!(
                state.activities[pos].state,
                LiveActivityPhase::Ended | LiveActivityPhase::Dismissed
            );
            state.activities[pos].state = if immediate {
                LiveActivityPhase::Dismissed
            } else {
                LiveActivityPhase::Ended
            };
            let key = state.activities[pos].activity_key.clone();
            let cloned = state.activities[pos].clone();
            if immediate {
                state.activities.remove(pos);
            }
            (cloned, was_running, key)
        };
        self.notify_change();
        if was_running {
            self.emit_state(id, &key, cloned.state);
        }
        Ok(cloned)
    }

    /// Stores a PNG image under `name` in the simulator's container.
    pub fn sim_write_image(&self, name: String, png: Vec<u8>) {
        self.lock().images.insert(name, png);
        self.notify_change();
    }

    /// Toggles simulated staleness on an activity so `ifStale` branches can be previewed.
    pub fn set_simulated_stale(&self, activity_key: &str, stale: bool) {
        let mut emitted = None;
        {
            let mut state = self.lock();
            if let Some(act) = state
                .activities
                .iter_mut()
                .rev()
                .find(|a| a.activity_key == activity_key)
            {
                act.is_stale_simulated = stale;
                act.state = if stale {
                    LiveActivityPhase::Stale
                } else {
                    LiveActivityPhase::Active
                };
                emitted = Some((act.id.clone(), act.activity_key.clone(), act.state));
            }
        }
        self.notify_change();
        if let Some((id, key, phase)) = emitted {
            self.emit_state(&id, &key, phase);
        }
    }

    /// Triggers an interactive `Button` tap (`on = None`) or `Toggle` switch (`on = Some(next)`)
    /// from `<LiveActivityPreview>` or tests, delivering a real `Action` event back to the app.
    pub fn trigger_action(&self, activity_id: &str, action_id: &str, on: Option<bool>) -> bool {
        let key = {
            let state = self.lock();
            state
                .activities
                .iter()
                .find(|a| a.id == activity_id)
                .map(|a| a.activity_key.clone())
        };
        let Some(activity_key) = key else {
            return false;
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(ctx) = self
                .backend_events
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
            {
                let mut ev = ActionEvent::new(action_id, activity_id);
                ev.activity_key = Some(activity_key.clone());
                ev.on = on;
                ctx.emit(Event::Action(ev));
            }
        }

        self.emit_direct(SimulatorEvent::Action {
            activity_id: activity_id.to_owned(),
            activity_key,
            action_id: action_id.to_owned(),
            on,
        });
        true
    }

    fn emit_state(&self, id: &str, key: &str, phase: LiveActivityPhase) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(ctx) = self
                .backend_events
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
            {
                let ak_state = match phase {
                    LiveActivityPhase::Pending => ActivityState::Pending,
                    LiveActivityPhase::Active => ActivityState::Active,
                    LiveActivityPhase::Stale => ActivityState::Stale,
                    LiveActivityPhase::Ended => ActivityState::Ended,
                    LiveActivityPhase::Dismissed => ActivityState::Dismissed,
                    _ => ActivityState::Unknown,
                };
                ctx.emit(Event::State(StateEvent {
                    activity_id: id.to_owned(),
                    activity_key: Some(key.to_owned()),
                    state: ak_state,
                }));
            }
        }

        self.emit_direct(SimulatorEvent::State {
            activity_id: id.to_owned(),
            activity_key: key.to_owned(),
            state: phase,
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn to_layout_record(a: &SimulatedActivity) -> LayoutActivityRecord {
    let state = match a.state {
        LiveActivityPhase::Pending => ActivityState::Pending,
        LiveActivityPhase::Active => ActivityState::Active,
        LiveActivityPhase::Stale => ActivityState::Stale,
        LiveActivityPhase::Ended => ActivityState::Ended,
        LiveActivityPhase::Dismissed => ActivityState::Dismissed,
        _ => ActivityState::Unknown,
    };
    let mut snapshot = LayoutSnapshot::new(a.revision, a.values.clone());
    snapshot.stale_at = a.stale_at;
    LayoutActivityRecord {
        id: a.id.clone(),
        activity_key: a.activity_key.clone(),
        schema_version: 2,
        snapshot,
        backend: Backend::Unsupported,
        state,
        visibility: Visibility::Unknown,
        degraded_features: Vec::new(),
        promotion_requested: false,
        promotion_state: PromotionState::NotApplicable,
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl LiveActivityBackend for SimulatorBackend {
    fn attach(&self, events: BackendContext) -> LaResult<()> {
        *self
            .backend_events
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(events);
        Ok(())
    }

    fn capabilities(&self) -> BackendFuture<'_, Capabilities> {
        let yes = FeatureSupport::Supported;
        let no = FeatureSupport::Unsupported;
        Box::pin(async move {
            Ok(Capabilities {
                platform: "simulator".into(),
                backend: Backend::Unsupported,
                start: yes,
                update: yes,
                end: yes,
                progress: yes,
                timer: yes,
                actions: yes,
                state_observation: yes,
                silent_update: yes,
                native_live_activity: yes,
                max_payload_bytes: 3584,
                layout: yes,
                push: no,
                android_presentation: None,
                ios: None,
            })
        })
    }

    fn permissions(&self) -> BackendFuture<'_, Permissions> {
        Box::pin(async {
            Ok(Permissions {
                notifications: PermissionState::Granted,
                live_activities: PermissionState::Granted,
                promotion: PermissionState::Granted,
                frequent_pushes: PermissionState::NotApplicable,
            })
        })
    }

    fn request_permissions(&self, _kind: PermissionKind) -> BackendFuture<'_, Permissions> {
        self.permissions()
    }

    fn start(&self, _input: StartInput) -> BackendFuture<'_, ActivityRecord> {
        Box::pin(async {
            Err(Error::unsupported_feature(
                "SimulatorBackend supports layout activities (`start_layout`).",
            ))
        })
    }

    fn update(&self, _input: UpdateInput) -> BackendFuture<'_, ActivityRecord> {
        Box::pin(async {
            Err(Error::unsupported_feature(
                "SimulatorBackend supports layout activities (`update_layout`).",
            ))
        })
    }

    fn end(&self, _input: EndInput) -> BackendFuture<'_, ActivityRecord> {
        Box::pin(async {
            Err(Error::unsupported_feature(
                "SimulatorBackend supports layout activities (`end_layout`).",
            ))
        })
    }

    fn list(&self) -> BackendFuture<'_, Vec<ActivityRecord>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn start_layout(&self, input: LayoutStartInput) -> BackendFuture<'_, LayoutActivityRecord> {
        Box::pin(async move {
            let styles = input.styles.unwrap_or_default();
            let act = self
                .sim_start_layout(
                    input.activity_key,
                    input.layout,
                    styles,
                    input.snapshot.values,
                    input.snapshot.revision,
                    input.snapshot.stale_at,
                )
                .map_err(|(code, msg)| Error::new(&code, &msg))?;
            Ok(to_layout_record(&act))
        })
    }

    fn update_layout(&self, input: LayoutUpdateInput) -> BackendFuture<'_, LayoutActivityRecord> {
        Box::pin(async move {
            let alert = input.alert.map(|a| (a.title, a.body));
            let act = self
                .sim_update_layout(
                    &input.id,
                    input.snapshot.values,
                    input.snapshot.revision,
                    input.snapshot.stale_at,
                    alert,
                )
                .map_err(|(code, msg)| Error::new(&code, &msg))?;
            Ok(to_layout_record(&act))
        })
    }

    fn replace_layout(&self, input: LayoutReplaceInput) -> BackendFuture<'_, LayoutActivityRecord> {
        Box::pin(async move {
            let alert = input.alert.map(|a| (a.title, a.body));
            let styles = input.styles.unwrap_or_default();
            let act = self
                .sim_replace_layout(
                    &input.id,
                    input.layout,
                    styles,
                    input.snapshot.values,
                    input.snapshot.revision,
                    input.snapshot.stale_at,
                    alert,
                )
                .map_err(|(code, msg)| Error::new(&code, &msg))?;
            Ok(to_layout_record(&act))
        })
    }

    fn end_layout(&self, input: LayoutEndInput) -> BackendFuture<'_, LayoutActivityRecord> {
        Box::pin(async move {
            let immediate = matches!(input.policy, EndPolicy::Immediate {});
            let act = self
                .sim_end_layout(&input.id, immediate)
                .map_err(|(code, msg)| Error::new(&code, &msg))?;
            Ok(to_layout_record(&act))
        })
    }

    fn list_layout(&self) -> BackendFuture<'_, Vec<LayoutActivityRecord>> {
        Box::pin(async move {
            Ok(self
                .lock()
                .activities
                .iter()
                .map(to_layout_record)
                .collect())
        })
    }

    fn write_image(&self, name: String, png: Vec<u8>) -> BackendFuture<'_, ()> {
        Box::pin(async move {
            self.sim_write_image(name, png);
            Ok(())
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn map_fallback(fb: super::types::LiveFallback) -> Fallback {
    match fb {
        super::types::LiveFallback::Notification => Fallback::Notification,
        super::types::LiveFallback::None => Fallback::None,
    }
}
