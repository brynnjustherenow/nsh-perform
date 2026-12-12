//! Declarative NSH components for authoring Live Activities (Dynamic Island,
//! Lock Screen, StandBy, Apple Watch / CarPlay, and Android Live Updates).
//!
//! All components compile down to `activitykit::Layout` + `styles` + `values`
//! without rendering visible UI into your app's pages:
//! - Mount [`LiveActivityHost`] (or [`LiveActivityPreview`]) **once** at your
//!   app root and start detached activities from anywhere via
//!   [`start_live_activity`](super::bridge::start_live_activity) / TSX
//!   `startLiveActivity({ activityKey, render: () => ... })`.
//! - Or mount [`LiveActivity`] inline when tying an activity to a component's
//!   own lifecycle.

use std::collections::BTreeMap;
use std::rc::Rc;

use activitykit::layout::{ExpandedRegion, IslandMargins};
use nsh_core::PointerEvents;
use nsh_core::element::Renderer;
use nsh_core::prelude::*;

use super::bridge::{
    LiveActivityController, LiveActivityStartOptions, RenderFactory, host_store_signal,
};
use super::ir::{
    ActivityScene, ActivitySceneHandle, ContainerTarget, IrCommon, IrKind, IslandConfig,
    RegionSlot, padding_from_edges,
};
use super::style::StyleOverrides;
use super::types::{
    LiveActivityActionEvent, LiveActivityErrorEvent, LiveActivityStateEvent, LiveAlignment,
    LiveAndroidVisibility, LiveButtonStyle, LiveContentMode, LiveContentTransition, LiveEndPolicy,
    LiveFallback, LiveFont, LiveFontDesign, LiveFontWeight, LiveHorizontalAlignment,
    LiveIndicatorKind, LivePushTokenEvent, LiveSymbolRendering, LiveTransition,
    LiveVerticalAlignment,
};

/// Zero-footprint invisible wrapper for Live Activity IR components so they
/// participate in NSH's reactive owner/context tree without occupying layout.
fn invisible_host() -> View {
    view()
        .w(px(0.0))
        .h(px(0.0))
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
}

fn current_scene() -> Option<Rc<ActivityScene>> {
    use_context::<ActivitySceneHandle>().map(|h| h.0)
}

fn current_target() -> Option<ContainerTarget> {
    use_context::<ContainerTarget>()
}

/// JS-created outer host node id (`<LiveActivityHost />` or `<LiveActivityPreview />`)
/// used as the target of `Renderer::__js_fn` so `nsh-js` finds the node in `dom.nodes`.
#[derive(Clone, Copy)]
pub(crate) struct JsRenderHost(pub nsh_core::NodeId);

/// Router provided on the JS-created outer host (`<LiveActivityHost />` or
/// `<LiveActivityPreview />`) so top-level regions (`LiveLockScreen`,
/// `LiveIsland`, `LiveSmall`) rendered inside `Renderer::__js_fn` resolve the
/// active slot's [`ActivityScene`] even though `nsh-core` anchors a render
/// holder's owner to the outer JS host.
#[derive(Clone, Default)]
pub(crate) struct HostSceneRouter {
    current: Rc<std::cell::RefCell<Option<Rc<ActivityScene>>>>,
}

impl HostSceneRouter {
    pub(crate) fn set_current(&self, scene: Rc<ActivityScene>) {
        *self.current.borrow_mut() = Some(scene);
    }

    pub(crate) fn current(&self) -> Option<Rc<ActivityScene>> {
        self.current.borrow().clone()
    }
}

fn resolve_scene() -> Option<Rc<ActivityScene>> {
    current_scene().or_else(|| use_context::<HostSceneRouter>().and_then(|r| r.current()))
}

// ---- App-root detached host -----------------------------------------------

/// The props of [`LiveActivityHost`].
#[derive(Debug, Clone, Copy, PartialEq, Props)]
pub struct LiveActivityHostProps {}

/// App-root host that executes detached Live Activity render functions started
/// via `startLiveActivity({ activityKey, render })` (TSX) or
/// [`start_live_activity`](super::bridge::start_live_activity) (Rust).
///
/// Mount once near your app root (for example beside `<UndoToaster />`). It has
/// zero visual footprint and keeps each Live Activity's reactive root
/// (`signal`, `computed`, `effect`) alive across page navigation until ended.
#[component]
pub fn LiveActivityHost(_props: LiveActivityHostProps, cx: Scope<NoEvent>) -> impl IntoElement {
    let js_host = use_context::<JsRenderHost>()
        .map(|h| h.0)
        .unwrap_or_else(|| cx.__host());
    provide_context(JsRenderHost(js_host));
    let router = use_context::<HostSceneRouter>().unwrap_or_default();
    provide_context(router);

    let store_sig = host_store_signal();
    store_sig.with(|s| s.host_mounts.set(s.host_mounts.get() + 1));
    cleanup(move || {
        store_sig.with(|s| s.host_mounts.set(s.host_mounts.get().saturating_sub(1)));
    });

    let slot_ids = move || {
        store_sig.with(|s| {
            let _ = s.version.get();
            s.entries
                .borrow()
                .iter()
                .map(|e| e.slot_id)
                .collect::<Vec<u64>>()
        })
    };

    invisible_host().child(each(
        slot_ids,
        |id| *id,
        |slot_id, _| live_activity_host_slot().slot_id(slot_id),
    ))
}

/// Internal per-activity slot rendered by [`LiveActivityHost`].
#[derive(Debug, Clone, Copy, PartialEq, Props)]
struct LiveActivityHostSlotProps {
    #[prop(default = 0)]
    slot_id: Prop<u64>,
}

#[component]
fn LiveActivityHostSlot(props: LiveActivityHostSlotProps, cx: Scope<NoEvent>) -> impl IntoElement {
    let id = props.slot_id.get_untracked();
    let entry =
        host_store_signal().with(|s| s.entries.borrow().iter().find(|e| e.slot_id == id).cloned());
    let Some(entry) = entry else {
        return invisible_host();
    };

    let scene = ActivityScene::new();
    provide_context(ActivitySceneHandle(scene.clone()));
    if let Some(router) = use_context::<HostSceneRouter>() {
        router.set_current(scene.clone());
    }

    LiveActivityController::attach(
        scene,
        entry.options.clone(),
        || true,
        Some(entry.last_id.clone()),
        Some(entry.end_override.clone()),
    );

    let js_host = use_context::<JsRenderHost>()
        .map(|h| h.0)
        .unwrap_or_else(|| cx.__host());
    let key = SharedString::from(format!("la-slot-{}", entry.slot_id));
    let rendered = match entry.render {
        RenderFactory::Js(func) => Renderer::<bool>::__js_fn("liveActivity", js_host, func)
            .render(key, true)
            .into_element(),
        RenderFactory::Rust(f) => f(),
    };

    invisible_host().child(rendered)
}

// ---- Optional inline declarative <LiveActivity> ---------------------------

/// The props of [`LiveActivity`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveActivityProps {
    /// Stable application key for this Live Activity (e.g. `"recording:1"`).
    pub activity_key: Prop<SharedString>,
    /// Whether the Live Activity is currently running (default `true`).
    /// Setting `false` ends the activity using `endPolicy`.
    #[prop(default = true)]
    pub active: Prop<bool>,
    /// Optional Lock Screen background tint (color name, hex, or semantic token).
    pub background: Prop<Option<SharedString>>,
    /// Optional Dynamic Island keyline tint (color name, hex, or semantic token).
    pub keyline: Prop<Option<SharedString>>,
    /// Optional deep-link URL opened when tapping the activity.
    pub url: Prop<Option<SharedString>>,
    /// Dismissal behavior when the activity ends (`"default"` or `"immediate"`).
    #[prop(default)]
    pub end_policy: Prop<LiveEndPolicy>,
    /// Behavior when native Live Activity presentation is unavailable.
    #[prop(default)]
    pub fallback: Prop<LiveFallback>,
    /// Optional staleness timestamp in epoch milliseconds.
    pub stale_at: Prop<Option<u64>>,
    /// Optional relevance score (iOS Dynamic Island ordering priority).
    pub relevance: Prop<Option<f64>>,
    /// Requests a per-activity APNs push token on iOS (default `false`).
    #[prop(default = false)]
    pub push_token: Prop<bool>,
    /// Requests a transient Dynamic Island presentation on iOS 18+ (default `false`).
    #[prop(default = false)]
    pub transient: Prop<bool>,
    /// Android notification lock-screen visibility (default `"private"`).
    #[prop(default)]
    pub android_visibility: Prop<LiveAndroidVisibility>,
    /// Override simulator mode (`true` forces simulator, `false` forces native, omitted = auto).
    pub simulator: Prop<Option<bool>>,
    /// Region children (`<LockScreen>`, `<Island>`, `<Small>`).
    pub children: Prop<Children>,
}

/// Events emitted by [`LiveActivity`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum LiveActivityEvent {
    /// Lifecycle state changed (`active`, `stale`, `ended`, `dismissed`, ...).
    StateChange(LiveActivityStateEvent),
    /// A `Button` or `Toggle` inside the Live Activity was activated.
    Action(LiveActivityActionEvent),
    /// A compilation or backend error occurred.
    Error(LiveActivityErrorEvent),
    /// iOS ActivityKit issued a push token.
    PushToken(LivePushTokenEvent),
}

/// Optional inline Live Activity root bound to a component's mount lifecycle.
///
/// For app-wide Live Activities that outlive individual pages, prefer mounting
/// [`LiveActivityHost`] once at app root and calling `startLiveActivity` /
/// [`start_live_activity`](super::bridge::start_live_activity).
#[component]
pub fn LiveActivity(props: LiveActivityProps, cx: Scope<LiveActivityEvent>) -> impl IntoElement {
    let scene = ActivityScene::new();
    provide_context(ActivitySceneHandle(scene.clone()));

    let key = props.activity_key.get_untracked();
    let options = LiveActivityStartOptions {
        activity_key: key,
        background: props.background.get_untracked(),
        keyline: props.keyline.get_untracked(),
        url: props.url.get_untracked(),
        end_policy: props.end_policy.get_untracked(),
        fallback: props.fallback.get_untracked(),
        stale_at: props.stale_at.get_untracked(),
        relevance: props.relevance.get_untracked(),
        push_token: props.push_token.get_untracked(),
        transient: props.transient.get_untracked(),
        android_visibility: props.android_visibility.get_untracked(),
        simulator: props.simulator.get_untracked(),
        on_state_change: Some(Rc::new(move |ev| {
            cx.emit(LiveActivityEvent::StateChange(ev));
        })),
        on_action: Some(Rc::new(move |ev| {
            cx.emit(LiveActivityEvent::Action(ev));
        })),
        on_error: Some(Rc::new(move |ev| {
            cx.emit(LiveActivityEvent::Error(ev));
        })),
        on_push_token: Some(Rc::new(move |ev| {
            cx.emit(LiveActivityEvent::PushToken(ev));
        })),
    };

    // Keep root visual options (`background`, `keyline`, `url`) reactive.
    let scene_opts = scene.clone();
    effect(move || {
        scene_opts.set_root_options(
            props.background.get().map(|s| s.to_string()),
            props.keyline.get().map(|s| s.to_string()),
            props.url.get().map(|s| s.to_string()),
        );
    });

    LiveActivityController::attach(scene, options, move || props.active.get(), None, None);

    invisible_host().child(props.children)
}

// ---- Region Slot Components -----------------------------------------------

/// The props of a Live Activity region container (`LockScreen`, `CompactLeading`, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Props)]
pub struct RegionProps {
    /// Content tree rendered inside this Live Activity region.
    pub children: Prop<Children>,
}

fn region_view(slot: RegionSlot, children: Prop<Children>) -> impl IntoElement {
    if let Some(scene) = resolve_scene() {
        provide_context(ActivitySceneHandle(scene));
    }
    provide_context(ContainerTarget::Region(slot));
    invisible_host().child(children)
}

/// Required Lock Screen / notification banner region of a Live Activity.
#[component]
pub fn LiveLockScreen(props: RegionProps) -> impl IntoElement {
    region_view(RegionSlot::LockScreen, props.children)
}

/// The props of [`LiveIsland`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveIslandProps {
    /// Uniform margin around expanded Dynamic Island content (0–64 pt).
    pub expanded_margin: Prop<Option<f64>>,
    /// Uniform margin around compact leading content (0–64 pt).
    pub compact_leading_margin: Prop<Option<f64>>,
    /// Uniform margin around compact trailing content (0–64 pt).
    pub compact_trailing_margin: Prop<Option<f64>>,
    /// Uniform margin around minimal content (0–64 pt).
    pub minimal_margin: Prop<Option<f64>>,
    /// Width priority (0–100) for `LiveExpandedLeading`.
    pub leading_priority: Prop<Option<f64>>,
    /// Width priority (0–100) for `LiveExpandedTrailing`.
    pub trailing_priority: Prop<Option<f64>>,
    /// Width priority (0–100) for `LiveExpandedCenter`.
    pub center_priority: Prop<Option<f64>>,
    /// Width priority (0–100) for `LiveExpandedBottom`.
    pub bottom_priority: Prop<Option<f64>>,
    /// Move `LiveExpandedLeading` below the camera pill if too wide.
    #[prop(default = false)]
    pub leading_below_if_too_wide: Prop<bool>,
    /// Move `LiveExpandedTrailing` below the camera pill if too wide.
    #[prop(default = false)]
    pub trailing_below_if_too_wide: Prop<bool>,
    /// Dynamic Island region components (`LiveCompactLeading`, `LiveCompactTrailing`, `LiveMinimal`, `LiveExpanded*`).
    pub children: Prop<Children>,
}

/// Container grouping Dynamic Island presentations (`LiveCompactLeading`,
/// `LiveCompactTrailing`, `LiveMinimal`, and `LiveExpanded*`) plus island layout options.
#[component]
pub fn LiveIsland(props: LiveIslandProps) -> impl IntoElement {
    if let Some(scene) = resolve_scene() {
        provide_context(ActivitySceneHandle(scene.clone()));
        effect(move || {
            let mut margins = IslandMargins::new();
            let mut has_margins = false;
            if let Some(p) = padding_from_edges(props.expanded_margin.get(), None) {
                margins = margins.expanded(p);
                has_margins = true;
            }
            if let Some(p) = padding_from_edges(props.compact_leading_margin.get(), None) {
                margins = margins.compact_leading(p);
                has_margins = true;
            }
            if let Some(p) = padding_from_edges(props.compact_trailing_margin.get(), None) {
                margins = margins.compact_trailing(p);
                has_margins = true;
            }
            if let Some(p) = padding_from_edges(props.minimal_margin.get(), None) {
                margins = margins.minimal(p);
                has_margins = true;
            }

            let mut priorities = Vec::new();
            if let Some(p) = props.leading_priority.get() {
                priorities.push((ExpandedRegion::Leading, p));
            }
            if let Some(p) = props.trailing_priority.get() {
                priorities.push((ExpandedRegion::Trailing, p));
            }
            if let Some(p) = props.center_priority.get() {
                priorities.push((ExpandedRegion::Center, p));
            }
            if let Some(p) = props.bottom_priority.get() {
                priorities.push((ExpandedRegion::Bottom, p));
            }

            let mut below = Vec::new();
            if props.leading_below_if_too_wide.get() {
                below.push(ExpandedRegion::Leading);
            }
            if props.trailing_below_if_too_wide.get() {
                below.push(ExpandedRegion::Trailing);
            }

            scene.set_island_config(IslandConfig {
                margins: has_margins.then_some(margins),
                priorities,
                below_if_too_wide: below,
            });
        });
    }
    invisible_host().child(props.children)
}

/// Leading pill region of the Compact Dynamic Island (max 3 nodes, no interactive controls).
#[component]
pub fn LiveCompactLeading(props: RegionProps) -> impl IntoElement {
    region_view(RegionSlot::CompactLeading, props.children)
}

/// Trailing pill region of the Compact Dynamic Island (max 3 nodes, no interactive controls).
#[component]
pub fn LiveCompactTrailing(props: RegionProps) -> impl IntoElement {
    region_view(RegionSlot::CompactTrailing, props.children)
}

/// Circular Minimal Dynamic Island badge (max 3 nodes, no interactive controls).
#[component]
pub fn LiveMinimal(props: RegionProps) -> impl IntoElement {
    region_view(RegionSlot::Minimal, props.children)
}

/// Leading region of the Expanded Dynamic Island (max 12 nodes).
#[component]
pub fn LiveExpandedLeading(props: RegionProps) -> impl IntoElement {
    region_view(RegionSlot::ExpandedLeading, props.children)
}

/// Trailing region of the Expanded Dynamic Island (max 12 nodes).
#[component]
pub fn LiveExpandedTrailing(props: RegionProps) -> impl IntoElement {
    region_view(RegionSlot::ExpandedTrailing, props.children)
}

/// Center region of the Expanded Dynamic Island (max 12 nodes).
#[component]
pub fn LiveExpandedCenter(props: RegionProps) -> impl IntoElement {
    region_view(RegionSlot::ExpandedCenter, props.children)
}

/// Bottom region of the Expanded Dynamic Island (max 12 nodes).
#[component]
pub fn LiveExpandedBottom(props: RegionProps) -> impl IntoElement {
    region_view(RegionSlot::ExpandedBottom, props.children)
}

/// Small activity family region for Apple Watch Smart Stack (iOS 18+) and CarPlay (iOS 26+).
#[component]
pub fn LiveSmall(props: RegionProps) -> impl IntoElement {
    region_view(RegionSlot::Small, props.children)
}

// ---- Helper to mount an IR node inside a component ------------------------

fn mount_ir_node(
    initial_kind: IrKind,
    initial_common: IrCommon,
    update_fn: impl Fn() -> (IrKind, IrCommon) + 'static,
    children: Option<Prop<Children>>,
) -> impl IntoElement {
    let scene = current_scene();
    let target = current_target();

    if let (Some(scene), Some(target)) = (scene, target) {
        let id = scene.insert_node(target, initial_kind, initial_common);
        if children.is_some() {
            provide_context(ContainerTarget::Node(id));
        }

        let scene_eff = scene.clone();
        effect(move || {
            let (kind, common) = update_fn();
            scene_eff.update_node(id, kind, common);
        });

        let scene_drop = scene;
        cleanup(move || {
            scene_drop.remove_node(id);
        });
    }

    let mut v = invisible_host();
    if let Some(ch) = children {
        v = v.child(ch);
    }
    v
}

// ---- Layout Container Primitives ------------------------------------------

/// The props of [`LiveRow`] (`hstack`).
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveRowProps {
    /// Tailwind classes translated to ActivityKit styles (e.g. `"gap-3 p-4 items-center bg-card rounded-xl"`).
    pub class: Prop<Option<SharedString>>,
    /// Explicit horizontal spacing between children (0–64 pt; overrides `gap-*`).
    pub spacing: Prop<Option<f64>>,
    /// Explicit vertical alignment of children (overrides `items-*`).
    pub alignment: Prop<Option<LiveVerticalAlignment>>,
    /// Explicit background color override (ActivityKit color name, hex, or theme token).
    pub background: Prop<Option<SharedString>>,
    /// Explicit corner radius override (0–64 pt).
    pub corner_radius: Prop<Option<f64>>,
    /// Explicit opacity override (0.0–1.0).
    pub opacity: Prop<Option<f64>>,
    /// Frame alignment when sized.
    pub frame_alignment: Prop<Option<LiveAlignment>>,
    /// Conditional visibility: render only while `true`.
    pub when: Prop<Option<bool>>,
    /// Conditional visibility: render only while `false`.
    pub unless: Prop<Option<bool>>,
    /// Render only while stale (`true`) or only while fresh (`false`).
    pub if_stale: Prop<Option<bool>>,
    /// Render only in StandBy fullscreen (`true`) or outside (`false`).
    pub if_fullscreen: Prop<Option<bool>>,
    /// Enter/exit transition when `when`/`unless` toggles.
    pub transition: Prop<Option<LiveTransition>>,
    /// Mark subtree as privacy-sensitive.
    #[prop(default = false)]
    pub sensitive: Prop<bool>,
    /// Accessibility label combining this container for screen readers.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Accessibility value announced alongside `accessibilityLabel`.
    pub accessibility_value: Prop<Option<SharedString>>,
    /// Accessibility hint describing interaction.
    pub accessibility_hint: Prop<Option<SharedString>>,
    /// Hide this container and its children from assistive technologies.
    #[prop(default = false)]
    pub accessibility_hidden: Prop<bool>,
    /// Child Live Activity nodes (1–12).
    pub children: Prop<Children>,
}

/// Horizontal stack (`hstack`) inside a Live Activity region.
#[component]
pub fn LiveRow(props: LiveRowProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Row {
            spacing: props.spacing.get(),
            alignment: props.alignment.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                background: props.background.get().map(|s| s.to_string()),
                corner_radius: props.corner_radius.get(),
                opacity: props.opacity.get(),
                frame_alignment: props.frame_alignment.get(),
                ..StyleOverrides::default()
            },
            when: props.when.get(),
            unless: props.unless.get(),
            if_stale: props.if_stale.get(),
            if_fullscreen: props.if_fullscreen.get(),
            transition: props.transition.get(),
            sensitive: props.sensitive.get(),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_value: props.accessibility_value.get().map(|s| s.to_string()),
            accessibility_hint: props.accessibility_hint.get().map(|s| s.to_string()),
            accessibility_hidden: props.accessibility_hidden.get(),
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, Some(props.children))
}

/// The props of [`LiveCol`] (`vstack`).
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveColProps {
    /// Tailwind classes translated to ActivityKit styles (e.g. `"gap-1.5 p-3 items-start"`).
    pub class: Prop<Option<SharedString>>,
    /// Explicit vertical spacing between children (0–64 pt; overrides `gap-*`).
    pub spacing: Prop<Option<f64>>,
    /// Explicit horizontal alignment of children (overrides `items-*`).
    pub alignment: Prop<Option<LiveHorizontalAlignment>>,
    /// Explicit background color override.
    pub background: Prop<Option<SharedString>>,
    /// Explicit corner radius override (0–64 pt).
    pub corner_radius: Prop<Option<f64>>,
    /// Explicit opacity override (0.0–1.0).
    pub opacity: Prop<Option<f64>>,
    /// Frame alignment when sized.
    pub frame_alignment: Prop<Option<LiveAlignment>>,
    /// Conditional visibility: render only while `true`.
    pub when: Prop<Option<bool>>,
    /// Conditional visibility: render only while `false`.
    pub unless: Prop<Option<bool>>,
    /// Render only while stale (`true`) or only while fresh (`false`).
    pub if_stale: Prop<Option<bool>>,
    /// Render only in StandBy fullscreen (`true`) or outside (`false`).
    pub if_fullscreen: Prop<Option<bool>>,
    /// Enter/exit transition when `when`/`unless` toggles.
    pub transition: Prop<Option<LiveTransition>>,
    /// Mark subtree as privacy-sensitive.
    #[prop(default = false)]
    pub sensitive: Prop<bool>,
    /// Accessibility label combining this container for screen readers.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Accessibility value announced alongside `accessibilityLabel`.
    pub accessibility_value: Prop<Option<SharedString>>,
    /// Accessibility hint describing interaction.
    pub accessibility_hint: Prop<Option<SharedString>>,
    /// Hide this container and its children from assistive technologies.
    #[prop(default = false)]
    pub accessibility_hidden: Prop<bool>,
    /// Child Live Activity nodes (1–12).
    pub children: Prop<Children>,
}

/// Vertical stack (`vstack`) inside a Live Activity region.
#[component]
pub fn LiveCol(props: LiveColProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Col {
            spacing: props.spacing.get(),
            alignment: props.alignment.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                background: props.background.get().map(|s| s.to_string()),
                corner_radius: props.corner_radius.get(),
                opacity: props.opacity.get(),
                frame_alignment: props.frame_alignment.get(),
                ..StyleOverrides::default()
            },
            when: props.when.get(),
            unless: props.unless.get(),
            if_stale: props.if_stale.get(),
            if_fullscreen: props.if_fullscreen.get(),
            transition: props.transition.get(),
            sensitive: props.sensitive.get(),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_value: props.accessibility_value.get().map(|s| s.to_string()),
            accessibility_hint: props.accessibility_hint.get().map(|s| s.to_string()),
            accessibility_hidden: props.accessibility_hidden.get(),
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, Some(props.children))
}

/// The props of [`LiveZStack`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveZStackProps {
    /// Tailwind classes translated to ActivityKit styles.
    pub class: Prop<Option<SharedString>>,
    /// Two-dimensional overlay alignment (`"center"`, `"topLeading"`, etc.).
    pub alignment: Prop<Option<LiveAlignment>>,
    /// Explicit background color override.
    pub background: Prop<Option<SharedString>>,
    /// Explicit corner radius override (0–64 pt).
    pub corner_radius: Prop<Option<f64>>,
    /// Explicit opacity override (0.0–1.0).
    pub opacity: Prop<Option<f64>>,
    /// Conditional visibility: render only while `true`.
    pub when: Prop<Option<bool>>,
    /// Conditional visibility: render only while `false`.
    pub unless: Prop<Option<bool>>,
    /// Render only while stale (`true`) or only while fresh (`false`).
    pub if_stale: Prop<Option<bool>>,
    /// Render only in StandBy fullscreen (`true`) or outside (`false`).
    pub if_fullscreen: Prop<Option<bool>>,
    /// Enter/exit transition when `when`/`unless` toggles.
    pub transition: Prop<Option<LiveTransition>>,
    /// Mark subtree as privacy-sensitive.
    #[prop(default = false)]
    pub sensitive: Prop<bool>,
    /// Accessibility label combining this stack for screen readers.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Hide from assistive technologies.
    #[prop(default = false)]
    pub accessibility_hidden: Prop<bool>,
    /// Layered child Live Activity nodes (1–12).
    pub children: Prop<Children>,
}

/// Layered overlay stack (`zstack`) inside a Live Activity region.
#[component]
pub fn LiveZStack(props: LiveZStackProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::ZStack {
            alignment: props.alignment.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                background: props.background.get().map(|s| s.to_string()),
                corner_radius: props.corner_radius.get(),
                opacity: props.opacity.get(),
                ..StyleOverrides::default()
            },
            when: props.when.get(),
            unless: props.unless.get(),
            if_stale: props.if_stale.get(),
            if_fullscreen: props.if_fullscreen.get(),
            transition: props.transition.get(),
            sensitive: props.sensitive.get(),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_hidden: props.accessibility_hidden.get(),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, Some(props.children))
}

/// The props of [`LiveSpacer`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveSpacerProps {
    /// Minimum length of the spacer in points (0–256).
    pub min_length: Prop<Option<f64>>,
}

/// Flexible spacer pushing sibling nodes apart inside a [`LiveRow`] or [`LiveCol`].
#[component]
pub fn LiveSpacer(props: LiveSpacerProps) -> impl IntoElement {
    let build = move || {
        (
            IrKind::Spacer {
                min_length: props.min_length.get(),
            },
            IrCommon::default(),
        )
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, None)
}

/// The props of [`LiveDivider`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveDividerProps {
    /// Tailwind classes (such as opacity or tint/background).
    pub class: Prop<Option<SharedString>>,
}

/// Hairline separator inside a Live Activity stack.
#[component]
pub fn LiveDivider(props: LiveDividerProps) -> impl IntoElement {
    let build = move || {
        (
            IrKind::Divider,
            IrCommon {
                class: props.class.get().map(|s| s.to_string()),
                ..IrCommon::default()
            },
        )
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, None)
}

// ---- Content Leaf Primitives ----------------------------------------------

/// The props of [`LiveText`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveTextProps {
    /// Text displayed in the Live Activity (reactive signals update via lightweight `update_layout`).
    pub value: Prop<SharedString>,
    /// Tailwind classes translated to ActivityKit styles (e.g. `"text-sm font-semibold tabular-nums text-foreground"`).
    pub class: Prop<Option<SharedString>>,
    /// ActivityKit system text style (`"headline"`, `"caption"`, etc.; mutually exclusive with `size`).
    pub font: Prop<Option<LiveFont>>,
    /// Explicit font size in points (6–96; mutually exclusive with `font`).
    pub size: Prop<Option<f64>>,
    /// Explicit font weight override.
    pub weight: Prop<Option<LiveFontWeight>>,
    /// Explicit font design override (`"default"`, `"rounded"`, `"serif"`, `"monospaced"`).
    pub design: Prop<Option<LiveFontDesign>>,
    /// Bundled custom font family name (listed in the Widget Extension's `UIAppFonts`).
    pub font_family: Prop<Option<SharedString>>,
    /// Equal-width digits (`tabular-nums`).
    pub monospaced_digit: Prop<Option<bool>>,
    /// Explicit foreground color override (ActivityKit name, hex, or semantic theme token).
    pub color: Prop<Option<SharedString>>,
    /// Explicit background color override.
    pub background: Prop<Option<SharedString>>,
    /// Explicit corner radius override (0–64 pt).
    pub corner_radius: Prop<Option<f64>>,
    /// Explicit opacity override (0.0–1.0).
    pub opacity: Prop<Option<f64>>,
    /// Maximum number of lines (1–10).
    pub line_limit: Prop<Option<u32>>,
    /// Minimum scale factor when shrinking to fit (0.1–1.0).
    pub minimum_scale_factor: Prop<Option<f64>>,
    /// Multi-line text alignment (`"leading"`, `"center"`, `"trailing"`).
    pub text_align: Prop<Option<LiveHorizontalAlignment>>,
    /// How text animates when its value changes (`"numericText"`, `"numericTextDown"`, `"opacity"`, ...).
    pub content_transition: Prop<Option<LiveContentTransition>>,
    /// When `false`, inline as a static literal rather than consuming one of the 32 dynamic value slots (default `true`).
    #[prop(default = true)]
    pub dynamic: Prop<bool>,
    /// Conditional visibility: render only while `true`.
    pub when: Prop<Option<bool>>,
    /// Conditional visibility: render only while `false`.
    pub unless: Prop<Option<bool>>,
    /// Render only while stale (`true`) or only while fresh (`false`).
    pub if_stale: Prop<Option<bool>>,
    /// Render only in StandBy fullscreen (`true`) or outside (`false`).
    pub if_fullscreen: Prop<Option<bool>>,
    /// Enter/exit transition when `when`/`unless` toggles.
    pub transition: Prop<Option<LiveTransition>>,
    /// Mark text as privacy-sensitive.
    #[prop(default = false)]
    pub sensitive: Prop<bool>,
    /// Accessibility label override.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Accessibility value override.
    pub accessibility_value: Prop<Option<SharedString>>,
    /// Accessibility hint override.
    pub accessibility_hint: Prop<Option<SharedString>>,
    /// Hide from assistive technologies.
    #[prop(default = false)]
    pub accessibility_hidden: Prop<bool>,
}

/// Text element inside a Live Activity region.
#[component]
pub fn LiveText(props: LiveTextProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Text {
            value: props.value.get().to_string(),
            dynamic: props.dynamic.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                font: props.font.get(),
                size: props.size.get(),
                weight: props.weight.get(),
                design: props.design.get(),
                font_family: props.font_family.get().map(|s| s.to_string()),
                monospaced_digit: props.monospaced_digit.get(),
                color: props.color.get().map(|s| s.to_string()),
                background: props.background.get().map(|s| s.to_string()),
                corner_radius: props.corner_radius.get(),
                opacity: props.opacity.get(),
                line_limit: props.line_limit.get().map(|l| l.min(10) as u8),
                minimum_scale_factor: props.minimum_scale_factor.get(),
                text_align: props.text_align.get(),
                content_transition: props.content_transition.get(),
                ..StyleOverrides::default()
            },
            when: props.when.get(),
            unless: props.unless.get(),
            if_stale: props.if_stale.get(),
            if_fullscreen: props.if_fullscreen.get(),
            transition: props.transition.get(),
            sensitive: props.sensitive.get(),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_value: props.accessibility_value.get().map(|s| s.to_string()),
            accessibility_hint: props.accessibility_hint.get().map(|s| s.to_string()),
            accessibility_hidden: props.accessibility_hidden.get(),
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, None)
}

/// The props of [`LiveSymbol`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveSymbolProps {
    /// SF Symbol name (e.g. `"waveform"`, `"mic.fill"`, `"shippingbox.fill"`).
    pub name: Prop<SharedString>,
    /// Tailwind classes translated to ActivityKit styles (e.g. `"text-green-400 text-base"`).
    pub class: Prop<Option<SharedString>>,
    /// SF Symbol rendering mode (`"monochrome"`, `"hierarchical"`, `"palette"`, `"multicolor"`).
    pub rendering: Prop<Option<LiveSymbolRendering>>,
    /// Optional variable symbol fill value (`0.0` to `1.0`, e.g. audio waveform / signal bars).
    pub variable_value: Prop<Option<f64>>,
    /// Explicit foreground color override.
    pub color: Prop<Option<SharedString>>,
    /// Explicit font size override (6–96 pt).
    pub size: Prop<Option<f64>>,
    /// Explicit font weight override.
    pub weight: Prop<Option<LiveFontWeight>>,
    /// Content transition when `variableValue` updates.
    pub content_transition: Prop<Option<LiveContentTransition>>,
    /// Conditional visibility: render only while `true`.
    pub when: Prop<Option<bool>>,
    /// Conditional visibility: render only while `false`.
    pub unless: Prop<Option<bool>>,
    /// Render only while stale (`true`) or only while fresh (`false`).
    pub if_stale: Prop<Option<bool>>,
    /// Render only in StandBy fullscreen (`true`) or outside (`false`).
    pub if_fullscreen: Prop<Option<bool>>,
    /// Enter/exit transition.
    pub transition: Prop<Option<LiveTransition>>,
    /// Accessibility label describing the symbol.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Hide decorative symbol from assistive technologies.
    #[prop(default = false)]
    pub accessibility_hidden: Prop<bool>,
}

/// SF Symbol glyph inside a Live Activity region.
#[component]
pub fn LiveSymbol(props: LiveSymbolProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Symbol {
            name: props.name.get().to_string(),
            rendering: props.rendering.get(),
            variable_value: props.variable_value.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                color: props.color.get().map(|s| s.to_string()),
                size: props.size.get(),
                weight: props.weight.get(),
                content_transition: props.content_transition.get(),
                ..StyleOverrides::default()
            },
            when: props.when.get(),
            unless: props.unless.get(),
            if_stale: props.if_stale.get(),
            if_fullscreen: props.if_fullscreen.get(),
            transition: props.transition.get(),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_hidden: props.accessibility_hidden.get(),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, None)
}

/// The props of [`LiveImage`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveImageProps {
    /// Image asset name bundled in the iOS Widget Extension's asset catalog.
    pub asset: Prop<Option<SharedString>>,
    /// PNG file name previously stored via `writeLiveActivityImage(name, bytes)`.
    pub file: Prop<Option<SharedString>>,
    /// Allow image to scale to its frame (default `true`).
    #[prop(default = true)]
    pub resizable: Prop<bool>,
    /// Aspect scaling mode (`"fit"` or `"fill"`).
    pub content_mode: Prop<Option<LiveContentMode>>,
    /// Tailwind classes (sizing, rounded corners, padding, opacity).
    pub class: Prop<Option<SharedString>>,
    /// Accessibility label describing the image.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Hide decorative image from assistive technologies.
    #[prop(default = false)]
    pub accessibility_hidden: Prop<bool>,
}

/// Image node reading either a Widget Extension `asset` or an App Group PNG `file`.
#[component]
pub fn LiveImage(props: LiveImageProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Image {
            asset: props.asset.get().map(|s| s.to_string()),
            file: props.file.get().map(|s| s.to_string()),
            resizable: props.resizable.get(),
            content_mode: props.content_mode.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_hidden: props.accessibility_hidden.get(),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, None)
}

/// The props of [`LivePath`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LivePathProps {
    /// SVG path data (`M L H V C S Q T Z`, max 512 bytes, starting with `M`/`m`).
    pub d: Prop<SharedString>,
    /// ViewBox width (1–1024).
    #[prop(default = 24.0)]
    pub width: Prop<f64>,
    /// ViewBox height (1–1024).
    #[prop(default = 24.0)]
    pub height: Prop<f64>,
    /// Stroke line width (0.5–16 pt); when omitted, the path is filled.
    pub stroke: Prop<Option<f64>>,
    /// Tailwind classes (color, sizing, opacity).
    pub class: Prop<Option<SharedString>>,
    /// Explicit fill/stroke color override.
    pub color: Prop<Option<SharedString>>,
    /// Accessibility label describing the vector shape.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Hide decorative vector path from assistive technologies.
    #[prop(default = false)]
    pub accessibility_hidden: Prop<bool>,
}

/// Custom vector SVG path rendered natively in the Widget Extension and simulator.
#[component]
pub fn LivePath(props: LivePathProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Path {
            d: props.d.get().to_string(),
            width: props.width.get(),
            height: props.height.get(),
            stroke: props.stroke.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                color: props.color.get().map(|s| s.to_string()),
                ..StyleOverrides::default()
            },
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_hidden: props.accessibility_hidden.get(),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, None)
}

/// The props of [`LiveProgress`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveProgressProps {
    /// Progress fraction from `0.0` to `1.0` (reactive updates use lightweight `update_layout`).
    pub value: Prop<f64>,
    /// Visual shape (`"linear"` bar or `"circular"` ring).
    #[prop(default)]
    pub kind: Prop<LiveIndicatorKind>,
    /// Tailwind classes (e.g. `"accent-primary w-full"`).
    pub class: Prop<Option<SharedString>>,
    /// Explicit tint color override.
    pub tint: Prop<Option<SharedString>>,
    /// Conditional visibility: render only while `true`.
    pub when: Prop<Option<bool>>,
    /// Conditional visibility: render only while `false`.
    pub unless: Prop<Option<bool>>,
    /// Accessibility label.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Accessibility value (e.g. `"60 percent"`).
    pub accessibility_value: Prop<Option<SharedString>>,
}

/// Linear or circular progress indicator inside a Live Activity.
#[component]
pub fn LiveProgress(props: LiveProgressProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Progress {
            value: props.value.get(),
            kind: props.kind.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                tint: props.tint.get().map(|s| s.to_string()),
                ..StyleOverrides::default()
            },
            when: props.when.get(),
            unless: props.unless.get(),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_value: props.accessibility_value.get().map(|s| s.to_string()),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, None)
}

/// The props of [`LiveGauge`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveGaugeProps {
    /// Current gauge value.
    pub value: Prop<f64>,
    /// Minimum range value (default `0.0`).
    #[prop(default = 0.0)]
    pub min: Prop<f64>,
    /// Maximum range value (default `1.0`).
    #[prop(default = 1.0)]
    pub max: Prop<f64>,
    /// Visual shape (`"linear"` or `"circular"`).
    #[prop(default)]
    pub kind: Prop<LiveIndicatorKind>,
    /// Tailwind classes (e.g. `"accent-emerald-400"`).
    pub class: Prop<Option<SharedString>>,
    /// Explicit tint color override.
    pub tint: Prop<Option<SharedString>>,
    /// Accessibility label.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Accessibility value.
    pub accessibility_value: Prop<Option<SharedString>>,
}

/// Linear or circular bounded gauge inside a Live Activity.
#[component]
pub fn LiveGauge(props: LiveGaugeProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Gauge {
            value: props.value.get(),
            min: props.min.get(),
            max: props.max.get(),
            kind: props.kind.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                tint: props.tint.get().map(|s| s.to_string()),
                ..StyleOverrides::default()
            },
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_value: props.accessibility_value.get().map(|s| s.to_string()),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, None)
}

/// The props of [`LiveTimer`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveTimerProps {
    /// Start timestamp in Unix epoch milliseconds.
    pub start: Prop<u64>,
    /// End timestamp in Unix epoch milliseconds (must be greater than `start`).
    pub end: Prop<u64>,
    /// Whether the timer counts down toward `end` (`true`, default) or counts up from `start` (`false`).
    #[prop(default = true)]
    pub counts_down: Prop<bool>,
    /// Tailwind classes (e.g. `"text-xs font-medium tabular-nums text-muted-foreground"`).
    pub class: Prop<Option<SharedString>>,
    /// Explicit system text style override.
    pub font: Prop<Option<LiveFont>>,
    /// Explicit foreground color override.
    pub color: Prop<Option<SharedString>>,
    /// Conditional visibility: render only while `true`.
    pub when: Prop<Option<bool>>,
    /// Conditional visibility: render only while `false`.
    pub unless: Prop<Option<bool>>,
    /// Render only while stale (`true`) or only while fresh (`false`).
    pub if_stale: Prop<Option<bool>>,
}

/// System-driven ticking timer (`timerText`) that updates autonomously on the
/// iOS Lock Screen and Dynamic Island even while the app is suspended.
#[component]
pub fn LiveTimer(props: LiveTimerProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Timer {
            start: props.start.get(),
            end: props.end.get(),
            counts_down: props.counts_down.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                font: props.font.get(),
                color: props.color.get().map(|s| s.to_string()),
                monospaced_digit: Some(true),
                ..StyleOverrides::default()
            },
            when: props.when.get(),
            unless: props.unless.get(),
            if_stale: props.if_stale.get(),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, None)
}

// ---- Interactive Control Primitives ---------------------------------------

/// The props of [`Button`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveButtonProps {
    /// Unique action identifier (`^[A-Za-z0-9][A-Za-z0-9._:-]{0,63}$`) delivered with taps.
    pub action_id: Prop<SharedString>,
    /// Tailwind classes (padding, background, corner radius, tint).
    pub class: Prop<Option<SharedString>>,
    /// SwiftUI button presentation chrome (`"automatic"`, `"bordered"`, `"borderedProminent"`, `"plain"`).
    pub button_style: Prop<Option<LiveButtonStyle>>,
    /// Explicit button tint color override.
    pub tint: Prop<Option<SharedString>>,
    /// Conditional visibility: render only while `true`.
    pub when: Prop<Option<bool>>,
    /// Conditional visibility: render only while `false`.
    pub unless: Prop<Option<bool>>,
    /// Accessibility label.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Accessibility hint.
    pub accessibility_hint: Prop<Option<SharedString>>,
    /// Button label content (typically `<Text />`, `<Symbol />`, or `<Row />`).
    pub children: Prop<Children>,
}

/// Events emitted by [`Button`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum LiveButtonEvent {
    /// The button was tapped in the Lock Screen, Expanded Dynamic Island, Android notification, or Simulator.
    Press,
}

/// Interactive action button inside `LiveLockScreen` or `LiveExpanded*` regions (iOS 17.2+, Android, and Simulator).
#[component]
pub fn LiveButton(props: LiveButtonProps, cx: Scope<LiveButtonEvent>) -> impl IntoElement {
    if let Some(scene) = current_scene() {
        let current_reg = stored((String::new(), 0_u64));
        let scene_reg = scene.clone();
        effect(move || {
            let next_id = props.action_id.get().to_string();
            let (prev_id, prev_handle) = current_reg.get();
            if prev_id != next_id {
                if !prev_id.is_empty() {
                    scene_reg.unregister_action(&prev_id, prev_handle);
                }
                let next_handle = if !next_id.is_empty() {
                    scene_reg.register_action(
                        next_id.clone(),
                        Rc::new(move |_| cx.emit(LiveButtonEvent::Press)),
                    )
                } else {
                    0
                };
                current_reg.replace((next_id, next_handle));
            }
        });
        let scene_drop = scene;
        cleanup(move || {
            if let Some((prev_id, prev_handle)) = current_reg.try_with(|v| v.clone())
                && !prev_id.is_empty()
            {
                scene_drop.unregister_action(&prev_id, prev_handle);
            }
        });
    }

    let build = move || {
        let kind = IrKind::Button {
            action_id: props.action_id.get().to_string(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                button_style: props.button_style.get(),
                tint: props.tint.get().map(|s| s.to_string()),
                ..StyleOverrides::default()
            },
            when: props.when.get(),
            unless: props.unless.get(),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            accessibility_hint: props.accessibility_hint.get().map(|s| s.to_string()),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, Some(props.children))
}

/// The props of [`Toggle`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveToggleProps {
    /// Unique action identifier delivered with switch taps.
    pub action_id: Prop<SharedString>,
    /// Current boolean switch state (updates cleanly via `update_layout`).
    pub checked: Prop<bool>,
    /// Tailwind classes.
    pub class: Prop<Option<SharedString>>,
    /// Explicit switch tint color override.
    pub tint: Prop<Option<SharedString>>,
    /// Conditional visibility: render only while `true`.
    pub when: Prop<Option<bool>>,
    /// Conditional visibility: render only while `false`.
    pub unless: Prop<Option<bool>>,
    /// Accessibility label.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Label rendered beside the switch.
    pub children: Prop<Children>,
}

/// Change payload emitted by [`Toggle`].
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LiveToggleChangeEvent {
    /// The next switch state requested by the user.
    pub checked: bool,
}

/// Events emitted by [`Toggle`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum LiveToggleEvent {
    /// The user tapped the toggle requesting `checked`.
    Change(LiveToggleChangeEvent),
}

/// Interactive switch control inside `LiveLockScreen` or `LiveExpanded*` regions (iOS 17.2+, Android, and Simulator).
#[component]
pub fn LiveToggle(props: LiveToggleProps, cx: Scope<LiveToggleEvent>) -> impl IntoElement {
    if let Some(scene) = current_scene() {
        let current_reg = stored((String::new(), 0_u64));
        let scene_reg = scene.clone();
        effect(move || {
            let next_id = props.action_id.get().to_string();
            let (prev_id, prev_handle) = current_reg.get();
            if prev_id != next_id {
                if !prev_id.is_empty() {
                    scene_reg.unregister_action(&prev_id, prev_handle);
                }
                let next_handle = if !next_id.is_empty() {
                    scene_reg.register_action(
                        next_id.clone(),
                        Rc::new(move |on| {
                            if let Some(checked) = on {
                                cx.emit(LiveToggleEvent::Change(LiveToggleChangeEvent { checked }));
                            }
                        }),
                    )
                } else {
                    0
                };
                current_reg.replace((next_id, next_handle));
            }
        });
        let scene_drop = scene;
        cleanup(move || {
            if let Some((prev_id, prev_handle)) = current_reg.try_with(|v| v.clone())
                && !prev_id.is_empty()
            {
                scene_drop.unregister_action(&prev_id, prev_handle);
            }
        });
    }

    let build = move || {
        let kind = IrKind::Toggle {
            action_id: props.action_id.get().to_string(),
            checked: props.checked.get(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            style_overrides: StyleOverrides {
                tint: props.tint.get().map(|s| s.to_string()),
                ..StyleOverrides::default()
            },
            when: props.when.get(),
            unless: props.unless.get(),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, Some(props.children))
}

/// The props of [`Link`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveLinkProps {
    /// Deep-link URL opened when tapping the child (RFC 3986 URI with scheme, e.g. `"myapp://order/42"`).
    pub url: Prop<SharedString>,
    /// Tailwind classes.
    pub class: Prop<Option<SharedString>>,
    /// Accessibility label.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Child content wrapped by the link.
    pub children: Prop<Children>,
}

/// Deep-link wrapper opening the app with `url` when tapped in `LiveLockScreen` or `LiveExpanded*`.
#[component]
pub fn LiveLink(props: LiveLinkProps) -> impl IntoElement {
    let build = move || {
        let kind = IrKind::Link {
            url: props.url.get().to_string(),
        };
        let common = IrCommon {
            class: props.class.get().map(|s| s.to_string()),
            accessibility_label: props.accessibility_label.get().map(|s| s.to_string()),
            ..IrCommon::default()
        };
        (kind, common)
    };
    let (k, c) = build();
    mount_ir_node(k, c, build, Some(props.children))
}

/// Keep `BTreeMap` import available for future custom node helper.
#[allow(dead_code)]
pub(crate) fn _empty_custom_props() -> BTreeMap<String, activitykit::Value> {
    BTreeMap::new()
}
