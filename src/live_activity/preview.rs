//! Interactive [`LiveActivityPreview`] component that renders live
//! [`SimulatedActivity`] trees directly in NSH (`Compact`, `Minimal`,
//! `Expanded`, and `LockScreen` presentations) using the exact compiled
//! `activitykit` `Layout` + `Style` + `Values` payload.

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use activitykit::Value;
use activitykit::layout::{
    Alignment, Bindable, ButtonStyle, Color as AkColor, ColorName, Dimension, Element, Font,
    FontDesign, FontWeight as AkWeight, HorizontalAlignment, ImageSource, IndicatorKind, Node,
    Padding, Style as AkStyle, VerticalAlignment,
};
use nsh_base::{button, theme};
use nsh_core::canvas::{Drawing, LineCap, LineJoin};
use nsh_core::geometry::{Bounds, size};
use nsh_core::{Color as NshColor, Hsla, SvgPaint, prelude::*};
use svgtypes::{SimplePathSegment, SimplifyingPathParser};

use super::bridge::{host_store_signal, preview_mounted, preview_unmounted};
use super::components::{HostSceneRouter, JsRenderHost, live_activity_host};
use super::simulator::{SimulatedActivity, shared_simulator};
use super::types::{LiveActivityPhase, LivePresentationMode};

/// The props of [`LiveActivityPreview`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct LiveActivityPreviewProps {
    /// Optional activity key to filter by; when omitted, previews the latest
    /// active simulated Live Activity.
    pub activity_key: Prop<Option<SharedString>>,
    /// Initial presentation mode (`"compact"`, `"minimal"`, `"expanded"`, or
    /// `"lockScreen"`). Defaults to `"compact"`.
    #[prop(default)]
    pub mode: Prop<LivePresentationMode>,
    /// Whether to display the mode switcher, Stale/StandBy toggles, and JSON
    /// contract inspector bar (default `true`).
    #[prop(default = true)]
    pub show_controls: Prop<bool>,
    /// Whether to automatically embed a hidden [`LiveActivityHost`](super::components::LiveActivityHost)
    /// when no external host is mounted (default `true`).
    #[prop(default = true)]
    pub embed_host: Prop<bool>,
}

/// Interactive iOS Dynamic Island & Lock Screen simulator preview.
///
/// Mounting this component automatically enables [`SimulatorBackend`](super::simulator::SimulatorBackend)
/// on Desktop and Web, renders the real compiled `activitykit` layout tree in
/// Compact / Minimal / Expanded / Lock Screen modes, and routes button/toggle
/// clicks back into the originating Live Activity callbacks.
#[component]
pub fn LiveActivityPreview(
    props: LiveActivityPreviewProps,
    cx: Scope<NoEvent>,
) -> impl IntoElement {
    let js_host = use_context::<JsRenderHost>()
        .map(|h| h.0)
        .unwrap_or_else(|| cx.__host());
    provide_context(JsRenderHost(js_host));
    let router = use_context::<HostSceneRouter>().unwrap_or_default();
    provide_context(router);

    preview_mounted();
    cleanup(preview_unmounted);

    // Embed `<LiveActivityHost />` automatically unless the app already mounted one.
    let should_embed_host =
        props.embed_host.get_untracked() && host_store_signal().with(|s| s.host_mounts.get() == 0);

    let active_mode = signal(props.mode.get_untracked());
    effect(move || {
        active_mode.set(props.mode.get());
    });

    let show_json = signal(false);
    let standby = signal(false);
    let sim_tick = signal(0_u64);
    let clock_tick = signal(0_u64);

    // Subscribe to simulator mutations without polling.
    let (tx, rx) = activitykit::async_channel::unbounded::<()>();
    shared_simulator().on_change(move || {
        let _ = tx.try_send(());
    });
    spawn(async move {
        while rx.recv().await.is_ok() {
            sim_tick.update(|v| *v = v.wrapping_add(1));
        }
    });

    // 1 Hz ticker for live `<Timer>` nodes inside the preview.
    spawn(async move {
        loop {
            timer(Duration::from_secs(1)).await;
            clock_tick.update(|v| *v = v.wrapping_add(1));
        }
    });

    let current_activity = computed(move || {
        let _ = sim_tick.get();
        let key = props.activity_key.get();
        shared_simulator().snapshot_for(key.as_deref())
    });

    let controls_bar = when(props.show_controls, move || {
        let act = current_activity.get();
        let mode_btn = move |target: LivePresentationMode, label: &'static str| {
            let selected = move || active_mode.get() == target;
            button()
                .px_2p5()
                .py_1()
                .rounded_md()
                .items_center()
                .justify_center()
                .style_with(move |s| {
                    if selected() {
                        s.bg(theme().primary)
                    } else {
                        s.bg(theme().muted)
                    }
                })
                .on_press(move || active_mode.set(target))
                .child(
                    text(label)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if selected() {
                                theme().primary_foreground
                            } else {
                                theme().muted_foreground
                            }
                        }),
                )
        };

        let stale_key = act.as_ref().map(|a| a.activity_key.clone());
        let has_stale_key = stale_key.is_some();
        let is_stale = act.as_ref().is_some_and(|a| a.is_stale_simulated);

        view()
            .w_full()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(mode_btn(LivePresentationMode::Compact, "Compact"))
                    .child(mode_btn(LivePresentationMode::Minimal, "Minimal"))
                    .child(mode_btn(LivePresentationMode::Expanded, "Expanded"))
                    .child(mode_btn(LivePresentationMode::LockScreen, "Lock Screen")),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .child(when(
                        move || has_stale_key,
                        move || {
                            let key_clone = stale_key.clone().unwrap_or_default();
                            button()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .border_1()
                                .border_color(move || theme().border)
                                .items_center()
                                .justify_center()
                                .style_with(move |s| {
                                    if is_stale {
                                        s.bg(theme().destructive.opacity(0.16))
                                    } else {
                                        s.bg(theme().background)
                                    }
                                })
                                .on_press(move || {
                                    shared_simulator().set_simulated_stale(&key_clone, !is_stale);
                                })
                                .child(
                                    text(if is_stale { "Stale: ON" } else { "Stale" })
                                        .text_xs()
                                        .text_color(move || {
                                            if is_stale {
                                                theme().destructive
                                            } else {
                                                theme().muted_foreground
                                            }
                                        }),
                                )
                        },
                    ))
                    .child(
                        button()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .border_1()
                            .border_color(move || theme().border)
                            .items_center()
                            .justify_center()
                            .style_with(move |s| {
                                if standby.get() {
                                    s.bg(theme().accent)
                                } else {
                                    s.bg(theme().background)
                                }
                            })
                            .on_press(move || standby.update(|v| *v = !*v))
                            .child(
                                text(move || {
                                    if standby.get() {
                                        "StandBy: ON"
                                    } else {
                                        "StandBy"
                                    }
                                })
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                            ),
                    )
                    .child(
                        button()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .border_1()
                            .border_color(move || theme().border)
                            .items_center()
                            .justify_center()
                            .style_with(move |s| {
                                if show_json.get() {
                                    s.bg(theme().accent)
                                } else {
                                    s.bg(theme().background)
                                }
                            })
                            .on_press(move || show_json.update(|v| *v = !*v))
                            .child(
                                text("JSON")
                                    .text_xs()
                                    .text_color(move || theme().muted_foreground),
                            ),
                    ),
            )
    });

    let stage = dynamic(move || {
        let tick_secs = clock_tick.get();
        let mode = active_mode.get();
        let is_standby = standby.get();
        let act = current_activity.get();
        let dark_env = dark();

        let Some(act) = act else {
            return view()
                .w_full()
                .min_h(px(120.0))
                .items_center()
                .justify_center()
                .gap_2()
                .py_6()
                .child(
                    // Idle Dynamic Island pill
                    view()
                        .w(px(126.0))
                        .h(px(36.0))
                        .rounded_full()
                        .bg(rgb(0x09090b))
                        .items_center()
                        .justify_center()
                        .child(camera_lens()),
                )
                .child(
                    text("No active Live Activity")
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                )
                .into_element();
        };

        let ctx = RenderCtx {
            act: &act,
            dark_surface: mode != LivePresentationMode::LockScreen || dark_env,
            is_stale: act.is_stale_simulated,
            is_fullscreen: is_standby && mode == LivePresentationMode::LockScreen,
            elapsed_secs: tick_secs,
        };

        let keyline_color = act
            .layout
            .keyline
            .as_ref()
            .and_then(|k| resolve_bindable_color(k, &act.values, true));

        let body = match mode {
            LivePresentationMode::Compact => render_compact(&ctx, keyline_color, active_mode),
            LivePresentationMode::Minimal => render_minimal(&ctx, keyline_color, active_mode),
            LivePresentationMode::Expanded => render_expanded(&ctx, keyline_color, active_mode),
            LivePresentationMode::LockScreen => render_lock_screen(&ctx, dark_env),
        };

        let status_line = format!(
            "{} · {:?} · rev {}",
            act.activity_key, act.state, act.revision
        );

        view()
            .w_full()
            .min_h(px(120.0))
            .items_center()
            .justify_center()
            .gap_3()
            .py_4()
            .child(body)
            .child(
                text(status_line)
                    .text_xs()
                    .tabular_nums()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element()
    });

    let json_drawer = when(
        move || show_json.get() && current_activity.get().is_some(),
        move || {
            let json = current_activity
                .get()
                .map(|a| a.json_contract)
                .unwrap_or_default();
            view()
                .w_full()
                .rounded_lg()
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().muted.opacity(0.45))
                .p_3()
                .child(text(json).text_xs().text_color(move || theme().foreground))
        },
    );

    view()
        .w_full()
        .rounded_xl()
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .p_4()
        .gap_3()
        .child(when(move || should_embed_host, live_activity_host))
        .child(controls_bar)
        .child(stage)
        .child(json_drawer)
}

// ---- Presentations --------------------------------------------------------

fn camera_lens() -> View {
    view()
        .w(px(12.0))
        .h(px(12.0))
        .rounded_full()
        .bg(rgb(0x18181b))
        .border_1()
        .border_color(rgb(0x27272a))
}

fn default_island_symbol(act: &SimulatedActivity) -> Node {
    find_first_symbol(&act.layout.lock_screen)
        .unwrap_or_else(|| activitykit::layout::symbol("circle.fill"))
}

fn find_first_symbol(node: &Node) -> Option<Node> {
    match &node.element {
        Element::Symbol { .. } => Some(node.clone()),
        Element::Vstack { children, .. }
        | Element::Hstack { children, .. }
        | Element::Zstack { children, .. } => children.iter().find_map(find_first_symbol),
        Element::Button { child, .. }
        | Element::Toggle { child, .. }
        | Element::Link { child, .. } => find_first_symbol(child),
        _ => None,
    }
}

fn apply_padding<T: Styled>(mut v: T, pad: Padding) -> T {
    match pad {
        Padding::All(p) => v = v.p(px(p as f32)),
        Padding::Edges([t, l, b, r]) => {
            v = v
                .pt(px(t as f32))
                .pl(px(l as f32))
                .pb(px(b as f32))
                .pr(px(r as f32));
        }
        _ => {}
    }
    v
}

/// Applies SwiftUI 2D `Alignment` to a flex-column NSH `View`
/// (cross axis = horizontal via `items_*`, main axis = vertical via `justify_*`).
fn apply_2d_alignment(v: View, align: Alignment) -> View {
    match align {
        Alignment::Center => v.items_center().justify_center(),
        Alignment::Leading => v.items_start().justify_center(),
        Alignment::Trailing => v.items_end().justify_center(),
        Alignment::Top => v.items_center().justify_start(),
        Alignment::Bottom => v.items_center().justify_end(),
        Alignment::TopLeading => v.items_start().justify_start(),
        Alignment::TopTrailing => v.items_end().justify_start(),
        Alignment::BottomLeading => v.items_start().justify_end(),
        Alignment::BottomTrailing => v.items_end().justify_end(),
        _ => v.items_center().justify_center(),
    }
}

fn apply_vertical_alignment(v: View, align: Alignment) -> View {
    match align {
        Alignment::Top | Alignment::TopLeading | Alignment::TopTrailing => v.justify_start(),
        Alignment::Bottom | Alignment::BottomLeading | Alignment::BottomTrailing => v.justify_end(),
        _ => v.justify_center(),
    }
}

fn render_compact(
    ctx: &RenderCtx<'_>,
    keyline: Option<Hsla>,
    mode_sig: Signal<LivePresentationMode>,
) -> AnyElement {
    let island = ctx.act.layout.island.as_ref();
    let margins = island.and_then(|i| i.margins.as_ref());
    let leading_node = island
        .and_then(|i| i.compact_leading.clone())
        .unwrap_or_else(|| default_island_symbol(ctx.act));
    let trailing_node = island.and_then(|i| i.compact_trailing.clone());

    let mut pill = button()
        .min_w(px(220.0))
        .h(px(38.0))
        .px_3p5()
        .rounded_full()
        .bg(rgb(0x09090b))
        .items_center()
        .justify_center()
        .accessibility_label("Dynamic Island compact pill — tap to expand")
        .on_press(move || mode_sig.set(LivePresentationMode::Expanded));

    if let Some(kl) = keyline {
        pill = pill.border_1().border_color(kl);
    } else {
        pill = pill.border_1().border_color(rgb(0x27272a));
    }

    let mut leading_slot = view()
        .flex_1()
        .h_full()
        .flex_row()
        .items_center()
        .justify_start();
    if let Some(pad) = margins.and_then(|m| m.compact_leading) {
        leading_slot = apply_padding(leading_slot, pad);
    }
    if let Some(el) = render_node(ctx, &leading_node, ParentAxis::Horizontal) {
        leading_slot = leading_slot.child(el);
    }

    let mut trailing_slot = view()
        .flex_1()
        .h_full()
        .flex_row()
        .items_center()
        .justify_end();
    if let Some(pad) = margins.and_then(|m| m.compact_trailing) {
        trailing_slot = apply_padding(trailing_slot, pad);
    }
    if let Some(el) = trailing_node
        .as_ref()
        .and_then(|n| render_node(ctx, n, ParentAxis::Horizontal))
    {
        trailing_slot = trailing_slot.child(el);
    } else {
        trailing_slot = trailing_slot.child(view().w(px(16.0)));
    }

    pill.child(
        view()
            .w_full()
            .h_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .child(leading_slot)
            .child(
                view()
                    .flex_shrink_0()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .child(camera_lens()),
            )
            .child(trailing_slot),
    )
    .into_element()
}

fn render_minimal(
    ctx: &RenderCtx<'_>,
    keyline: Option<Hsla>,
    mode_sig: Signal<LivePresentationMode>,
) -> AnyElement {
    let island = ctx.act.layout.island.as_ref();
    let minimal_node = island
        .and_then(|i| i.minimal.clone())
        .unwrap_or_else(|| default_island_symbol(ctx.act));

    let mut inner = view().w_full().h_full().items_center().justify_center();
    if let Some(pad) = island
        .and_then(|i| i.margins.as_ref())
        .and_then(|m| m.minimal)
    {
        inner = apply_padding(inner, pad);
    }
    if let Some(el) = render_node(ctx, &minimal_node, ParentAxis::Overlay) {
        inner = inner.child(el);
    }

    let mut badge = button()
        .w(px(38.0))
        .h(px(38.0))
        .rounded_full()
        .bg(rgb(0x09090b))
        .items_center()
        .justify_center()
        .accessibility_label("Dynamic Island minimal badge — tap to expand")
        .on_press(move || mode_sig.set(LivePresentationMode::Expanded))
        .child(inner);

    if let Some(kl) = keyline {
        badge = badge.border_1().border_color(kl);
    } else {
        badge = badge.border_1().border_color(rgb(0x27272a));
    }

    view()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            view()
                .w(px(126.0))
                .h(px(38.0))
                .rounded_full()
                .bg(rgb(0x09090b))
                .border_1()
                .border_color(rgb(0x27272a))
                .items_center()
                .justify_center()
                .child(camera_lens()),
        )
        .child(badge)
        .into_element()
}

fn render_expanded(
    ctx: &RenderCtx<'_>,
    keyline: Option<Hsla>,
    mode_sig: Signal<LivePresentationMode>,
) -> AnyElement {
    let island = ctx.act.layout.island.as_ref();
    let expanded = island.and_then(|i| i.expanded.as_ref());
    let mut card = view()
        .w_full()
        .max_w(px(364.0))
        .rounded(px(36.0))
        .bg(rgb(0x09090b))
        .gap_3();

    if let Some(pad) = island
        .and_then(|i| i.margins.as_ref())
        .and_then(|m| m.expanded)
    {
        card = apply_padding(card, pad);
    } else {
        card = card.p_4();
    }

    if let Some(kl) = keyline {
        card = card.border_1().border_color(kl);
    } else {
        card = card.border_1().border_color(rgb(0x27272a));
    }

    if let Some(exp) = expanded {
        let mut leading_slot = view()
            .flex_1()
            .min_w(px(0.0))
            .flex_row()
            .items_center()
            .justify_start();
        if let Some(el) = exp
            .leading
            .as_ref()
            .and_then(|n| render_node(ctx, n, ParentAxis::Horizontal))
        {
            leading_slot = leading_slot.child(el);
        }

        let mut trailing_slot = view()
            .flex_1()
            .min_w(px(0.0))
            .flex_row()
            .items_center()
            .justify_end();
        if let Some(el) = exp
            .trailing
            .as_ref()
            .and_then(|n| render_node(ctx, n, ParentAxis::Horizontal))
        {
            trailing_slot = trailing_slot.child(el);
        }

        // Top row: leading | camera/collapse (dead-center) | trailing
        let top_row = view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(leading_slot)
            .child(
                button()
                    .flex_shrink_0()
                    .px_2p5()
                    .py_1()
                    .rounded_full()
                    .bg(rgb(0x18181b))
                    .items_center()
                    .justify_center()
                    .accessibility_label("Collapse Dynamic Island")
                    .on_press(move || mode_sig.set(LivePresentationMode::Compact))
                    .child(camera_lens()),
            )
            .child(trailing_slot);
        card = card.child(top_row);

        if let Some(el) = exp
            .center
            .as_ref()
            .and_then(|c| render_node(ctx, c, ParentAxis::Vertical))
        {
            card = card.child(view().w_full().items_center().justify_center().child(el));
        }
        if let Some(el) = exp
            .bottom
            .as_ref()
            .and_then(|b| render_node(ctx, b, ParentAxis::Vertical))
        {
            card = card.child(view().w_full().flex_col().child(el));
        }
    } else {
        // Matches iOS ActivityKit default when `expanded` is omitted: lock screen in bottom region.
        card = card.child(
            view().w_full().items_center().justify_center().child(
                button()
                    .flex_shrink_0()
                    .px_2p5()
                    .py_1()
                    .rounded_full()
                    .bg(rgb(0x18181b))
                    .items_center()
                    .justify_center()
                    .on_press(move || mode_sig.set(LivePresentationMode::Compact))
                    .child(camera_lens()),
            ),
        );
        if let Some(el) = render_node(ctx, &ctx.act.layout.lock_screen, ParentAxis::Vertical) {
            card = card.child(el);
        }
    }

    card.into_element()
}

fn render_lock_screen(ctx: &RenderCtx<'_>, dark_env: bool) -> AnyElement {
    let custom_bg = ctx
        .act
        .layout
        .background
        .as_ref()
        .and_then(|b| resolve_bindable_color(b, &ctx.act.values, dark_env));

    let mut card = view()
        .w_full()
        .max_w(px(364.0))
        .rounded(px(24.0))
        .border_1()
        .border_color(move || theme().border)
        .overflow_hidden();

    if let Some(bg) = custom_bg {
        card = card.bg(bg);
    } else {
        card = card.bg(move || theme().popover);
    }

    if ctx.is_fullscreen {
        card = card.min_h(px(140.0)).justify_center().py_4();
    }

    if let Some(el) = render_node(ctx, &ctx.act.layout.lock_screen, ParentAxis::Vertical) {
        card = card.child(el);
    }

    card.into_element()
}

// ---- Recursive Node Renderer ----------------------------------------------

struct RenderCtx<'a> {
    act: &'a SimulatedActivity,
    dark_surface: bool,
    is_stale: bool,
    is_fullscreen: bool,
    elapsed_secs: u64,
}

impl<'a> RenderCtx<'a> {
    fn style_of(&self, token: Option<&str>) -> Option<&'a AkStyle> {
        token.and_then(|t| self.act.styles.get(t))
    }

    fn value_of(&self, key: &str) -> Option<&'a Value> {
        self.act.values.get(key)
    }

    fn is_truthy(&self, key: &str) -> bool {
        match self.value_of(key) {
            Some(Value::Bool(b)) => *b,
            Some(Value::Number(n)) => *n != 0.0,
            Some(Value::Text(s)) => !s.is_empty(),
            _ => false,
        }
    }

    fn default_fg(&self) -> Hsla {
        if self.dark_surface {
            rgb(0xffffff).to_hsla()
        } else {
            theme().popover_foreground.light
        }
    }

    fn resolve_color_opt(&self, c: Option<&Bindable<AkColor>>) -> Option<Hsla> {
        c.and_then(|b| resolve_bindable_color(b, &self.act.values, self.dark_surface))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ParentAxis {
    Horizontal,
    Vertical,
    Overlay,
}

fn is_node_visible(ctx: &RenderCtx<'_>, node: &Node) -> bool {
    if let Some(ref key) = node.r#if
        && !ctx.is_truthy(key)
    {
        return false;
    }
    if let Some(ref key) = node.unless
        && ctx.is_truthy(key)
    {
        return false;
    }
    if let Some(want_stale) = node.if_stale
        && want_stale != ctx.is_stale
    {
        return false;
    }
    if let Some(want_fs) = node.if_fullscreen
        && want_fs != ctx.is_fullscreen
    {
        return false;
    }
    true
}

/// Returns true when a node naturally expands horizontally under SwiftUI's layout
/// rules (explicit `maxWidth: .infinity`, `Spacer`, `Divider`, linear `Progress`
/// or `Gauge`, or a stack containing a horizontally-expanding child).
fn node_expands_horizontally(ctx: &RenderCtx<'_>, node: &Node) -> bool {
    if !is_node_visible(ctx, node) {
        return false;
    }
    if ctx
        .style_of(node.style.as_deref())
        .and_then(|s| s.frame.as_ref())
        .and_then(|f| f.max_width)
        == Some(Dimension::Infinity)
    {
        return true;
    }
    match &node.element {
        Element::Spacer { .. } | Element::Divider { .. } => true,
        Element::Progress { kind, .. } | Element::Gauge { kind, .. } => {
            !matches!(kind, Some(IndicatorKind::Circular))
        }
        Element::Hstack { children, .. }
        | Element::Vstack { children, .. }
        | Element::Zstack { children, .. } => {
            children.iter().any(|c| node_expands_horizontally(ctx, c))
        }
        Element::Link { child, .. } => node_expands_horizontally(ctx, child),
        _ => false,
    }
}

fn render_node(ctx: &RenderCtx<'_>, node: &Node, axis: ParentAxis) -> Option<AnyElement> {
    if !is_node_visible(ctx, node) {
        return None;
    }

    let style = ctx.style_of(node.style.as_deref());
    let expands_h = node_expands_horizontally(ctx, node);
    let is_button = matches!(&node.element, Element::Button { .. });
    let is_container = matches!(
        &node.element,
        Element::Hstack { .. } | Element::Vstack { .. } | Element::Zstack { .. }
    );
    let is_linear_bar = matches!(
        &node.element,
        Element::Progress { kind, .. } | Element::Gauge { kind, .. }
            if !matches!(kind, Some(IndicatorKind::Circular))
    ) || matches!(&node.element, Element::Divider { .. });

    let has_outer_box = style.is_some_and(|st| {
        if is_button {
            st.frame.is_some()
        } else {
            st.padding.is_some()
                || st.frame.is_some()
                || st.background.is_some()
                || st.corner_radius.is_some()
                || st.opacity.is_some()
        }
    });

    let inner: AnyElement = match &node.element {
        Element::Vstack {
            children,
            spacing,
            alignment,
            ..
        } => {
            let mut v = view().flex_col();
            if let Some(sp) = spacing {
                v = v.gap(px(*sp as f32));
            }
            match alignment.unwrap_or(HorizontalAlignment::Center) {
                HorizontalAlignment::Leading => v = v.items_start(),
                HorizontalAlignment::Center => v = v.items_center(),
                HorizontalAlignment::Trailing => v = v.items_end(),
                _ => {}
            }
            if expands_h {
                if !has_outer_box && axis == ParentAxis::Horizontal {
                    v = v.flex_1().min_w(px(0.0));
                } else {
                    v = v.w_full();
                }
            }
            for child in children {
                if let Some(el) = render_node(ctx, child, ParentAxis::Vertical) {
                    v = v.child(el);
                }
            }
            v.into_element()
        }
        Element::Hstack {
            children,
            spacing,
            alignment,
            ..
        } => {
            let mut v = view().flex_row();
            if let Some(sp) = spacing {
                v = v.gap(px(*sp as f32));
            }
            match alignment.unwrap_or(VerticalAlignment::Center) {
                VerticalAlignment::Top => v = v.items_start(),
                VerticalAlignment::Center => v = v.items_center(),
                VerticalAlignment::Bottom => v = v.items_end(),
                VerticalAlignment::FirstTextBaseline => v = v.items_baseline(),
                _ => {}
            }
            if expands_h {
                if !has_outer_box && axis == ParentAxis::Horizontal {
                    v = v.flex_1().min_w(px(0.0));
                } else {
                    v = v.w_full();
                }
            }
            for child in children {
                if let Some(el) = render_node(ctx, child, ParentAxis::Horizontal) {
                    v = v.child(el);
                }
            }
            v.into_element()
        }
        Element::Zstack {
            children,
            alignment,
            ..
        } => {
            let z_align = alignment.unwrap_or(Alignment::Center);
            let mut v = apply_2d_alignment(view().relative(), z_align);
            if let Some(frame) = style.and_then(|s| s.frame.as_ref()) {
                if frame.width.is_some() || frame.max_width.is_some() {
                    v = v.w_full();
                }
                if frame.height.is_some() || frame.max_height.is_some() {
                    v = v.h_full();
                }
            }
            let visible_children: Vec<AnyElement> = children
                .iter()
                .filter_map(|c| render_node(ctx, c, ParentAxis::Overlay))
                .collect();
            for (i, el) in visible_children.into_iter().enumerate() {
                if i == 0 {
                    v = v.child(el);
                } else {
                    v = v.child(apply_2d_alignment(view().absolute().inset_0(), z_align).child(el));
                }
            }
            v.into_element()
        }
        Element::Spacer { min_length, .. } => {
            let mut v = view().flex_1();
            if let Some(ml) = min_length {
                match axis {
                    ParentAxis::Horizontal => v = v.min_w(px(*ml as f32)),
                    ParentAxis::Vertical => v = v.min_h(px(*ml as f32)),
                    ParentAxis::Overlay => v = v.min_w(px(*ml as f32)).min_h(px(*ml as f32)),
                }
            }
            v.into_element()
        }
        Element::Divider { .. } => {
            let color = if ctx.dark_surface {
                rgb(0x27272a).to_hsla()
            } else {
                theme().border.light
            };
            if axis == ParentAxis::Horizontal && !has_outer_box {
                view()
                    .w(px(1.0))
                    .h_full()
                    .min_h(px(12.0))
                    .bg(color)
                    .into_element()
            } else {
                view().w_full().h(px(1.0)).bg(color).into_element()
            }
        }
        Element::Text { value, bind, .. } => {
            let content = if let Some(lit) = value {
                lit.clone()
            } else if let Some(key) = bind {
                format_value(ctx.value_of(key))
            } else {
                String::new()
            };
            render_styled_text(ctx, content, style)
        }
        Element::Symbol {
            name,
            variable_bind,
            ..
        } => {
            let var = variable_bind
                .as_deref()
                .and_then(|k| ctx.value_of(k))
                .and_then(Value::as_f64)
                .map(|v| v.clamp(0.0, 1.0) as f32)
                .unwrap_or(1.0);
            let sz = style_font_size(style, &ctx.act.values).unwrap_or(16.0);
            let color = ctx
                .resolve_color_opt(style.and_then(|s| s.color.as_ref()))
                .unwrap_or_else(|| ctx.default_fg());
            render_symbol(name, sz, color, var)
        }
        Element::Image { source, .. } => {
            let label = match source {
                ImageSource::Asset { asset, .. } => format!("img:{asset}"),
                ImageSource::File { file, .. } => format!("file:{file}"),
                _ => "img".to_owned(),
            };
            view()
                .px_2()
                .py_1()
                .rounded_md()
                .bg(rgb(0x27272a))
                .items_center()
                .justify_center()
                .child(text(label).text_xs().text_color(rgb(0xd4d4d8)))
                .into_element()
        }
        Element::Path {
            d, r#box, stroke, ..
        } => {
            let color = ctx
                .resolve_color_opt(style.and_then(|s| s.color.as_ref()))
                .unwrap_or_else(|| ctx.default_fg());
            render_svg_path(d, *r#box, *stroke, color)
        }
        Element::Progress { bind, kind, .. } => {
            let frac = ctx
                .value_of(bind)
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .clamp(0.0, 1.0) as f32;
            let tint = ctx
                .resolve_color_opt(style.and_then(|s| s.tint.as_ref()))
                .unwrap_or_else(|| {
                    if ctx.dark_surface {
                        rgb(0x34c759).to_hsla()
                    } else {
                        theme().primary.light
                    }
                });
            render_indicator(
                frac,
                kind.unwrap_or(IndicatorKind::Linear),
                tint,
                ctx.dark_surface,
                if has_outer_box {
                    ParentAxis::Vertical
                } else {
                    axis
                },
            )
        }
        Element::Gauge {
            bind,
            min,
            max,
            kind,
            ..
        } => {
            let raw = ctx.value_of(bind).and_then(Value::as_f64).unwrap_or(0.0);
            let lo = min.unwrap_or(0.0);
            let hi = max.unwrap_or(1.0);
            let frac = if hi > lo {
                ((raw - lo) / (hi - lo)).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let tint = ctx
                .resolve_color_opt(style.and_then(|s| s.tint.as_ref()))
                .unwrap_or_else(|| rgb(0x38bdf8).to_hsla());
            render_indicator(
                frac,
                kind.unwrap_or(IndicatorKind::Linear),
                tint,
                ctx.dark_surface,
                if has_outer_box {
                    ParentAxis::Vertical
                } else {
                    axis
                },
            )
        }
        Element::TimerText {
            start,
            end,
            counts_down,
            ..
        } => {
            let start_ms = ctx.value_of(start).and_then(Value::as_f64).unwrap_or(0.0) as u64;
            let end_ms = ctx.value_of(end).and_then(Value::as_f64).unwrap_or(0.0) as u64;
            let now_ms = current_epoch_ms(start_ms, ctx.elapsed_secs);
            let cd = counts_down.unwrap_or(true);
            let secs = if cd {
                end_ms.saturating_sub(now_ms) / 1000
            } else {
                now_ms.saturating_sub(start_ms) / 1000
            };
            let formatted = if secs >= 3600 {
                format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
            } else {
                format!("{:02}:{:02}", secs / 60, secs % 60)
            };
            render_styled_text(ctx, formatted, style)
        }
        Element::Button {
            action_id, child, ..
        } => {
            let act_id = ctx.act.id.clone();
            let action = action_id.clone();
            let tint = ctx.resolve_color_opt(style.and_then(|s| s.tint.as_ref()));
            let bs = style.and_then(|s| s.button_style);
            let mut b = button()
                .flex_shrink_0()
                .flex_row()
                .items_center()
                .justify_center()
                .on_press(move || {
                    shared_simulator().trigger_action(&act_id, &action, None);
                })
                .active(|s| s.opacity(0.75));
            if let Some(el) = render_node(ctx, child, ParentAxis::Horizontal) {
                b = b.child(el);
            }
            match bs {
                Some(ButtonStyle::BorderedProminent) => {
                    b = b
                        .px_3()
                        .py_1p5()
                        .rounded_full()
                        .bg(tint.unwrap_or_else(|| rgb(0x0a84ff).to_hsla()));
                }
                Some(ButtonStyle::Bordered) => {
                    b = b.px_3().py_1p5().rounded_full().bg(tint
                        .unwrap_or_else(|| rgb(0xffffff).to_hsla())
                        .opacity(0.18));
                }
                _ => {}
            }
            if let Some(st) = style {
                if let Some(pad) = st.padding {
                    b = apply_padding(b, pad);
                }
                if let Some(bg) = ctx.resolve_color_opt(st.background.as_ref()) {
                    b = b.bg(bg);
                }
                if let Some(cr) = resolve_bindable_f64(st.corner_radius.as_ref(), &ctx.act.values) {
                    b = b.rounded(px(cr as f32));
                }
                if let Some(op) = resolve_bindable_f64(st.opacity.as_ref(), &ctx.act.values) {
                    b = b.opacity(op.clamp(0.0, 1.0) as f32);
                }
            }
            b.into_element()
        }
        Element::Toggle {
            action_id,
            bind,
            child,
            ..
        } => {
            let on = ctx.value_of(bind).and_then(Value::as_bool).unwrap_or(false);
            let act_id = ctx.act.id.clone();
            let action = action_id.clone();
            let tint = ctx
                .resolve_color_opt(style.and_then(|s| s.tint.as_ref()))
                .unwrap_or_else(|| rgb(0x34c759).to_hsla());
            let track_bg = if on { tint } else { rgb(0x3f3f46).to_hsla() };
            let mut b = button()
                .flex_shrink_0()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_2()
                .on_press(move || {
                    shared_simulator().trigger_action(&act_id, &action, Some(!on));
                });
            if let Some(el) = render_node(ctx, child, ParentAxis::Horizontal) {
                b = b.child(el);
            }
            b.child(
                view()
                    .w(px(36.0))
                    .h(px(22.0))
                    .p(px(2.0))
                    .rounded_full()
                    .bg(track_bg)
                    .flex_row()
                    .items_center()
                    .style_with(move |s| {
                        if on {
                            s.justify_end()
                        } else {
                            s.justify_start()
                        }
                    })
                    .child(
                        view()
                            .w(px(18.0))
                            .h(px(18.0))
                            .rounded_full()
                            .bg(rgb(0xffffff)),
                    ),
            )
            .into_element()
        }
        Element::Link { child, .. } => return render_node(ctx, child, axis),
        Element::Custom { name, .. } => view()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(0x27272a))
            .items_center()
            .justify_center()
            .child(
                text(format!("<{name} />"))
                    .text_xs()
                    .text_color(rgb(0xa1a1aa)),
            )
            .into_element(),
        _ => view().into_element(),
    };

    Some(apply_box_style(
        ctx,
        inner,
        style,
        axis,
        expands_h,
        is_container || is_linear_bar,
        is_button,
    ))
}

fn apply_box_style(
    ctx: &RenderCtx<'_>,
    child: AnyElement,
    style: Option<&AkStyle>,
    axis: ParentAxis,
    expands_h: bool,
    stretches_child_width: bool,
    frame_only: bool,
) -> AnyElement {
    let Some(st) = style else {
        return child;
    };
    let has_box = if frame_only {
        st.frame.is_some()
    } else {
        st.padding.is_some()
            || st.frame.is_some()
            || st.background.is_some()
            || st.corner_radius.is_some()
            || st.opacity.is_some()
    };
    if !has_box {
        return child;
    }

    let mut wrapper = view().flex_col();
    if !frame_only && let Some(pad) = st.padding {
        wrapper = apply_padding(wrapper, pad);
    }

    let mut set_width = false;
    let mut set_flex_h = false;
    if let Some(ref frame) = st.frame {
        if let Some(w) = frame.width {
            wrapper = wrapper.w(px(w as f32));
            set_width = true;
        }
        if let Some(h) = frame.height {
            wrapper = wrapper.h(px(h as f32));
        }
        if let Some(mw) = frame.min_width
            && mw > 0.0
        {
            wrapper = wrapper.min_w(px(mw as f32));
        }
        if let Some(mh) = frame.min_height
            && mh > 0.0
        {
            wrapper = wrapper.min_h(px(mh as f32));
        }
        if let Some(mw) = frame.max_width {
            match mw {
                Dimension::Points(p) => wrapper = wrapper.max_w(px(p as f32)),
                Dimension::Infinity => {
                    if axis == ParentAxis::Horizontal {
                        wrapper = wrapper.flex_1().min_w(px(0.0));
                        set_flex_h = true;
                    } else {
                        wrapper = wrapper.w_full();
                        set_width = true;
                    }
                }
                _ => {}
            }
        }
        if let Some(mh) = frame.max_height {
            match mh {
                Dimension::Points(p) => wrapper = wrapper.max_h(px(p as f32)),
                Dimension::Infinity => {
                    if axis == ParentAxis::Vertical {
                        wrapper = wrapper.flex_1().min_h(px(0.0));
                    } else {
                        wrapper = wrapper.h_full();
                    }
                }
                _ => {}
            }
        }
    }

    if expands_h && !set_width && !set_flex_h {
        if axis == ParentAxis::Horizontal {
            wrapper = wrapper.flex_1().min_w(px(0.0));
        } else {
            wrapper = wrapper.w_full();
        }
    }

    // SwiftUI frames default to `Alignment::Center`. Preserve cross-axis stretch
    // for containers/bars that expand horizontally (e.g. an HStack with Spacer
    // or a linear Progress bar), while still honoring vertical centering.
    let align = st
        .frame
        .as_ref()
        .and_then(|f| f.alignment)
        .unwrap_or(Alignment::Center);
    if stretches_child_width && expands_h {
        wrapper = apply_vertical_alignment(wrapper.items_stretch(), align);
    } else {
        wrapper = apply_2d_alignment(wrapper, align);
    }

    if !frame_only {
        if let Some(bg) = ctx.resolve_color_opt(st.background.as_ref()) {
            wrapper = wrapper.bg(bg);
        }
        if let Some(cr) = resolve_bindable_f64(st.corner_radius.as_ref(), &ctx.act.values) {
            wrapper = wrapper.rounded(px(cr as f32));
        }
        if let Some(op) = resolve_bindable_f64(st.opacity.as_ref(), &ctx.act.values) {
            wrapper = wrapper.opacity(op.clamp(0.0, 1.0) as f32);
        }
    }

    wrapper.child(child).into_element()
}

fn render_styled_text(ctx: &RenderCtx<'_>, content: String, style: Option<&AkStyle>) -> AnyElement {
    let mut t = text(content);
    let fg = ctx
        .resolve_color_opt(style.and_then(|s| s.color.as_ref()))
        .unwrap_or_else(|| ctx.default_fg());
    t = t.text_color(fg);

    let sz = style_font_size(style, &ctx.act.values).unwrap_or(14.0);
    t = t.text_size(px(sz));

    if let Some(w) = style
        .and_then(|s| s.weight.as_ref())
        .and_then(|bw| match bw {
            Bindable::Literal(w) => Some(*w),
            _ => None,
        })
    {
        t = t.font_weight(match w {
            AkWeight::UltraLight => FontWeight::EXTRA_LIGHT,
            AkWeight::Thin => FontWeight::THIN,
            AkWeight::Light => FontWeight::LIGHT,
            AkWeight::Regular => FontWeight::NORMAL,
            AkWeight::Medium => FontWeight::MEDIUM,
            AkWeight::Semibold => FontWeight::SEMIBOLD,
            AkWeight::Bold => FontWeight::BOLD,
            AkWeight::Heavy => FontWeight::EXTRA_BOLD,
            AkWeight::Black => FontWeight::BLACK,
            _ => FontWeight::NORMAL,
        });
    } else if matches!(
        style.and_then(|s| s.font),
        Some(Font::Headline | Font::Title | Font::Title2 | Font::Title3 | Font::LargeTitle)
    ) {
        t = t.font_weight(FontWeight::SEMIBOLD);
    }

    if style.and_then(|s| s.monospaced_digit) == Some(true) {
        t = t.tabular_nums();
    }
    if matches!(style.and_then(|s| s.design), Some(FontDesign::Monospaced)) {
        t = t.font_family("monospace");
    }
    if let Some(limit) = style.and_then(|s| s.line_limit) {
        t = t.number_of_lines(u32::from(limit));
    }
    if let Some(al) = style.and_then(|s| s.alignment) {
        t = match al {
            HorizontalAlignment::Leading => t.text_left(),
            HorizontalAlignment::Center => t.text_center(),
            HorizontalAlignment::Trailing => t.text_right(),
            _ => t,
        };
    }
    t.into_element()
}

fn style_font_size(style: Option<&AkStyle>, values: &BTreeMap<String, Value>) -> Option<f32> {
    let st = style?;
    if let Some(sz) = resolve_bindable_f64(st.size.as_ref(), values) {
        return Some(sz as f32);
    }
    st.font.map(|f| match f {
        Font::LargeTitle => 28.0,
        Font::Title => 22.0,
        Font::Title2 => 20.0,
        Font::Title3 => 18.0,
        Font::Headline => 16.0,
        Font::Subheadline => 14.0,
        Font::Body => 15.0,
        Font::Callout => 14.0,
        Font::Footnote => 12.0,
        Font::Caption => 11.5,
        Font::Caption2 => 10.5,
        _ => 14.0,
    })
}

fn render_indicator(
    frac: f32,
    kind: IndicatorKind,
    tint: Hsla,
    dark: bool,
    axis: ParentAxis,
) -> AnyElement {
    let track = if dark {
        rgb(0x27272a).to_hsla()
    } else {
        theme().muted.light
    };
    match kind {
        IndicatorKind::Circular => {
            let draw = move || {
                let mut p = Painter::new()
                    .line_width(2.6)
                    .line_cap(LineCap::Round)
                    .stroke_style(track)
                    .begin_path()
                    .arc(11.0, 11.0, 8.5, 0.0, TAU)
                    .stroke();
                if frac > 0.001 {
                    p = p
                        .stroke_style(tint)
                        .begin_path()
                        .arc(11.0, 11.0, 8.5, -FRAC_PI_2, -FRAC_PI_2 + TAU * frac)
                        .stroke();
                }
                p.finish()
            };
            canvas(draw).size(px(22.0)).into_element()
        }
        _ => {
            let bar = view()
                .h(px(6.0))
                .rounded_full()
                .bg(track)
                .overflow_hidden()
                .child(
                    view()
                        .h_full()
                        .rounded_full()
                        .bg(tint)
                        .w(relative(frac.clamp(0.0, 1.0))),
                );
            if axis == ParentAxis::Horizontal {
                bar.flex_1().min_w(px(24.0)).into_element()
            } else {
                bar.w_full().into_element()
            }
        }
    }
}

fn render_svg_path(d: &str, view_box: [f64; 2], stroke: Option<f64>, color: Hsla) -> AnyElement {
    let d_owned = d.to_owned();
    let w = (view_box[0] as f32).clamp(8.0, 128.0);
    let h = (view_box[1] as f32).clamp(8.0, 128.0);
    let draw = move || -> Drawing {
        let mut p = Painter::new()
            .fill_style(color)
            .stroke_style(color)
            .line_cap(LineCap::Round)
            .line_join(LineJoin::Round)
            .begin_path();
        for seg in SimplifyingPathParser::from(d_owned.as_str()).flatten() {
            match seg {
                SimplePathSegment::MoveTo { x, y } => p = p.move_to(x as f32, y as f32),
                SimplePathSegment::LineTo { x, y } => p = p.line_to(x as f32, y as f32),
                SimplePathSegment::CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    p = p.bezier_curve_to(
                        point(px(x1 as f32), px(y1 as f32)),
                        point(px(x2 as f32), px(y2 as f32)),
                        point(px(x as f32), px(y as f32)),
                    )
                }
                SimplePathSegment::Quadratic { x1, y1, x, y } => {
                    p = p.quadratic_curve_to(
                        point(px(x1 as f32), px(y1 as f32)),
                        point(px(x as f32), px(y as f32)),
                    )
                }
                SimplePathSegment::ClosePath => p = p.close_path(),
            }
        }
        if let Some(sw) = stroke {
            p = p.line_width(sw as f32).stroke();
        } else {
            p = p.fill();
        }
        p.finish()
    };
    canvas(draw).w(px(w)).h(px(h)).into_element()
}

/// Renders crisp Canvas vector glyphs for common SF Symbols (with clean pill fallback).
fn render_symbol(name: &str, glyph_size: f32, color: Hsla, variable: f32) -> AnyElement {
    let sz = glyph_size.clamp(12.0, 36.0);
    let known = matches!(
        name,
        "waveform"
            | "mic"
            | "mic.fill"
            | "shippingbox"
            | "shippingbox.fill"
            | "timer"
            | "clock"
            | "play.fill"
            | "pause.fill"
            | "stop.fill"
            | "bolt.fill"
            | "bell.fill"
            | "checkmark.circle.fill"
            | "circle.fill"
            | "flame.fill"
            | "music.note"
            | "location.fill"
    );
    if !known {
        return view()
            .px_1p5()
            .py_0p5()
            .rounded_md()
            .bg(color.opacity(0.18))
            .child(
                text(name.to_owned())
                    .text_size(px((sz * 0.65).max(9.0)))
                    .text_color(color),
            )
            .into_element();
    }

    let sym = name.to_owned();
    let draw = move || -> Drawing {
        let s = sz / 24.0;
        let mut p = Painter::new()
            .stroke_style_from_view(SvgPaint::CurrentColor)
            .fill_style_from_view(SvgPaint::CurrentColor)
            .line_width(2.0 * s)
            .line_cap(LineCap::Round)
            .line_join(LineJoin::Round);

        match sym.as_str() {
            "waveform" => {
                let bars = [
                    (4.0, 9.0, 15.0),
                    (8.0, 5.0, 19.0),
                    (12.0, 3.0, 21.0),
                    (16.0, 6.0, 18.0),
                    (20.0, 9.0, 15.0),
                ];
                let scale = 0.45 + 0.55 * variable;
                for (x, top, bot) in bars {
                    let mid = 12.0;
                    let half = ((bot - top) * 0.5) * scale;
                    p = p
                        .begin_path()
                        .move_to(x * s, (mid - half) * s)
                        .line_to(x * s, (mid + half) * s)
                        .stroke();
                }
            }
            "mic" | "mic.fill" => {
                p = p
                    .begin_path()
                    .round_rect(
                        Bounds::new(
                            point(px(9.0 * s), px(3.0 * s)),
                            size(px(6.0 * s), px(11.0 * s)),
                        ),
                        px(3.0 * s),
                    )
                    .fill()
                    .begin_path()
                    .arc(12.0 * s, 11.5 * s, 6.5 * s, 0.0, std::f32::consts::PI)
                    .stroke()
                    .begin_path()
                    .move_to(12.0 * s, 18.0 * s)
                    .line_to(12.0 * s, 21.5 * s)
                    .move_to(9.0 * s, 21.5 * s)
                    .line_to(15.0 * s, 21.5 * s)
                    .stroke();
            }
            "shippingbox" | "shippingbox.fill" => {
                p = p
                    .begin_path()
                    .move_to(12.0 * s, 3.0 * s)
                    .line_to(20.0 * s, 7.5 * s)
                    .line_to(20.0 * s, 16.5 * s)
                    .line_to(12.0 * s, 21.0 * s)
                    .line_to(4.0 * s, 16.5 * s)
                    .line_to(4.0 * s, 7.5 * s)
                    .close_path()
                    .stroke()
                    .begin_path()
                    .move_to(4.0 * s, 7.5 * s)
                    .line_to(12.0 * s, 12.0 * s)
                    .line_to(20.0 * s, 7.5 * s)
                    .move_to(12.0 * s, 12.0 * s)
                    .line_to(12.0 * s, 21.0 * s)
                    .stroke();
            }
            "timer" | "clock" => {
                p = p
                    .begin_path()
                    .arc(12.0 * s, 13.0 * s, 7.5 * s, 0.0, TAU)
                    .stroke()
                    .begin_path()
                    .move_to(12.0 * s, 13.0 * s)
                    .line_to(12.0 * s, 8.5 * s)
                    .move_to(12.0 * s, 13.0 * s)
                    .line_to(15.5 * s, 13.0 * s)
                    .move_to(9.5 * s, 3.0 * s)
                    .line_to(14.5 * s, 3.0 * s)
                    .stroke();
            }
            "play.fill" => {
                p = p
                    .begin_path()
                    .move_to(7.0 * s, 5.0 * s)
                    .line_to(19.0 * s, 12.0 * s)
                    .line_to(7.0 * s, 19.0 * s)
                    .close_path()
                    .fill();
            }
            "pause.fill" => {
                p = p
                    .begin_path()
                    .round_rect(
                        Bounds::new(
                            point(px(6.5 * s), px(5.0 * s)),
                            size(px(3.8 * s), px(14.0 * s)),
                        ),
                        px(1.2 * s),
                    )
                    .round_rect(
                        Bounds::new(
                            point(px(13.7 * s), px(5.0 * s)),
                            size(px(3.8 * s), px(14.0 * s)),
                        ),
                        px(1.2 * s),
                    )
                    .fill();
            }
            "stop.fill" => {
                p = p
                    .begin_path()
                    .round_rect(
                        Bounds::new(
                            point(px(6.0 * s), px(6.0 * s)),
                            size(px(12.0 * s), px(12.0 * s)),
                        ),
                        px(2.5 * s),
                    )
                    .fill();
            }
            "bolt.fill" => {
                p = p
                    .begin_path()
                    .move_to(13.5 * s, 2.5 * s)
                    .line_to(6.0 * s, 13.0 * s)
                    .line_to(11.5 * s, 13.0 * s)
                    .line_to(10.5 * s, 21.5 * s)
                    .line_to(18.0 * s, 11.0 * s)
                    .line_to(12.5 * s, 11.0 * s)
                    .close_path()
                    .fill();
            }
            "bell.fill" => {
                p = p
                    .begin_path()
                    .arc(12.0 * s, 10.5 * s, 5.5 * s, std::f32::consts::PI, 0.0)
                    .line_to(18.5 * s, 17.0 * s)
                    .line_to(5.5 * s, 17.0 * s)
                    .close_path()
                    .fill()
                    .begin_path()
                    .arc(12.0 * s, 19.5 * s, 2.0 * s, 0.0, TAU)
                    .fill();
            }
            "checkmark.circle.fill" => {
                p = p
                    .begin_path()
                    .arc(12.0 * s, 12.0 * s, 9.0 * s, 0.0, TAU)
                    .stroke()
                    .begin_path()
                    .move_to(8.0 * s, 12.5 * s)
                    .line_to(11.0 * s, 15.5 * s)
                    .line_to(16.5 * s, 9.0 * s)
                    .stroke();
            }
            "flame.fill" => {
                p = p
                    .begin_path()
                    .move_to(12.0 * s, 3.0 * s)
                    .quadratic_curve_to(
                        point(px(19.0 * s), px(9.5 * s)),
                        point(px(17.5 * s), px(15.5 * s)),
                    )
                    .quadratic_curve_to(
                        point(px(16.0 * s), px(20.5 * s)),
                        point(px(12.0 * s), px(21.0 * s)),
                    )
                    .quadratic_curve_to(
                        point(px(8.0 * s), px(20.5 * s)),
                        point(px(6.5 * s), px(15.5 * s)),
                    )
                    .quadratic_curve_to(
                        point(px(5.0 * s), px(10.5 * s)),
                        point(px(12.0 * s), px(3.0 * s)),
                    )
                    .fill();
            }
            "music.note" => {
                p = p
                    .begin_path()
                    .move_to(10.0 * s, 17.0 * s)
                    .line_to(10.0 * s, 6.0 * s)
                    .line_to(18.0 * s, 4.0 * s)
                    .line_to(18.0 * s, 15.0 * s)
                    .stroke()
                    .begin_path()
                    .arc(7.8 * s, 17.5 * s, 2.6 * s, 0.0, TAU)
                    .arc(15.8 * s, 15.5 * s, 2.6 * s, 0.0, TAU)
                    .fill();
            }
            "location.fill" => {
                p = p
                    .begin_path()
                    .move_to(20.0 * s, 4.0 * s)
                    .line_to(11.5 * s, 20.0 * s)
                    .line_to(10.0 * s, 13.5 * s)
                    .line_to(3.5 * s, 12.0 * s)
                    .close_path()
                    .fill();
            }
            _ => {
                p = p
                    .begin_path()
                    .arc(12.0 * s, 12.0 * s, 7.0 * s, 0.0, TAU)
                    .fill();
            }
        }
        p.finish()
    };

    view()
        .text_color(color)
        .items_center()
        .justify_center()
        .child(canvas(draw).size(px(sz)))
        .into_element()
}

fn resolve_bindable_f64(
    val: Option<&Bindable<f64>>,
    values: &BTreeMap<String, Value>,
) -> Option<f64> {
    match val? {
        Bindable::Literal(n) => Some(*n),
        Bindable::Bound(b) => values.get(&b.bind).and_then(Value::as_f64),
        _ => None,
    }
}

fn resolve_bindable_color(
    c: &Bindable<AkColor>,
    values: &BTreeMap<String, Value>,
    dark: bool,
) -> Option<Hsla> {
    match c {
        Bindable::Literal(col) => ak_color_to_hsla(col, dark),
        Bindable::Bound(b) => values
            .get(&b.bind)
            .and_then(Value::as_str)
            .and_then(|s| ak_color_to_hsla(&AkColor::from(s), dark)),
        _ => None,
    }
}

fn ak_color_to_hsla(c: &AkColor, dark: bool) -> Option<Hsla> {
    match c {
        AkColor::Named(name) => Some(named_color_hsla(*name, dark)),
        AkColor::Hex(hex) => NshColor::parse(hex).map(Hsla::from),
        AkColor::Adaptive {
            light, dark: dk, ..
        } => NshColor::parse(if dark { dk } else { light }).map(Hsla::from),
        _ => None,
    }
}

fn named_color_hsla(name: ColorName, dark: bool) -> Hsla {
    let hex = match name {
        ColorName::Primary => {
            if dark {
                0xffffff
            } else {
                0x111827
            }
        }
        ColorName::Secondary => {
            if dark {
                0xa1a1aa
            } else {
                0x6b7280
            }
        }
        ColorName::Accent | ColorName::Blue => 0x0a84ff,
        ColorName::Red => 0xff453a,
        ColorName::Orange => 0xff9f0a,
        ColorName::Yellow => 0xffd60a,
        ColorName::Green => 0x30d158,
        ColorName::Mint => 0x66d4cf,
        ColorName::Teal => 0x40c8e0,
        ColorName::Cyan => 0x64d2ff,
        ColorName::Indigo => 0x5e5ce6,
        ColorName::Purple => 0xbf5af2,
        ColorName::Pink => 0xff375f,
        ColorName::Brown => 0xac8e68,
        ColorName::White => 0xffffff,
        ColorName::Black => 0x000000,
        ColorName::Gray => 0x8e8e93,
        ColorName::Clear => return Hsla::from(NshColor::TRANSPARENT),
        _ => 0xffffff,
    };
    rgb(hex).to_hsla()
}

fn format_value(v: Option<&Value>) -> String {
    match v {
        Some(Value::Text(s)) => s.clone(),
        Some(Value::Number(n)) => {
            if n.fract().abs() < 1e-6 {
                format!("{:.0}", n)
            } else {
                format!("{n}")
            }
        }
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn current_epoch_ms(start_ms: u64, elapsed_secs: u64) -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (start_ms, elapsed_secs);
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (SystemTime::UNIX_EPOCH, UNIX_EPOCH);
        start_ms.saturating_add(elapsed_secs.saturating_mul(1000))
    }
}

#[allow(dead_code)]
fn _keep_phase_import(_: LiveActivityPhase) {}
