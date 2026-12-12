//! [`UndoToast`], [`UndoToaster`], and the per-surface undo toast runtime.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::time::Duration;

use nsh_base::{
    Anchor, SwipeDirection, ToastMotion, ToastStackState, ToastTransitionStatus, button, theme,
    toast, toast_stack,
};
use nsh_core::canvas::{Drawing, LineCap};
use nsh_core::element::Style;
use nsh_core::platform::Idiom;
use nsh_core::prelude::*;
use nsh_core::time::now;
use nsh_core::{SvgPaint, TransformKind};

use super::state::{
    PendingCallback, PushOutcome, ToastSnapshot, UndoProgressVariant, UndoToastOptions,
    UndoToastStore,
};

/// Lifecycle tick interval while toasts are mounted (20 Hz).
const TICK_INTERVAL: Duration = Duration::from_millis(50);
/// Enter/exit motion duration in milliseconds.
const MOTION_DURATION_MS: f32 = 200.0;
/// Default card width on desktop surfaces.
const DEFAULT_DESKTOP_WIDTH: f32 = 360.0;
/// Default max width on mobile/touch surfaces.
const DEFAULT_MOBILE_MAX_WIDTH: f32 = 480.0;
/// Diameter of the Telegram-style circular countdown ring in points.
/// Paired with `12pt` padding and `24pt` capsule radius, the ring center
/// `(12 + 12, 12 + 12) = (24, 24)` is strictly concentric with the outer arc.
const RING_SIZE: f32 = 24.0;
/// Stroke width of the circular countdown ring in points.
const RING_STROKE: f32 = 1.8;
/// Outer corner radius for the Telegram-style capsule (`12pt` ring radius +
/// `12pt` padding = `24pt` concentric stadium pill).
const CAPSULE_RADIUS: f32 = 24.0;

// ---- Standalone UndoToast component ---------------------------------------

/// The props of [`UndoToast`].
#[derive(Debug, Clone, Copy, PartialEq, Props)]
pub struct UndoToastProps {
    /// Primary message describing the reversible action.
    pub title: Prop<SharedString>,
    /// Optional secondary detail under the title.
    pub description: Prop<Option<SharedString>>,
    /// Label of the Undo action (default `"Undo"`).
    #[prop(default = SharedString::from("Undo"))]
    pub undo_label: Prop<SharedString>,
    /// Accessible label of the optional close button (default `"Dismiss"`).
    #[prop(default = SharedString::from("Dismiss"))]
    pub dismiss_label: Prop<SharedString>,
    /// Whether to show an explicit close button alongside Undo (default
    /// `false`, matching Telegram's minimal layout).
    #[prop(default = false)]
    pub close_button: Prop<bool>,
    /// Lifecycle phase from a `ToastManager` (default `"present"` so a
    /// standalone `<UndoToast>` is immediately visible).
    #[prop(default = ToastTransitionStatus::Present)]
    pub transition_status: Prop<ToastTransitionStatus>,
    /// Remaining countdown fraction from `0.0` to `1.0`. When `Some`, shows the
    /// countdown indicator (`progressVariant`); when `None`, omits it.
    pub progress: Prop<Option<f32>>,
    /// Remaining whole seconds displayed inside the circular countdown ring
    /// (for example `5`, `4`, `3`, `2`, `1`). Populated automatically by
    /// `UndoToaster`.
    pub remaining_seconds: Prop<Option<u32>>,
    /// Countdown indicator presentation: `"ring"` (default, Telegram-style
    /// circular countdown on the left) or `"bar"` (slim bottom strip).
    #[prop(default)]
    pub progress_variant: Prop<UndoProgressVariant>,
    /// Direction a swipe dismisses the toast. Defaults to `"right"` on desktop
    /// and `"down"` on touch devices (disabled in terminals).
    pub swipe_direction: Prop<Option<SwipeDirection>>,
    /// Disables the Undo action (for example while the toast is exiting).
    #[prop(default)]
    pub disabled: Prop<bool>,
    /// Tailwind classes merged onto the Undo action button. Defaults to a
    /// borderless accent-colored text action; override to add a pill/filled
    /// button look if desired.
    pub action_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the Undo action button.
    #[prop(default)]
    pub action_style: Prop<Style>,
    /// Tailwind classes merged onto the optional close button.
    pub close_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the optional close button.
    #[prop(default)]
    pub close_style: Prop<Style>,
    /// Tailwind classes merged onto the countdown bar's track (when
    /// `progressVariant="bar"`).
    pub progress_track_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the countdown bar's track.
    #[prop(default)]
    pub progress_track_style: Prop<Style>,
    /// Tailwind classes merged onto the countdown ring container (`text-*`
    /// tints the ring and digits) or bottom bar fill indicator.
    pub progress_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the countdown ring container or bottom bar fill.
    #[prop(default)]
    pub progress_style: Prop<Style>,
}

/// The events of [`UndoToast`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum UndoToastEvent {
    /// The user pressed the Undo action.
    Undo,
    /// The user dismissed the toast via swipe or the close button.
    Dismiss,
}

/// Shared part-override styles forwarded from either [`UndoToast`] or
/// [`UndoToaster`].
#[derive(Clone, Copy)]
struct CardParts {
    toast_class: Option<Prop<Option<SharedString>>>,
    toast_style: Option<Prop<Style>>,
    action_class: Prop<Option<SharedString>>,
    action_style: Prop<Style>,
    close_class: Prop<Option<SharedString>>,
    close_style: Prop<Style>,
    progress_track_class: Prop<Option<SharedString>>,
    progress_track_style: Prop<Style>,
    progress_class: Prop<Option<SharedString>>,
    progress_style: Prop<Style>,
}

/// Draws a crisp 14x14 vector close icon (`×`) in the inherited text color
/// without depending on SVG rasterization.
fn draw_close_icon() -> Drawing {
    Painter::new()
        .stroke_style_from_view(SvgPaint::CurrentColor)
        .line_width(1.6)
        .line_cap(LineCap::Round)
        .begin_path()
        .move_to(3.5, 3.5)
        .line_to(10.5, 10.5)
        .move_to(10.5, 3.5)
        .line_to(3.5, 10.5)
        .stroke()
        .finish()
}

/// Computes the clockwise start angle (radians) of a Telegram-style unwinding
/// countdown arc whose end stays anchored at 12 o'clock (`-PI/2 + TAU`).
///
/// At `progress = 1.0`, the ring is a complete circle (`-PI/2` to `-PI/2 + TAU`).
/// As `progress` decreases toward `0.0`, the start advances clockwise from 12
/// o'clock so the elapsed gap opens on the upper-right, matching Telegram.
fn ring_start_angle(progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    -FRAC_PI_2 + (1.0 - p) * TAU
}

/// Draws the circular countdown ring bound to an animated `start` angle (zero
/// canvas op rebuilds per tick).
fn draw_countdown_ring(start: &AnimatedValue) -> Drawing {
    let center = RING_SIZE * 0.5;
    let radius = (RING_SIZE - RING_STROKE) * 0.5;
    Painter::new()
        .stroke_style_from_view(SvgPaint::CurrentColor)
        .line_width(RING_STROKE)
        .line_cap(LineCap::Round)
        .begin_path()
        .arc(center, center, radius, start, Radians(-FRAC_PI_2 + TAU))
        .stroke()
        .finish()
}

/// Renders one undo toast card (shared by standalone [`UndoToast`] and
/// [`UndoToaster`] without an extra wrapper node).
#[allow(clippy::too_many_arguments)]
fn build_undo_toast_card(
    title: impl Fn() -> SharedString + Copy + 'static,
    description: impl Fn() -> Option<SharedString> + Copy + 'static,
    undo_label: impl Fn() -> SharedString + Copy + 'static,
    dismiss_label: impl Fn() -> SharedString + Copy + 'static,
    close_button: impl Fn() -> bool + Copy + 'static,
    transition_status: impl Fn() -> ToastTransitionStatus + Copy + 'static,
    progress: impl Fn() -> Option<f32> + Copy + 'static,
    remaining_seconds: impl Fn() -> Option<u32> + Copy + 'static,
    progress_variant: impl Fn() -> UndoProgressVariant + Copy + 'static,
    swipe_override: impl Fn() -> Option<SwipeDirection> + Copy + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    parts: CardParts,
    on_undo: impl Fn() + Copy + 'static,
    on_dismiss: impl Fn() + Copy + 'static,
) -> AnyElement {
    let terminal = move || idiom() == Idiom::Terminal;
    let desktop = move || is_desktop() && !terminal();

    let spoken = move || {
        let t = title();
        match description() {
            Some(d) if !d.is_empty() => Some(SharedString::from(format!("{t}. {d}"))),
            _ => Some(t),
        }
    };

    if terminal() {
        return toast()
            .transition_status(transition_status)
            .accessibility_label(spoken)
            .swipe_direction(None)
            .on_dismiss_request(on_dismiss)
            .flex_1()
            .min_w(px(0.0))
            .flex_row()
            .items_center()
            .gap(px(1.0))
            .px(px(1.0))
            .child(when(
                move || remaining_seconds().is_some(),
                move || {
                    text(move || format!("[{}s]", remaining_seconds().unwrap_or(0)))
                        .tabular_nums()
                        .text_color(move || theme().muted_foreground)
                },
            ))
            .child(
                text(title)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground),
            )
            .child(when(
                move || description().is_some_and(|s| !s.is_empty()),
                move || {
                    text(move || description().unwrap_or_default())
                        .flex_1()
                        .min_w(px(0.0))
                        .text_color(move || theme().muted_foreground)
                },
            ))
            .child(
                button()
                    .disabled(disabled)
                    .on_press(on_undo)
                    .text_color(move || theme().primary)
                    .child(text(undo_label).font_weight(FontWeight::SEMIBOLD)),
            )
            .child(when(close_button, move || {
                button()
                    .accessibility_label(move || Some(dismiss_label()))
                    .on_press(on_dismiss)
                    .child(text("x").text_color(move || theme().muted_foreground))
            }))
            .into_element();
    }

    let swipe = move || {
        swipe_override().or_else(|| {
            Some(if desktop() {
                SwipeDirection::Right
            } else {
                SwipeDirection::Down
            })
        })
    };

    // Animated values updated in place on each 50ms tick (zero layout passes,
    // zero canvas op rebuilds, and no finite timing stalling test settle).
    let initial_progress = untracked(progress).map_or(0.0, |p| p.clamp(0.0, 1.0));
    let bar_scale = animated_value(initial_progress);
    let ring_start = animated_value(ring_start_angle(initial_progress));
    let ring_opacity = animated_value(if initial_progress <= 0.001 { 0.0 } else { 1.0 });

    effect(move || {
        if let Some(raw) = progress() {
            let p = raw.clamp(0.0, 1.0);
            bar_scale.set(p);
            ring_start.set(ring_start_angle(p));
            ring_opacity.set(if p <= 0.001 { 0.0 } else { 1.0 });
        }
    });

    let press_scale = move |s: nsh_core::element::StyleRefinement| {
        if reduce_motion() {
            s.opacity(0.6)
        } else {
            s.opacity(0.6).scale(0.97)
        }
    };

    // Leading Telegram-style circular countdown ring wrapping remaining seconds.
    let show_ring = move || progress().is_some() && progress_variant() == UndoProgressVariant::Ring;
    let countdown_ring = when(show_ring, move || {
        view()
            .relative()
            .flex_shrink_0()
            .size(px(RING_SIZE))
            .items_center()
            .justify_center()
            .text_color(move || theme().popover_foreground)
            .accessibility_elements_hidden(true)
            .app_class(parts.progress_class)
            .inline_style(parts.progress_style)
            .child(
                canvas(move || draw_countdown_ring(&ring_start))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(px(RING_SIZE))
                    .bind_opacity(&ring_opacity),
            )
            .child(when(
                move || remaining_seconds().is_some(),
                move || {
                    view()
                        .absolute()
                        .top_0()
                        .right_0()
                        .bottom_0()
                        .left_0()
                        .items_center()
                        .justify_center()
                        .child(
                            text(move || remaining_seconds().unwrap_or(0).to_string())
                                .text_size(px(11.5))
                                .line_height(px(12.0))
                                .text_center()
                                .font_weight(FontWeight::SEMIBOLD)
                                .tabular_nums(),
                        )
                },
            ))
    });

    // Optional slim bottom countdown bar (`progressVariant="bar"`).
    let show_bar = move || progress().is_some() && progress_variant() == UndoProgressVariant::Bar;
    let progress_bar = when(show_bar, move || {
        view()
            .w_full()
            .h(px(3.0))
            .bg(move || theme().muted)
            .accessibility_elements_hidden(true)
            .app_class(parts.progress_track_class)
            .inline_style(parts.progress_track_style)
            .child(
                view()
                    .w_full()
                    .h_full()
                    .bg(move || theme().primary)
                    .origin_left()
                    .bind_transform(TransformKind::ScaleX, &bar_scale)
                    .app_class(parts.progress_class)
                    .inline_style(parts.progress_style),
            )
    });

    // Borderless text-only accent Undo action (Telegram-style default).
    // `text_color` is placed on the button so `actionClass` / `actionStyle`
    // can override both background and text color cleanly.
    let undo_button = button()
        .disabled(disabled)
        .on_press(on_undo)
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded_md()
        .px_2()
        .py_1()
        .text_color(move || theme().primary)
        .hit_slop(move || {
            if desktop() {
                EdgeInsets::all(px(4.0))
            } else {
                EdgeInsets::all(px(10.0))
            }
        })
        .transition_all()
        .duration(150.0)
        .hover(|s| s.opacity(0.8))
        .active(press_scale)
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.45))
        .app_class(parts.action_class)
        .inline_style(parts.action_style)
        .child(text(undo_label).text_sm().font_weight(FontWeight::SEMIBOLD));

    let close_btn = when(close_button, move || {
        button()
            .accessibility_label(move || Some(dismiss_label()))
            .on_press(on_dismiss)
            .flex_shrink_0()
            .size(px(28.0))
            .items_center()
            .justify_center()
            .rounded_full()
            .text_color(move || theme().muted_foreground)
            .hit_slop(move || {
                if desktop() {
                    EdgeInsets::default()
                } else {
                    EdgeInsets::all(px(8.0))
                }
            })
            .transition_all()
            .duration(150.0)
            .hover(|s| {
                s.bg(move || theme().muted)
                    .text_color(move || theme().popover_foreground)
            })
            .active(|s| s.bg(move || theme().muted).opacity(0.8))
            .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
            .app_class(parts.close_class)
            .inline_style(parts.close_style)
            .child(
                canvas(draw_close_icon)
                    .size(px(14.0))
                    .accessibility_elements_hidden(true),
            )
    });

    let mut card = toast()
        .transition_status(transition_status)
        .accessibility_label(spoken)
        .swipe_direction(swipe)
        .on_dismiss_request(on_dismiss)
        .pointer_events(move || {
            if transition_status() == ToastTransitionStatus::Ending {
                PointerEvents::None
            } else {
                PointerEvents::Auto
            }
        })
        .w_full()
        .overflow_hidden()
        .style_with(move |s| {
            if progress_variant() == UndoProgressVariant::Ring {
                s.rounded(px(CAPSULE_RADIUS))
            } else {
                s.rounded_xl()
            }
        })
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().popover)
        .shadow_lg()
        .transition_all()
        .duration(MOTION_DURATION_MS)
        .starting_class("opacity-0 translate-y-2")
        .ending_class("opacity-0 scale-95")
        .swiping_class("transition-none")
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .style_with(move |s| {
                    if progress_variant() == UndoProgressVariant::Ring {
                        let pl = if progress().is_some() { 12.0 } else { 18.0 };
                        s.pl(px(pl)).pr(px(16.0)).py(px(12.0)).min_h(px(48.0))
                    } else {
                        s.px_4().py_3().min_h(px(48.0))
                    }
                })
                .child(countdown_ring)
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_0p5()
                        .child(
                            text(title)
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().popover_foreground),
                        )
                        .child(when(
                            move || description().is_some_and(|s| !s.is_empty()),
                            move || {
                                text(move || description().unwrap_or_default())
                                    .text_xs()
                                    .text_color(move || theme().muted_foreground)
                            },
                        )),
                )
                .child(undo_button)
                .child(close_btn),
        )
        .child(progress_bar);

    if let Some(class) = parts.toast_class {
        card = card.app_class(class);
    }
    if let Some(style) = parts.toast_style {
        card = card.inline_style(style);
    }

    card.into_element()
}

/// A themed, overridable Undo Toast card built on `nsh-base`'s `Toast` and
/// `Button`.
///
/// Defaults to a Telegram-style capsule: a circular countdown ring wrapping
/// remaining seconds on the left, message in the middle, and a borderless
/// accent-colored Undo text action on the right. Every visual part can be
/// overridden via `class`, `style`, and part props (`actionClass`,
/// `progressClass`, `progressVariant`, `closeButton`).
#[component]
pub fn UndoToast(props: UndoToastProps, cx: Scope<UndoToastEvent>) -> impl IntoElement {
    let parts = CardParts {
        toast_class: None,
        toast_style: None,
        action_class: props.action_class,
        action_style: props.action_style,
        close_class: props.close_class,
        close_style: props.close_style,
        progress_track_class: props.progress_track_class,
        progress_track_style: props.progress_track_style,
        progress_class: props.progress_class,
        progress_style: props.progress_style,
    };

    build_undo_toast_card(
        move || props.title.get(),
        move || props.description.get(),
        move || props.undo_label.get(),
        move || props.dismiss_label.get(),
        move || props.close_button.get(),
        move || props.transition_status.get(),
        move || props.progress.get(),
        move || props.remaining_seconds.get(),
        move || props.progress_variant.get(),
        move || props.swipe_direction.get(),
        move || props.disabled.get(),
        parts,
        move || cx.emit(UndoToastEvent::Undo),
        move || cx.emit(UndoToastEvent::Dismiss),
    )
}

// ---- Per-surface UndoToaster runtime --------------------------------------

struct Runtime {
    store: RefCell<UndoToastStore>,
    shown: Signal<Vec<ToastSnapshot>>,
    progress: RefCell<HashMap<u64, Signal<Option<f32>>>>,
    seconds: RefCell<HashMap<u64, Signal<Option<u32>>>>,
    state: ToastStackState,
    ticking: Cell<bool>,
    max_visible: Cell<usize>,
    owner: Owner,
}

/// The running [`UndoToaster`] of a surface.
#[derive(Clone)]
struct UndoRuntime(Rc<Runtime>);

impl UndoRuntime {
    fn new(motion: ToastMotion, max_visible: usize) -> Self {
        Self(Rc::new(Runtime {
            store: RefCell::new(UndoToastStore::new(motion)),
            shown: signal(Vec::new()),
            progress: RefCell::new(HashMap::new()),
            seconds: RefCell::new(HashMap::new()),
            state: ToastStackState::new(),
            ticking: Cell::new(false),
            max_visible: Cell::new(max_visible.max(1)),
            owner: Owner::current(),
        }))
    }

    fn set_max_visible(&self, max_visible: usize) {
        self.0.max_visible.set(max_visible.max(1));
        self.sync();
    }

    fn push(&self, id: SharedString, options: UndoToastOptions) {
        let PushOutcome {
            seq,
            initial_progress,
            initial_seconds,
            replaced_commit,
        } = self.0.store.borrow_mut().push(id, options, now());
        self.0.owner.run(|| {
            self.0
                .progress
                .borrow_mut()
                .insert(seq, signal(initial_progress));
            self.0
                .seconds
                .borrow_mut()
                .insert(seq, signal(initial_seconds));
        });
        self.sync();
        self.start_ticking();
        if let Some(cb) = replaced_commit {
            cb();
        }
    }

    fn trigger_undo(&self, id: &str) {
        let (changed, cb) = self.0.store.borrow_mut().trigger_undo(id, now());
        if changed {
            self.sync();
            self.start_ticking();
        }
        if let Some(cb) = cb {
            cb();
        }
    }

    fn commit(&self, id: &str) {
        let (changed, cb) = self.0.store.borrow_mut().commit(id, now());
        if changed {
            self.sync();
            self.start_ticking();
        }
        if let Some(cb) = cb {
            cb();
        }
    }

    fn cancel(&self, id: &str) {
        if self.0.store.borrow_mut().cancel(id, now()) {
            self.sync();
            self.start_ticking();
        }
    }

    fn dismiss_newest(&self) {
        let (changed, cb) = self.0.store.borrow_mut().dismiss_newest(now());
        if changed {
            self.sync();
            self.start_ticking();
        }
        if let Some(cb) = cb {
            cb();
        }
    }

    fn flush_all(&self) {
        let (changed, cbs) = self.0.store.borrow_mut().flush_all(now());
        if changed {
            self.sync();
            self.start_ticking();
        }
        run_all(cbs);
    }

    fn flush_on_unmount(&self, should_flush: bool) {
        if should_flush {
            let (_, cbs) = self.0.store.borrow_mut().flush_all(now());
            run_all(cbs);
        } else {
            self.0.store.borrow_mut().cancel_all(now());
        }
        self.0.progress.borrow_mut().clear();
        self.0.seconds.borrow_mut().clear();
    }

    fn progress_signal(&self, seq: u64) -> Option<Signal<Option<f32>>> {
        self.0.progress.borrow().get(&seq).copied()
    }

    fn seconds_signal(&self, seq: u64) -> Option<Signal<Option<u32>>> {
        self.0.seconds.borrow().get(&seq).copied()
    }

    fn sync(&self) {
        let list = self.0.store.borrow().visible(self.0.max_visible.get());
        let _ = self.0.shown.try_set(list);
    }

    fn start_ticking(&self) {
        if self.0.ticking.replace(true) {
            return;
        }
        let this = self.clone();
        self.0.owner.run(move || {
            drop(spawn(async move {
                loop {
                    timer(TICK_INTERVAL).await;
                    let paused = untracked(|| this.0.state.is_expanded());
                    let outcome = this.0.store.borrow_mut().advance(now(), paused);

                    for (seq, progress) in outcome.progress_updates {
                        if let Some(sig) = this.progress_signal(seq) {
                            let _ = sig.try_set(progress);
                        }
                    }
                    for (seq, secs) in outcome.seconds_updates {
                        if let Some(sig) = this.seconds_signal(seq) {
                            let _ = sig.try_set(secs);
                        }
                    }
                    if !outcome.removed_seqs.is_empty() {
                        let mut progress = this.0.progress.borrow_mut();
                        let mut seconds = this.0.seconds.borrow_mut();
                        for seq in outcome.removed_seqs {
                            progress.remove(&seq);
                            seconds.remove(&seq);
                        }
                    }
                    if outcome.list_changed {
                        this.sync();
                    }
                    run_all(outcome.callbacks);

                    if this.0.store.borrow().is_empty() {
                        this.0.ticking.set(false);
                        break;
                    }
                }
            }));
        });
    }
}

fn run_all(callbacks: Vec<PendingCallback>) {
    for cb in callbacks {
        cb();
    }
}

/// Per-surface slot holding the active [`UndoToaster`] runtime and any
/// requests queued before the toaster mounted. Stored via `global()` so
/// separate NSH surfaces/engines never share state.
#[derive(Clone, Default)]
struct UndoSurface(Rc<RefCell<UndoSurfaceInner>>);

#[derive(Default)]
struct UndoSurfaceInner {
    runtime: Option<UndoRuntime>,
    pending: Vec<(SharedString, UndoToastOptions)>,
    next_id: u64,
}

impl UndoSurface {
    fn with_mut<R>(&self, f: impl FnOnce(&mut UndoSurfaceInner) -> R) -> R {
        f(&mut self.0.borrow_mut())
    }
}

fn surface_slot() -> UndoSurface {
    global::<UndoSurface>().get_untracked()
}

fn try_surface_slot() -> Option<UndoSurface> {
    try_global::<UndoSurface>().map(|s| s.get_untracked())
}

/// Shows an undo toast in the surface's [`UndoToaster`] (or queues it until one
/// mounts) and returns its id.
pub fn show_undo_toast(options: UndoToastOptions) -> SharedString {
    let slot = surface_slot();
    let (id, active, replaced_commit) = slot.with_mut(|s| {
        let id = options.id.clone().unwrap_or_else(|| {
            s.next_id += 1;
            SharedString::from(format!("undo-toast-{}", s.next_id))
        });
        if let Some(runtime) = s.runtime.clone() {
            (id, Some((runtime, options)), None)
        } else {
            let mut replaced = None;
            if let Some(pos) = s.pending.iter().position(|(existing, _)| *existing == id) {
                let (_, old) = s.pending.remove(pos);
                replaced = old.on_commit;
            }
            s.pending.push((id.clone(), options));
            (id, None, replaced)
        }
    });
    if let Some((runtime, options)) = active {
        runtime.push(id.clone(), options);
    }
    if let Some(cb) = replaced_commit {
        cb();
    }
    id
}

/// Programmatically triggers Undo for toast `id`.
pub fn trigger_undo_toast(id: &str) {
    let Some(slot) = try_surface_slot() else {
        return;
    };
    let (active, pending_cb) = slot.with_mut(|s| {
        if let Some(runtime) = s.runtime.clone() {
            (Some(runtime), None)
        } else {
            let cb = s
                .pending
                .iter()
                .position(|(existing, _)| existing.as_ref() == id)
                .and_then(|pos| s.pending.remove(pos).1.on_undo);
            (None, cb)
        }
    });
    if let Some(runtime) = active {
        runtime.trigger_undo(id);
    } else if let Some(cb) = pending_cb {
        cb();
    }
}

/// Immediately commits (runs `on_commit`) and dismisses toast `id`.
pub fn commit_undo_toast(id: &str) {
    let Some(slot) = try_surface_slot() else {
        return;
    };
    let (active, pending_cb) = slot.with_mut(|s| {
        if let Some(runtime) = s.runtime.clone() {
            (Some(runtime), None)
        } else {
            let cb = s
                .pending
                .iter()
                .position(|(existing, _)| existing.as_ref() == id)
                .and_then(|pos| s.pending.remove(pos).1.on_commit);
            (None, cb)
        }
    });
    if let Some(runtime) = active {
        runtime.commit(id);
    } else if let Some(cb) = pending_cb {
        cb();
    }
}

/// Silently dismisses toast `id` without invoking `on_undo` or `on_commit`.
pub fn cancel_undo_toast(id: &str) {
    let Some(slot) = try_surface_slot() else {
        return;
    };
    let active = slot.with_mut(|s| {
        if let Some(runtime) = s.runtime.clone() {
            Some(runtime)
        } else {
            s.pending.retain(|(existing, _)| existing.as_ref() != id);
            None
        }
    });
    if let Some(runtime) = active {
        runtime.cancel(id);
    }
}

/// Immediately commits and dismisses every pending undo toast on the current
/// surface.
pub fn flush_undo_toasts() {
    let Some(slot) = try_surface_slot() else {
        return;
    };
    let (active, pending_cbs) = slot.with_mut(|s| {
        if let Some(runtime) = s.runtime.clone() {
            (Some(runtime), Vec::new())
        } else {
            let cbs = s
                .pending
                .drain(..)
                .filter_map(|(_, item)| item.on_commit)
                .collect();
            (None, cbs)
        }
    });
    if let Some(runtime) = active {
        runtime.flush_all();
    } else {
        run_all(pending_cbs);
    }
}

// ---- UndoToaster component ------------------------------------------------

/// The props of [`UndoToaster`].
#[derive(Debug, Clone, Copy, PartialEq, Props)]
pub struct UndoToasterProps {
    /// Edge of the viewport the stack anchors to. Defaults to `"bottomRight"`
    /// on desktops and `"bottomCenter"` on touch devices.
    pub placement: Prop<Option<Anchor>>,
    /// Maximum number of active toasts visible at once (default `3`).
    #[prop(default = 3)]
    pub max_visible: Prop<usize>,
    /// Extra bottom inset in points added above `safeArea().bottom` (default
    /// `16.0`; increase on mobile to clear a bottom tab bar, e.g. `64.0`).
    #[prop(default = 16.0)]
    pub bottom_offset: Prop<f32>,
    /// Card stack width in points on desktop (default `360.0`).
    pub width: Prop<Option<f32>>,
    /// Countdown indicator presentation forwarded to every toast: `"ring"`
    /// (default, Telegram-style circular countdown on the left) or `"bar"`
    /// (slim bottom progress bar).
    #[prop(default)]
    pub progress_variant: Prop<UndoProgressVariant>,
    /// Whether pressing Escape commits and dismisses the newest toast (default
    /// `true`).
    #[prop(default = true)]
    pub close_on_escape: Prop<bool>,
    /// Whether to commit all unsettled undo toasts when `UndoToaster` unmounts
    /// (default `true`).
    #[prop(default = true)]
    pub flush_on_unmount: Prop<bool>,
    /// Tailwind classes forwarded to each `UndoToast` card.
    pub toast_class: Prop<Option<SharedString>>,
    /// Inline style forwarded to each `UndoToast` card.
    #[prop(default)]
    pub toast_style: Prop<Style>,
    /// Tailwind classes forwarded to each Undo action button.
    pub action_class: Prop<Option<SharedString>>,
    /// Inline style forwarded to each Undo action button.
    #[prop(default)]
    pub action_style: Prop<Style>,
    /// Tailwind classes forwarded to each optional close button.
    pub close_class: Prop<Option<SharedString>>,
    /// Inline style forwarded to each optional close button.
    #[prop(default)]
    pub close_style: Prop<Style>,
    /// Tailwind classes forwarded to each countdown bar track (`progressVariant="bar"`).
    pub progress_track_class: Prop<Option<SharedString>>,
    /// Inline style forwarded to each countdown bar track.
    #[prop(default)]
    pub progress_track_style: Prop<Style>,
    /// Tailwind classes forwarded to each countdown ring container or bottom bar fill.
    pub progress_class: Prop<Option<SharedString>>,
    /// Inline style forwarded to each countdown ring container or bottom bar fill.
    #[prop(default)]
    pub progress_style: Prop<Style>,
}

fn toaster_motion(terminal: bool) -> ToastMotion {
    if terminal {
        ToastMotion {
            duration: Duration::ZERO,
            exit_duration: Duration::ZERO,
            ..ToastMotion::sonner()
        }
    } else {
        ToastMotion {
            duration: Duration::from_millis(MOTION_DURATION_MS as u64),
            exit_duration: Duration::from_millis(MOTION_DURATION_MS as u64),
            ..ToastMotion::sonner()
        }
    }
}

/// App-level overlay that renders and coordinates all undo toasts triggered by
/// `undoToast(...)` (TSX) or [`show_undo_toast`] (Rust).
///
/// Place `<UndoToaster />` once near the root of your app. Hovering or touching
/// the stack expands it and pauses every countdown. On unmount, unsettled
/// actions are committed automatically unless `flushOnUnmount={false}`.
#[component]
pub fn UndoToaster(props: UndoToasterProps) -> impl IntoElement {
    let terminal = idiom() == Idiom::Terminal;
    let motion = toaster_motion(terminal);
    let runtime = UndoRuntime::new(motion, props.max_visible.get_untracked());
    let slot = surface_slot();

    // Mirror props needed during cleanup or out-of-graph callbacks into plain
    // `Rc<Cell<_>>` so unmount cleanup never reads a disposed `Prop`.
    let flush_flag = Rc::new(Cell::new(props.flush_on_unmount.get_untracked()));
    {
        let flush_flag = flush_flag.clone();
        effect(move || flush_flag.set(props.flush_on_unmount.get()));
    }
    {
        let runtime = runtime.clone();
        effect(move || runtime.set_max_visible(props.max_visible.get()));
    }

    let queued = slot.with_mut(|s| {
        s.runtime = Some(runtime.clone());
        std::mem::take(&mut s.pending)
    });
    for (id, opts) in queued {
        runtime.push(id, opts);
    }

    {
        let runtime = runtime.clone();
        let flush_flag = flush_flag.clone();
        cleanup(move || {
            runtime.flush_on_unmount(flush_flag.get());
            if let Some(slot) = try_surface_slot() {
                slot.with_mut(|s| {
                    s.runtime = None;
                });
            }
        });
    }

    let placement = move || {
        props.placement.get().unwrap_or_else(|| {
            if is_desktop() {
                Anchor::BottomRight
            } else {
                Anchor::BottomCenter
            }
        })
    };

    let parts = CardParts {
        toast_class: Some(props.toast_class),
        toast_style: Some(props.toast_style),
        action_class: props.action_class,
        action_style: props.action_style,
        close_class: props.close_class,
        close_style: props.close_style,
        progress_track_class: props.progress_track_class,
        progress_track_style: props.progress_track_style,
        progress_class: props.progress_class,
        progress_style: props.progress_style,
    };

    let rt_cancel = runtime.clone();
    let rt_each = runtime.clone();
    let stack = toast_stack()
        .placement(placement)
        .motion(motion)
        .state(runtime.0.state)
        .close_on_escape(props.close_on_escape)
        .on_cancel(move || rt_cancel.dismiss_newest())
        .style_with(move |s| {
            if terminal {
                return s;
            }
            if is_desktop() {
                let w = props
                    .width
                    .get()
                    .unwrap_or(DEFAULT_DESKTOP_WIDTH)
                    .max(200.0);
                s.w(px(w)).max_w(relative(1.0))
            } else {
                s.w_full().max_w(px(DEFAULT_MOBILE_MAX_WIDTH))
            }
        })
        .child(each(
            runtime.0.shown,
            |item: &ToastSnapshot| item.seq,
            move |item, _| {
                let seq = item.with_untracked(|i| i.seq);
                let id = item.with_untracked(|i| i.id.clone());
                let id_for_undo = stored(id.clone());
                let id_for_dismiss = stored(id);
                let progress_sig = rt_each.progress_signal(seq);
                let seconds_sig = rt_each.seconds_signal(seq);
                let rt_undo = stored(rt_each.clone());
                let rt_dismiss = stored(rt_each.clone());

                build_undo_toast_card(
                    move || item.with(|i| i.title.clone()),
                    move || item.with(|i| i.description.clone()),
                    move || item.with(|i| i.undo_label.clone()),
                    move || item.with(|i| i.dismiss_label.clone()),
                    move || item.with(|i| i.close_button),
                    move || item.with(|i| i.status),
                    move || progress_sig.and_then(|s| s.get()),
                    move || seconds_sig.and_then(|s| s.get()),
                    move || props.progress_variant.get(),
                    || None,
                    move || item.with(|i| i.settled),
                    parts,
                    move || {
                        let id = id_for_undo.with(|s| s.clone());
                        let rt = rt_undo.with(|r| r.clone());
                        rt.trigger_undo(&id);
                    },
                    move || {
                        let id = id_for_dismiss.with(|s| s.clone());
                        let rt = rt_dismiss.with(|r| r.clone());
                        rt.commit(&id);
                    },
                )
            },
        ));

    if terminal {
        return stack.into_element();
    }

    overlay()
        .pointer_events(PointerEvents::BoxNone)
        .left_0()
        .right_0()
        .style_with(move |s| {
            let insets = safe_area();
            let bottom = insets.bottom.0 + props.bottom_offset.get().max(0.0);
            let top = insets.top.0 + 16.0;
            let side = if is_desktop() { 16.0 } else { 12.0 };
            let s = s.pl(px(insets.left.0 + side)).pr(px(insets.right.0 + side));
            match placement() {
                Anchor::TopLeft => s.top_0().pt(px(top)).items_start(),
                Anchor::TopCenter => s.top_0().pt(px(top)).items_center(),
                Anchor::TopRight => s.top_0().pt(px(top)).items_end(),
                Anchor::BottomLeft => s.bottom_0().pb(px(bottom)).items_start(),
                Anchor::BottomCenter => s.bottom_0().pb(px(bottom)).items_center(),
                Anchor::BottomRight => s.bottom_0().pb(px(bottom)).items_end(),
                Anchor::LeftCenter => s
                    .top_0()
                    .bottom_0()
                    .pt(px(top))
                    .pb(px(bottom))
                    .justify_center()
                    .items_start(),
                Anchor::RightCenter => s
                    .top_0()
                    .bottom_0()
                    .pt(px(top))
                    .pb(px(bottom))
                    .justify_center()
                    .items_end(),
            }
        })
        .child(stack)
        .into_element()
}
