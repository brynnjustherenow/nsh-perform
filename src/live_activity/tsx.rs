//! TSX bindings for `nsh-perform/live-activity`:
//! - `startLiveActivity({ activityKey, render, ... })` (detached reactive render
//!   function — never mounted on a `<Page>`, signals/computed/effects stay live!)
//! - `LiveActivityHandle` class interface (`activityKey`, `id`, `end()`, `json()`)
//! - Service & simulator helpers (`endLiveActivity`, `liveActivityCapabilities`,
//!   `liveActivityPermissions`, `requestLiveActivityPermissions`,
//!   `openLiveActivityPromotionSettings`, `writeLiveActivityImage`,
//!   `listLiveActivities`, `syncLiveActivityEvents`,
//!   `setLiveActivitySimulatorMode`, `inspectLiveActivityJson`,
//!   `setLiveActivitySimulatedStale`).

use std::rc::Rc;

use nsh_core::element::{
    Arg, CallbackHandle, Instance, JsHost, JsIn, JsKind, JsOwned, JsValue, PropError, TsTypes,
};
use nsh_core::prelude::*;

use super::bridge::{
    self, LiveActivityHandle, LiveActivityStartOptions, RenderFactory, register_host_entry,
};
use super::simulator::shared_simulator;
use super::types::{
    LiveActivityActionEvent, LiveActivityErrorEvent, LiveActivityStateEvent, LiveActivitySummary,
    LiveAndroidVisibility, LiveCapabilitiesInfo, LiveEndPolicy, LiveFallback, LivePermissionKind,
    LivePermissionsInfo, LivePushTokenEvent,
};

fn field<T: JsValue>(value: JsIn<'_>, key: &str) -> Result<Option<T>, PropError> {
    let owned = value.field(key)?;
    let v = owned.get();
    if v.is_nullish() {
        return Ok(None);
    }
    T::from_js(v)
        .map(Some)
        .map_err(|e| PropError(format!("`{key}`: {e}")))
}

/// Options accepted by TSX `startLiveActivity(options)`.
pub struct JsStartLiveActivityOptions {
    pub options: LiveActivityStartOptions,
    pub render: Rc<dyn CallbackHandle>,
}

impl JsValue for JsStartLiveActivityOptions {
    fn ts_type(types: &mut TsTypes) -> String {
        types.declare("StartLiveActivityOptions", |types| {
            let state_cb = <Callback<LiveActivityStateEvent> as Arg>::ts_type(types);
            let action_cb = <Callback<LiveActivityActionEvent> as Arg>::ts_type(types);
            let error_cb = <Callback<LiveActivityErrorEvent> as Arg>::ts_type(types);
            let push_cb = <Callback<LivePushTokenEvent> as Arg>::ts_type(types);
            let end_policy = <LiveEndPolicy as JsValue>::ts_type(types);
            let fallback = <LiveFallback as JsValue>::ts_type(types);
            let android_vis = <LiveAndroidVisibility as JsValue>::ts_type(types);
            format!(
                "/** Options for `startLiveActivity`. */\nexport interface StartLiveActivityOptions {{\n  \
                 /** Stable application key for this Live Activity (e.g. `\"recording:1\"`). */\n  \
                 activityKey: string;\n  \
                 /** Detached reactive render function returning Live Activity regions (`<LockScreen>`, `<Island>`, `<Small>`). Signals, `computed`, and `effect` inside stay live across page navigation without mounting onto any page. */\n  \
                 render: () => JSX.Element;\n  \
                 /** Optional Lock Screen background tint (color name, hex, or semantic theme token). */\n  \
                 background?: string;\n  \
                 /** Optional Dynamic Island keyline tint (color name, hex, or semantic theme token). */\n  \
                 keyline?: string;\n  \
                 /** Optional deep-link URL opened when tapping the activity. */\n  \
                 url?: string;\n  \
                 /** Dismissal timing when the activity ends (`\"default\"` or `\"immediate\"`). */\n  \
                 endPolicy?: {end_policy};\n  \
                 /** Fallback behavior when native Live Activity promotion is unavailable. */\n  \
                 fallback?: {fallback};\n  \
                 /** Optional staleness timestamp in Unix epoch milliseconds. */\n  \
                 staleAt?: number;\n  \
                 /** Optional relevance score (iOS Dynamic Island ordering priority). */\n  \
                 relevance?: number;\n  \
                 /** Request an APNs push token for this activity on iOS. */\n  \
                 pushToken?: boolean;\n  \
                 /** Request a transient Dynamic Island activity on iOS 18+. */\n  \
                 transient?: boolean;\n  \
                 /** Android lock-screen notification visibility (`\"private\"`, `\"public\"`, `\"secret\"`). */\n  \
                 androidVisibility?: {android_vis};\n  \
                 /** Override simulator mode (`true` forces simulator, `false` forces native, omitted = auto). */\n  \
                 simulator?: boolean;\n  \
                 /** Called whenever lifecycle state changes. */\n  \
                 onStateChange?: {state_cb};\n  \
                 /** Called when any `Button` or `Toggle` inside the Live Activity is activated. */\n  \
                 onAction?: {action_cb};\n  \
                 /** Called when compilation or backend calls report an error. */\n  \
                 onError?: {error_cb};\n  \
                 /** Called when iOS ActivityKit issues an APNs push token. */\n  \
                 onPushToken?: {push_cb};\n}}"
            )
        })
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if value.kind() != JsKind::Object {
            return Err(
                value.expected("a StartLiveActivityOptions object: { activityKey, render, .. }")
            );
        }
        let activity_key: SharedString = field(value, "activityKey")?
            .ok_or_else(|| PropError("`activityKey` is required".into()))?;

        let render_owned = value.field("render")?;
        let render_val = render_owned.get();
        if render_val.kind() != JsKind::Function {
            return Err(PropError(
                "`render` must be a function returning Live Activity JSX".into(),
            ));
        }
        let render = value.host().callback(render_val.raw()).ok_or_else(|| {
            PropError("`render` function could not be retained by the JS host".into())
        })?;

        let mut opts = LiveActivityStartOptions::new(activity_key);
        if let Some(bg) = field::<SharedString>(value, "background")? {
            opts = opts.background(bg);
        }
        if let Some(kl) = field::<SharedString>(value, "keyline")? {
            opts = opts.keyline(kl);
        }
        if let Some(u) = field::<SharedString>(value, "url")? {
            opts = opts.url(u);
        }
        if let Some(ep) = field::<LiveEndPolicy>(value, "endPolicy")? {
            opts = opts.end_policy(ep);
        }
        if let Some(fb) = field::<LiveFallback>(value, "fallback")? {
            opts = opts.fallback(fb);
        }
        if let Some(st) = field::<f64>(value, "staleAt")?
            && st.is_finite()
            && st >= 0.0
        {
            opts = opts.stale_at(st as u64);
        }
        if let Some(rel) = field::<f64>(value, "relevance")?
            && rel.is_finite()
        {
            opts = opts.relevance(rel);
        }
        if let Some(pt) = field::<bool>(value, "pushToken")? {
            opts = opts.push_token(pt);
        }
        if let Some(tr) = field::<bool>(value, "transient")? {
            opts = opts.transient(tr);
        }
        if let Some(vis) = field::<LiveAndroidVisibility>(value, "androidVisibility")? {
            opts = opts.android_visibility(vis);
        }
        if let Some(sim) = field::<bool>(value, "simulator")? {
            opts = opts.simulator(sim);
        }

        let on_state = value.field("onStateChange")?;
        if !on_state.get().is_nullish() {
            let cb: Callback<LiveActivityStateEvent> =
                <Callback<LiveActivityStateEvent> as Arg>::from_js(on_state.get())
                    .map_err(|e| PropError(format!("`onStateChange`: {e}")))?;
            opts = opts.on_state_change(move |ev| cb.post(ev));
        }
        let on_action = value.field("onAction")?;
        if !on_action.get().is_nullish() {
            let cb: Callback<LiveActivityActionEvent> =
                <Callback<LiveActivityActionEvent> as Arg>::from_js(on_action.get())
                    .map_err(|e| PropError(format!("`onAction`: {e}")))?;
            opts = opts.on_action(move |ev| cb.post(ev));
        }
        let on_error = value.field("onError")?;
        if !on_error.get().is_nullish() {
            let cb: Callback<LiveActivityErrorEvent> =
                <Callback<LiveActivityErrorEvent> as Arg>::from_js(on_error.get())
                    .map_err(|e| PropError(format!("`onError`: {e}")))?;
            opts = opts.on_error(move |ev| cb.post(ev));
        }
        let on_push = value.field("onPushToken")?;
        if !on_push.get().is_nullish() {
            let cb: Callback<LivePushTokenEvent> =
                <Callback<LivePushTokenEvent> as Arg>::from_js(on_push.get())
                    .map_err(|e| PropError(format!("`onPushToken`: {e}")))?;
            opts = opts.on_push_token(move |ev| cb.post(ev));
        }

        Ok(Self {
            options: opts,
            render,
        })
    }

    fn to_js<'a>(&self, _host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        Err(PropError(
            "StartLiveActivityOptions is an input-only object".into(),
        ))
    }
}

/// Handle representing a running detached Live Activity returned by `startLiveActivity`.
#[class(interface)]
pub struct JsLiveActivityHandle {
    inner: LiveActivityHandle,
}

#[class]
impl JsLiveActivityHandle {
    /// Application activity key (`activityKey`).
    #[getter]
    pub fn activity_key(&self) -> SharedString {
        self.inner.activity_key()
    }

    /// Opaque backend activity identifier once started, or `null` before start settles.
    #[getter]
    pub fn id(&self) -> Option<SharedString> {
        self.inner.id()
    }

    /// Pretty-printed `liveactivity` contract v2 JSON when running on the simulator backend.
    pub fn json(&self) -> Option<String> {
        self.inner.json()
    }

    /// Ends the Live Activity on the platform and disposes its detached reactive root.
    pub async fn end(this: Instance<Self>, policy: Option<LiveEndPolicy>) -> bool {
        let handle = this.with(|h| h.inner.clone());
        handle.end(policy)
    }
}

/// Flat imperative API exported from `nsh-perform/live-activity`.
#[module]
pub struct LiveActivityModule;

#[module(flat)]
impl LiveActivityModule {
    /// Starts a detached Live Activity from a reactive `render` function
    /// without mounting any Live Activity UI onto a page.
    ///
    /// Mount `<LiveActivityHost />` (or `<LiveActivityPreview />`) once at your
    /// app root so the isolated reactive tree can execute.
    pub async fn start_live_activity(options: JsStartLiveActivityOptions) -> JsLiveActivityHandle {
        let handle = register_host_entry(options.options, RenderFactory::Js(options.render));
        JsLiveActivityHandle { inner: handle }
    }

    /// Ends what is shown under `activityKey`: the detached Live Activity this app
    /// started with that key, and every activity the platform still shows under it —
    /// including one a previous run of the app left behind (the app was killed while
    /// it showed, and the system went on drawing it). An app calls this once at
    /// startup for each of its keys. Returns whether anything was ended.
    pub async fn end_live_activity(
        activity_key: SharedString,
        policy: Option<LiveEndPolicy>,
    ) -> bool {
        bridge::end_live_activity(activity_key.as_str(), policy).await
    }

    /// Queries platform Live Activity capabilities (returns simulator capabilities when simulator mode is active).
    pub async fn live_activity_capabilities() -> LiveCapabilitiesInfo {
        bridge::capabilities().await
    }

    /// Queries OS permission states for Live Activities and notifications.
    pub async fn live_activity_permissions() -> LivePermissionsInfo {
        bridge::permissions().await
    }

    /// Requests OS permission for Live Activities, notifications, or Android Live Update promotion.
    pub async fn request_live_activity_permissions(
        kind: Option<LivePermissionKind>,
    ) -> Result<LivePermissionsInfo, String> {
        bridge::request_permissions(kind.unwrap_or_default()).await
    }

    /// Opens Android's Live Update promotion settings screen.
    pub async fn open_live_activity_promotion_settings() -> Result<(), String> {
        bridge::open_promotion_settings().await
    }

    /// Stores a PNG image under `name` for `<Image file="..." />` nodes.
    pub async fn write_live_activity_image(name: SharedString, png: Vec<u8>) -> Result<(), String> {
        bridge::write_image(name.to_string(), png).await
    }

    /// Lists active or tracked layout Live Activities.
    pub async fn list_live_activities() -> Vec<LiveActivitySummary> {
        bridge::list_activities().await
    }

    /// Flushes queued platform events (Android notification action receipts).
    pub async fn sync_live_activity_events() -> Result<(), String> {
        bridge::sync_events().await
    }

    /// Enables or disables the interactive simulator backend on Desktop (`wasm32` always uses the simulator).
    pub fn set_live_activity_simulator_mode(enabled: bool) {
        bridge::set_simulator_mode(enabled);
    }

    /// Returns the pretty-printed `liveactivity` contract v2 JSON for `activityKey` (or the latest active simulated activity).
    pub fn inspect_live_activity_json(activity_key: Option<SharedString>) -> Option<String> {
        bridge::inspect_json(activity_key.as_deref())
    }

    /// Toggles simulated staleness for an activity in `<LiveActivityPreview />` so `ifStale` branches can be tested.
    pub fn set_live_activity_simulated_stale(activity_key: SharedString, stale: bool) {
        shared_simulator().set_simulated_stale(activity_key.as_str(), stale);
    }
}
