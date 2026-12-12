//! [`Spinner`] and [`SpinnerOverlay`]: a vector loading indicator drawn on
//! `Canvas` with native UI-thread rotation, semantic theme tones, accessibility
//! semantics, reduced-motion fallback, terminal braille frames, and a
//! content-block loading overlay wrapper.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

use nsh_base::theme;
use nsh_core::canvas::{Drawing, LineCap};
use nsh_core::element::Style;
use nsh_core::platform::Idiom;
use nsh_core::prelude::*;

/// Minimum rendered diameter in points.
const MIN_SIZE: f32 = 8.0;
/// Minimum revolution period in milliseconds.
const MIN_DURATION_MS: f32 = 100.0;
/// Default revolution period in milliseconds.
const DEFAULT_DURATION_MS: f32 = 850.0;
/// Subtle track ring opacity relative to the active arc.
const TRACK_ALPHA: f32 = 0.18;
/// Dimmed content opacity while [`SpinnerOverlay`] is loading.
const OVERLAY_DIM_OPACITY: f32 = 0.45;
/// Backdrop veil opacity behind the centered spinner.
const OVERLAY_BACKDROP_ALPHA: f32 = 0.68;
/// Terminal braille spinner frames.
const TERMINAL_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// Static terminal glyph shown when paused or with reduced motion.
const TERMINAL_STATIC: &str = "◌";
/// Step interval for terminal braille frames.
const TERMINAL_STEP: Duration = Duration::from_millis(80);

/// Semantic color role for [`Spinner`] and [`SpinnerOverlay`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
#[non_exhaustive]
pub enum SpinnerTone {
    /// Inherits the surrounding text color (`currentColor`). Automatically
    /// matches `primary-foreground` inside primary buttons, `muted-foreground`
    /// inside captions, and `foreground` on normal surfaces.
    #[default]
    Inherit,
    /// Uses the theme's `primary` accent token.
    Primary,
    /// Uses the theme's `muted-foreground` token.
    Muted,
    /// Uses the theme's `destructive` token.
    Destructive,
}

/// The props of [`Spinner`].
#[derive(Debug, Clone, Copy, PartialEq, Props)]
pub struct SpinnerProps {
    /// Diameter of the indicator ring in points (default `18.0`, minimum `8.0`).
    #[prop(default = 18.0)]
    pub size: Prop<f32>,
    /// Stroke width of the ring in points. Scales proportionally with `size`
    /// when omitted.
    pub stroke_width: Prop<Option<f32>>,
    /// Semantic theme color role (default `"inherit"`, following text color).
    /// Overridden by a text color class (`text-*`) or `style` on the root.
    #[prop(default)]
    pub tone: Prop<SpinnerTone>,
    /// Whether to draw a subtle background track ring behind the active arc
    /// (default `true`).
    #[prop(default = true)]
    pub track: Prop<bool>,
    /// Whether the spinner is actively rotating (default `true`).
    /// Automatically pauses when the system's Reduce Motion preference is on.
    #[prop(default = true)]
    pub spinning: Prop<bool>,
    /// Duration of one full revolution in milliseconds (default `850.0`,
    /// minimum `100.0`).
    #[prop(default = DEFAULT_DURATION_MS)]
    pub duration: Prop<f32>,
    /// Accessible name announced by screen readers (for example `"Loading"`).
    /// Ignored when `decorative` is `true`.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Hide the spinner from screen readers when adjacent text or a button
    /// label already describes the busy state (default `false`).
    #[prop(default)]
    pub decorative: Prop<bool>,
    /// Optional content (such as a status label) placed beside the indicator.
    pub children: Prop<Children>,
}

/// The props of [`SpinnerOverlay`].
#[derive(Debug, Clone, Copy, PartialEq, Props)]
pub struct SpinnerOverlayProps {
    /// Whether the loading veil and centered spinner are shown over `children`
    /// (default `true`).
    #[prop(default = true)]
    pub loading: Prop<bool>,
    /// Optional status caption displayed under the centered spinner (e.g.
    /// `"Loading sessions…"`).
    pub label: Prop<Option<SharedString>>,
    /// Diameter of the centered spinner in points (default `24.0`, minimum `8.0`).
    #[prop(default = 24.0)]
    pub size: Prop<f32>,
    /// Stroke width of the ring in points. Scales proportionally with `size`
    /// when omitted.
    pub stroke_width: Prop<Option<f32>>,
    /// Semantic theme color role for the centered spinner (default `"primary"`).
    #[prop(default = SpinnerTone::Primary)]
    pub tone: Prop<SpinnerTone>,
    /// Whether to draw a subtle background track ring behind the active arc
    /// (default `true`).
    #[prop(default = true)]
    pub track: Prop<bool>,
    /// Duration of one full revolution in milliseconds (default `850.0`,
    /// minimum `100.0`).
    #[prop(default = DEFAULT_DURATION_MS)]
    pub duration: Prop<f32>,
    /// Whether to gently dim `children` while `loading` is `true` (default
    /// `true`), preserving context while raising spinner contrast.
    #[prop(default = true)]
    pub dim: Prop<bool>,
    /// Whether the veil intercepts pointer interactions while `loading` is
    /// `true` to prevent duplicate actions (default `true`).
    #[prop(default = true)]
    pub block_input: Prop<bool>,
    /// Accessible name announced by screen readers while loading. Falls back to
    /// `label` when omitted.
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Tailwind classes merged onto the translucent overlay backdrop.
    pub overlay_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the translucent overlay backdrop.
    #[prop(default)]
    pub overlay_style: Prop<Style>,
    /// Tailwind classes merged onto the optional status label text.
    pub label_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the optional status label text.
    #[prop(default)]
    pub label_style: Prop<Style>,
    /// The content block wrapped by the loading overlay.
    pub children: Prop<Children>,
}

/// Computes the effective ring diameter, clamping invalid or tiny values.
pub(crate) fn resolved_size(size: f32) -> f32 {
    if size.is_finite() {
        size.max(MIN_SIZE)
    } else {
        18.0
    }
}

/// Computes the effective stroke width for `size`, honoring an explicit value
/// while keeping the arc radius strictly positive.
pub(crate) fn resolved_stroke_width(size: f32, explicit: Option<f32>) -> f32 {
    let size = resolved_size(size);
    let max_stroke = (size * 0.45).max(0.5);
    let raw = match explicit {
        Some(width) if width.is_finite() => width,
        _ => (size * 0.125).clamp(1.75, 4.0),
    };
    raw.clamp(0.5, max_stroke)
}

/// Computes the effective revolution period in milliseconds.
pub(crate) fn resolved_duration_ms(duration: f32) -> f32 {
    if duration.is_finite() {
        duration.max(MIN_DURATION_MS)
    } else {
        DEFAULT_DURATION_MS
    }
}

/// Draws the vector spinner ring using the canvas view's inherited
/// `currentColor`.
fn draw_spinner(size: f32, stroke: f32, show_track: bool) -> Drawing {
    let center = size * 0.5;
    let radius = ((size - stroke) * 0.5).max(1.0);
    let mut painter = Painter::new()
        .stroke_style_from_view(nsh_core::SvgPaint::CurrentColor)
        .line_width(stroke)
        .line_cap(LineCap::Round);
    if show_track {
        painter = painter
            .global_alpha(TRACK_ALPHA)
            .begin_path()
            .arc(center, center, radius, Radians(0.0), Radians(TAU))
            .stroke()
            .global_alpha(1.0);
    }
    painter
        .begin_path()
        .arc(center, center, radius, Radians(-FRAC_PI_2), Radians(PI))
        .stroke()
        .finish()
}

/// Graphical ring indicator rotated natively on the UI thread via
/// `bind_rotate` (zero per-frame canvas redraws).
fn graphical_indicator(
    size: Prop<f32>,
    stroke_width: Prop<Option<f32>>,
    track: Prop<bool>,
    spinning: impl Fn() -> bool + Copy + 'static,
    duration: Prop<f32>,
) -> impl IntoElement {
    let angle = animated_value(0.0);
    let active_animation = stored(None::<Animation>);

    effect(move || {
        if let Some(prev) = active_animation.replace(None) {
            prev.stop();
        }
        let active = spinning();
        let reduced = reduce_motion();
        let ms = resolved_duration_ms(duration.get());
        if active && !reduced {
            angle.set(0.0);
            let anim =
                Animation::timing(&angle, 360.0, Timing::new(ms, Easing::Linear)).looped(None);
            let _ = anim.start();
            active_animation.replace(Some(anim));
        } else {
            angle.set(0.0);
        }
        cleanup(move || {
            if let Some(prev) = active_animation.replace(None) {
                prev.stop();
            }
        });
    });

    canvas(move || {
        let s = resolved_size(size.get());
        let stroke = resolved_stroke_width(s, stroke_width.get());
        draw_spinner(s, stroke, track.get())
    })
    .size(move || px(resolved_size(size.get())))
    .flex_shrink_0()
    .bind_rotate(&angle)
    .accessibility_elements_hidden(true)
}

/// Terminal fallback using braille character frames, pausing cleanly when
/// `spinning` is false or reduced motion is enabled.
fn terminal_indicator(spinning: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    let frame = signal(0usize);

    effect(move || {
        if spinning() && !reduce_motion() {
            let task = set_interval(TERMINAL_STEP, move || {
                frame.update(|i| *i = (*i + 1) % TERMINAL_FRAMES.len());
            });
            cleanup(move || task.cancel());
        }
    });

    text(move || {
        if spinning() && !reduce_motion() {
            TERMINAL_FRAMES[frame.get()]
        } else {
            TERMINAL_STATIC
        }
    })
    .accessibility_elements_hidden(true)
}

fn apply_tone(
    s: nsh_core::element::StyleRefinement,
    tone: SpinnerTone,
) -> nsh_core::element::StyleRefinement {
    match tone {
        SpinnerTone::Inherit => s,
        SpinnerTone::Primary => s.text_color(theme().primary),
        SpinnerTone::Muted => s.text_color(theme().muted_foreground),
        SpinnerTone::Destructive => s.text_color(theme().destructive),
    }
}

/// A circular loading indicator with native UI-thread rotation, theme color
/// support, accessibility semantics (`role="progressbar"`, `busy`),
/// reduced-motion fallback, and terminal rendering.
///
/// The indicator inherits its surrounding text color by default (`tone="inherit"`),
/// or takes a semantic `tone` (`"primary"`, `"muted"`, `"destructive"`). Any
/// `class` or `style` placed on `Spinner` overrides the root defaults.
#[component]
pub fn Spinner(props: SpinnerProps) -> impl IntoElement {
    let has_children = move || !props.children.get().is_empty();
    let is_terminal = move || idiom() == Idiom::Terminal;
    let is_spinning = move || props.spinning.get();

    view()
        .flex_row()
        .items_center()
        .style_when(has_children, move |s| {
            if is_terminal() {
                s.gap(px(1.0))
            } else {
                s.gap_2()
            }
        })
        .style_with(move |s| apply_tone(s, props.tone.get()))
        .accessible(move || !props.decorative.get())
        .accessibility_elements_hidden(props.decorative)
        .role(AccessibilityRole::Progressbar)
        .optional_label(props.accessibility_label)
        .accessibility_state(move || AccessibilityState {
            busy: props.spinning.get(),
            ..Default::default()
        })
        .child(
            when(is_terminal, move || terminal_indicator(is_spinning)).otherwise(move || {
                graphical_indicator(
                    props.size,
                    props.stroke_width,
                    props.track,
                    is_spinning,
                    props.duration,
                )
            }),
        )
        .child(props.children)
}

/// A content-block loading overlay that wraps any view (`children`) and shows a
/// centered [`Spinner`] with an optional status `label` over a translucent veil
/// while `loading` is `true`.
///
/// Preserves the wrapped content's layout and context while dimming it (`dim`)
/// and blocking pointer interactions (`blockInput`) to prevent duplicate
/// submissions. When `loading` becomes `false`, the overlay and spinner unmount
/// immediately so zero animation work runs at rest.
#[component]
pub fn SpinnerOverlay(props: SpinnerOverlayProps) -> impl IntoElement {
    let is_terminal = move || idiom() == Idiom::Terminal;
    let dimmed = move || props.loading.get() && props.dim.get() && !is_terminal();

    let accessible_name = move || {
        props
            .accessibility_label
            .get()
            .or_else(|| props.label.get())
    };

    view()
        .relative()
        .accessibility_state(move || AccessibilityState {
            busy: props.loading.get(),
            ..Default::default()
        })
        .child(
            view()
                .w_full()
                .flex_grow(1.0)
                .style_when(dimmed, |s| s.opacity(OVERLAY_DIM_OPACITY))
                .style_when(
                    move || !reduce_motion(),
                    |s| s.transition_opacity().duration(180.0),
                )
                .child(props.children),
        )
        .child(when(props.loading, move || {
            view()
                .absolute()
                .top_0()
                .right_0()
                .bottom_0()
                .left_0()
                .items_center()
                .justify_center()
                .style_with(move |s| {
                    let s = if is_terminal() {
                        s.gap(px(1.0)).bg(theme().background)
                    } else {
                        s.gap_2()
                            .bg(theme().background.opacity(OVERLAY_BACKDROP_ALPHA))
                    };
                    apply_tone(s, props.tone.get())
                })
                .pointer_events(move || {
                    if props.block_input.get() {
                        PointerEvents::Auto
                    } else {
                        PointerEvents::None
                    }
                })
                .accessible(true)
                .role(AccessibilityRole::Progressbar)
                .optional_label(accessible_name)
                .accessibility_state(|| AccessibilityState {
                    busy: true,
                    ..Default::default()
                })
                .app_class(props.overlay_class)
                .inline_style(props.overlay_style)
                .child(
                    when(is_terminal, || terminal_indicator(|| true)).otherwise(move || {
                        graphical_indicator(
                            props.size,
                            props.stroke_width,
                            props.track,
                            || true,
                            props.duration,
                        )
                    }),
                )
                .child(when(
                    move || {
                        props
                            .label
                            .with(|l| l.as_ref().is_some_and(|s| !s.is_empty()))
                    },
                    move || {
                        text(move || props.label.get().unwrap_or_default())
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().muted_foreground)
                            .app_class(props.label_class)
                            .inline_style(props.label_style)
                    },
                ))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_and_stroke_clamp_safely() {
        assert_eq!(resolved_size(18.0), 18.0);
        assert_eq!(resolved_size(2.0), MIN_SIZE);
        assert_eq!(resolved_size(f32::NAN), 18.0);

        assert!((resolved_stroke_width(16.0, None) - 2.0).abs() < 0.01);
        assert!((resolved_stroke_width(24.0, None) - 3.0).abs() < 0.01);
        assert_eq!(resolved_stroke_width(64.0, None), 4.0);
        assert_eq!(resolved_stroke_width(12.0, Some(99.0)), 12.0 * 0.45);
        assert_eq!(resolved_stroke_width(16.0, Some(-1.0)), 0.5);
    }

    #[test]
    fn duration_clamps_safely() {
        assert_eq!(resolved_duration_ms(850.0), 850.0);
        assert_eq!(resolved_duration_ms(10.0), MIN_DURATION_MS);
        assert_eq!(resolved_duration_ms(f32::INFINITY), DEFAULT_DURATION_MS);
    }
}
