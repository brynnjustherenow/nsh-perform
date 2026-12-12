//! [`GroupCard`] and [`GroupCardRow`]: iOS/macOS-style grouped list cards that
//! merge adjacent rows into a single rounded container with automatic hairline
//! dividers (no manual `isLast` prop required), optional section title and
//! footer hint, adaptive desktop/mobile touch density, and TUI support.

use nsh_base::{button, theme};
use nsh_core::SvgPaint;
use nsh_core::canvas::{Drawing, LineCap, LineJoin};
use nsh_core::element::Style;
use nsh_core::platform::Idiom;
use nsh_core::prelude::*;

// ---- Vector indicators drawn on Canvas (zero SVG dependency) --------------

/// Draws a crisp 14x14 disclosure chevron (`›`) in the inherited text color.
fn draw_chevron() -> Drawing {
    Painter::new()
        .stroke_style_from_view(SvgPaint::CurrentColor)
        .line_width(1.6)
        .line_cap(LineCap::Round)
        .line_join(LineJoin::Round)
        .begin_path()
        .move_to(5.25, 3.25)
        .line_to(9.0, 7.0)
        .line_to(5.25, 10.75)
        .stroke()
        .finish()
}

/// Draws a crisp 16x16 checkmark (`✓`) in the inherited text color.
fn draw_check() -> Drawing {
    Painter::new()
        .stroke_style_from_view(SvgPaint::CurrentColor)
        .line_width(2.0)
        .line_cap(LineCap::Round)
        .line_join(LineJoin::Round)
        .begin_path()
        .move_to(3.25, 8.25)
        .line_to(6.5, 11.5)
        .line_to(12.75, 4.75)
        .stroke()
        .finish()
}

// ---- GroupCard ------------------------------------------------------------

/// The props of [`GroupCard`].
#[derive(Debug, Clone, Copy, PartialEq, Props)]
pub struct GroupCardProps {
    /// Optional section heading displayed above the card (announced with
    /// `role="header"`). Ignored when a custom `header` slot is provided.
    pub title: Prop<Option<SharedString>>,
    /// Optional explanatory caption displayed below the card.
    pub footer: Prop<Option<SharedString>>,
    /// Optional custom header slot rendered above the card in place of `title`.
    pub header: Prop<Option<Slot>>,
    /// Whether to automatically insert a 1pt hairline divider between adjacent
    /// child rows, never after the last row (default `true`).
    #[prop(default = true)]
    pub dividers: Prop<bool>,
    /// Leading inset of row dividers in points (default `0.0`; set e.g. `52.0`
    /// to align dividers with row titles past a leading icon badge).
    #[prop(default = 0.0)]
    pub divider_inset: Prop<f32>,
    /// Tailwind classes merged onto the rounded card container.
    pub card_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the rounded card container.
    #[prop(default)]
    pub card_style: Prop<Style>,
    /// Tailwind classes merged onto the section title text.
    pub title_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the section title text.
    #[prop(default)]
    pub title_style: Prop<Style>,
    /// Tailwind classes merged onto the footer caption text.
    pub footer_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the footer caption text.
    #[prop(default)]
    pub footer_style: Prop<Style>,
    /// Tailwind classes merged onto each hairline divider.
    pub divider_class: Prop<Option<SharedString>>,
    /// Inline style merged onto each hairline divider.
    #[prop(default)]
    pub divider_style: Prop<Style>,
    /// The rows inside the group (`GroupCardRow`, custom rows, `<Each>` lists,
    /// `SwipeRow`, `ContextMenu`, etc.). Dividers are placed automatically
    /// between adjacent children without needing an `isLast` prop.
    pub children: Prop<Children>,
}

/// An iOS/macOS-style grouped list card that visually merges its child rows
/// into one rounded surface with automatic hairline dividers between rows.
///
/// Works equally well with static [`GroupCardRow`] children (settings pages)
/// and dynamic `<Each>` collections (history lists, swipe rows, context menus)
/// without passing an `isLast` flag through every row wrapper.
#[component]
pub fn GroupCard(props: GroupCardProps) -> impl IntoElement {
    let terminal = move || idiom() == Idiom::Terminal;
    let has_custom_header = move || props.header.with(Option::is_some);
    let has_title = move || {
        !has_custom_header()
            && props
                .title
                .with(|t| t.as_ref().is_some_and(|s| !s.is_empty()))
    };
    let has_footer = move || {
        props
            .footer
            .with(|f| f.as_ref().is_some_and(|s| !s.is_empty()))
    };

    let card = view()
        .w_full()
        .role(AccessibilityRole::List)
        .optional_label(props.title)
        .style_with(move |s| {
            if terminal() {
                s.border_1().border_color(theme().border)
            } else {
                s.overflow_hidden()
                    .rounded_xl()
                    .border_1()
                    .border_color(theme().border)
                    .bg(theme().popover)
            }
        })
        .app_class(props.card_class)
        .inline_style(props.card_style)
        .children_each(props.children, move |child, at| {
            let show_divider = move || props.dividers.get() && !at.is_last();
            view()
                .w_full()
                .child(child)
                .child(when(show_divider, move || {
                    view()
                        .h(px(1.0))
                        .bg(move || theme().border)
                        .style_with(move |s| {
                            if terminal() {
                                return s;
                            }
                            let inset = props.divider_inset.get();
                            if inset.is_finite() && inset > 0.0 {
                                s.ml(px(inset))
                            } else {
                                s
                            }
                        })
                        .accessibility_elements_hidden(true)
                        .app_class(props.divider_class)
                        .inline_style(props.divider_style)
                }))
        });

    view()
        .w_full()
        .style_with(move |s| {
            if terminal() {
                s.gap(px(1.0))
            } else {
                s.gap_1p5()
            }
        })
        .child(props.header.place(|h| h))
        .child(when(has_title, move || {
            text(move || props.title.get().unwrap_or_default())
                .role(AccessibilityRole::Header)
                .style_with(move |s| {
                    if terminal() {
                        s.text_color(theme().muted_foreground)
                    } else {
                        s.px_1()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme().muted_foreground)
                    }
                })
                .app_class(props.title_class)
                .inline_style(props.title_style)
        }))
        .child(card)
        .child(when(has_footer, move || {
            text(move || props.footer.get().unwrap_or_default())
                .style_with(move |s| {
                    if terminal() {
                        s.text_color(theme().muted_foreground)
                    } else {
                        s.px_1().text_xs().text_color(theme().muted_foreground)
                    }
                })
                .app_class(props.footer_class)
                .inline_style(props.footer_style)
        }))
}

// ---- GroupCardRow ---------------------------------------------------------

/// The props of [`GroupCardRow`].
#[derive(Debug, Clone, Copy, PartialEq, Props)]
pub struct GroupCardRowProps {
    /// Primary title of the row.
    pub title: Prop<SharedString>,
    /// Optional secondary description displayed under `title`.
    pub subtitle: Prop<Option<SharedString>>,
    /// Optional trailing summary value (such as `"简体中文"` or `"跟随系统"`)
    /// shown on the right before `trailing` / `chevron`.
    pub value: Prop<Option<SharedString>>,
    /// Optional leading slot (icon badge, avatar, status indicator).
    pub leading: Prop<Option<Slot>>,
    /// Optional trailing slot (switch, badge, custom button).
    pub trailing: Prop<Option<Slot>>,
    /// Shows a disclosure chevron (`›`) at the trailing edge (default `false`).
    /// Also makes the row pressable automatically unless `pressable` is `false`.
    #[prop(default = false)]
    pub chevron: Prop<bool>,
    /// Selected state for single-select / radio-style rows (`Some(true)`
    /// announces selected to screen readers and draws a primary checkmark when
    /// no custom `trailing` slot is set). Also makes the row pressable unless
    /// `pressable` is `false`.
    pub selected: Prop<Option<bool>>,
    /// Explicitly controls whether the row behaves as a pressable button
    /// (keyboard focus, hover/active washes, `onPress`). When omitted (`None`),
    /// defaults to `true` if `chevron` is `true` or `selected` is `Some`, and
    /// `false` otherwise (so rows containing a `Switch` do not steal focus or
    /// clicks).
    pub pressable: Prop<Option<bool>>,
    /// Renders the title in `theme().destructive` for destructive actions
    /// (default `false`).
    #[prop(default = false)]
    pub destructive: Prop<bool>,
    /// Disables presses and dims the row (default `false`).
    #[prop(default = false)]
    pub disabled: Prop<bool>,
    /// Accessible name read by screen readers. Defaults to `title` (plus
    /// `value` when set).
    pub accessibility_label: Prop<Option<SharedString>>,
    /// Tailwind classes merged onto the title text.
    pub title_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the title text.
    #[prop(default)]
    pub title_style: Prop<Style>,
    /// Tailwind classes merged onto the subtitle text.
    pub subtitle_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the subtitle text.
    #[prop(default)]
    pub subtitle_style: Prop<Style>,
    /// Tailwind classes merged onto the trailing value text.
    pub value_class: Prop<Option<SharedString>>,
    /// Inline style merged onto the trailing value text.
    #[prop(default)]
    pub value_style: Prop<Style>,
}

/// The events of [`GroupCardRow`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum GroupCardRowEvent {
    /// The pressable row was activated by pointer, touch, or keyboard.
    Press,
}

fn row_content(
    props: GroupCardRowProps,
    terminal: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    let has_subtitle = move || {
        props
            .subtitle
            .with(|s| s.as_ref().is_some_and(|text| !text.is_empty()))
    };
    let has_value = move || {
        props
            .value
            .with(|v| v.as_ref().is_some_and(|text| !text.is_empty()))
    };
    let show_check =
        move || props.selected.get() == Some(true) && props.trailing.with(Option::is_none);

    view()
        .w_full()
        .flex_row()
        .items_center()
        .style_with(move |s| {
            if terminal() {
                s.gap(px(1.0)).px(px(1.0))
            } else if is_desktop() {
                s.gap_3().px_4().py_2p5().min_h(px(40.0))
            } else {
                s.gap_3().px_4().py_3().min_h(px(48.0))
            }
        })
        .child(props.leading.place(|slot| slot.flex_shrink_0()))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_0p5()
                .child(
                    text(props.title)
                        .text_sm()
                        .text_color(move || {
                            if props.destructive.get() {
                                theme().destructive
                            } else {
                                theme().popover_foreground
                            }
                        })
                        .app_class(props.title_class)
                        .inline_style(props.title_style),
                )
                .child(when(has_subtitle, move || {
                    text(move || props.subtitle.get().unwrap_or_default())
                        .text_xs()
                        .text_color(move || theme().muted_foreground)
                        .app_class(props.subtitle_class)
                        .inline_style(props.subtitle_style)
                })),
        )
        .child(when(has_value, move || {
            text(move || props.value.get().unwrap_or_default())
                .flex_shrink_0()
                .text_sm()
                .text_color(move || theme().muted_foreground)
                .app_class(props.value_class)
                .inline_style(props.value_style)
        }))
        .child(props.trailing.place(|slot| slot.flex_shrink_0()))
        .child(when(show_check, move || {
            view()
                .flex_shrink_0()
                .w(px(20.0))
                .items_center()
                .justify_end()
                .text_color(move || theme().primary)
                .accessibility_elements_hidden(true)
                .child(when(terminal, || text("*")).otherwise(|| canvas(draw_check).size(px(16.0))))
        }))
        .child(when(props.chevron, move || {
            view()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .text_color(move || theme().muted_foreground)
                .accessibility_elements_hidden(true)
                .child(
                    when(terminal, || text(">")).otherwise(|| canvas(draw_chevron).size(px(14.0))),
                )
        }))
}

/// A standard iOS/macOS-style row for [`GroupCard`], supporting a leading icon
/// slot, title + subtitle, trailing value, custom trailing control (e.g.
/// `Switch`), disclosure chevron, single-select checkmark, and destructive
/// styling.
#[component]
pub fn GroupCardRow(props: GroupCardRowProps, cx: Scope<GroupCardRowEvent>) -> impl IntoElement {
    let terminal = move || idiom() == Idiom::Terminal;
    let is_pressable = move || {
        props
            .pressable
            .get()
            .unwrap_or_else(|| props.chevron.get() || props.selected.get().is_some())
    };
    let is_selected = move || props.selected.get() == Some(true);
    let label = move || {
        props.accessibility_label.get().or_else(|| {
            let t = props.title.get();
            match props.value.get() {
                Some(v) if !v.is_empty() => Some(SharedString::from(format!("{t}, {v}"))),
                _ => Some(t),
            }
        })
    };

    view().w_full().child(
        when(is_pressable, move || {
            button()
                .w_full()
                .disabled(props.disabled)
                .selected(is_selected)
                .accessibility_label(label)
                .on_press(move || cx.emit(GroupCardRowEvent::Press))
                .transition_all()
                .duration(120.0)
                .hover(|s| s.bg(move || theme().accent))
                .active(|s| s.bg(move || theme().muted))
                .focus_visible(|s| s.bg(move || theme().accent))
                .disabled_style(|s| s.opacity(0.5))
                .child(row_content(props, terminal))
        })
        .otherwise(move || {
            view()
                .w_full()
                .style_when(props.disabled, |s| s.opacity(0.5))
                .child(row_content(props, terminal))
        }),
    )
}
