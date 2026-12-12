//! Translates NSH Tailwind `class` strings and theme semantic tokens into
//! [`activitykit::layout::Style`] using `nsh_core::tailwind` directly (no
//! hand-rolled Tailwind parser).
//!
//! Supported classes are evaluated in both light and dark appearances against
//! `nsh_base::theme()` + `nsh_core::prelude::tokens()`, automatically producing
//! [`activitykit::layout::Color::Adaptive`] pairs whenever light and dark
//! colors differ. Unknown classes or CSS features unsupported by ActivityKit
//! emit `log::warn!` diagnostics and are safely ignored.

use activitykit::layout::{
    Alignment, Bindable, Color, Dimension, FontDesign, FontWeight, Frame, HorizontalAlignment,
    Padding, Style, VerticalAlignment,
};
use nsh_core::geometry::{Points, Size};
use nsh_core::tailwind::{
    self, ClassEnvironment, ClassProps, Context as TwContext, Platform as TwPlatform,
    Pointer as TwPointer, Theme as TwTheme,
};
use nsh_core::{Color as NshColor, FamilyName, FontVariant, Hsla, TextAlign, prelude::*};
use serde_json::{Map as JsonMap, Value as JsonValue};
use taffy::{
    AlignContentKeyword, AlignItemsKeyword, ExpandedDimension, ExpandedLengthPercentage,
    ExpandedLengthPercentageAuto,
};

use super::types::{
    LiveAlignment, LiveButtonStyle, LiveContentTransition, LiveFont, LiveFontDesign,
    LiveFontWeight, LiveHorizontalAlignment,
};

/// Explicit typed style overrides that sit on top of Tailwind `class` rules.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyleOverrides {
    pub font: Option<LiveFont>,
    pub size: Option<f64>,
    pub weight: Option<LiveFontWeight>,
    pub design: Option<LiveFontDesign>,
    pub font_family: Option<String>,
    pub monospaced_digit: Option<bool>,
    pub color: Option<String>,
    pub background: Option<String>,
    pub tint: Option<String>,
    pub corner_radius: Option<f64>,
    pub opacity: Option<f64>,
    pub line_limit: Option<u8>,
    pub minimum_scale_factor: Option<f64>,
    pub text_align: Option<LiveHorizontalAlignment>,
    pub button_style: Option<LiveButtonStyle>,
    pub content_transition: Option<LiveContentTransition>,
    pub frame_alignment: Option<LiveAlignment>,
}

/// Stack layout hints extracted from Tailwind `class` (`gap-*`, `items-*`) so
/// `Row`, `Col`, and `ZStack` can apply them alongside explicit props.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StackHints {
    pub spacing: Option<f64>,
    pub horizontal_alignment: Option<HorizontalAlignment>,
    pub vertical_alignment: Option<VerticalAlignment>,
    pub z_alignment: Option<Alignment>,
}

/// Output of translating a node's Tailwind `class` + explicit style overrides.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TranslatedStyle {
    /// Compiled `activitykit::layout::Style`, or `None` if no style members were set.
    pub style: Option<Style>,
    /// Stack hints extracted from `gap-*` and `items-*`.
    pub stack: StackHints,
    /// Non-fatal warnings for unknown or ActivityKit-unsupported classes.
    pub warnings: Vec<String>,
}

/// Formats a packed NSH `Color` (`0xRRGGBBAA`) as `#RRGGBB` (when opaque) or `#RRGGBBAA`.
pub fn nsh_color_to_hex(c: NshColor) -> String {
    let raw = c.0;
    let a = raw & 0xff;
    if a == 0xff {
        format!("#{:06X}", raw >> 8)
    } else {
        format!("#{:08X}", raw)
    }
}

/// Builds a light or dark `activitykit::Color` from two packed NSH colors.
fn adaptive_or_hex(light: NshColor, dark: NshColor) -> Color {
    let l = nsh_color_to_hex(light);
    let d = nsh_color_to_hex(dark);
    if l == d {
        Color::Hex(l)
    } else {
        Color::adaptive(l, d)
    }
}

/// Builds a [`nsh_core::tailwind::Theme`] whose color table includes both
/// Tailwind 4's palette and NSH's active semantic theme tokens for one appearance.
fn build_tw_theme(dark: bool) -> TwTheme {
    let mut colors = JsonMap::new();

    // 1. NSH base semantic tokens (always present, even outside a running surface).
    let base = nsh_base::Theme::default();
    let base_entries: [(&str, AdaptiveColor); 17] = [
        ("background", base.background),
        ("foreground", base.foreground),
        ("card", base.card),
        ("card-foreground", base.card_foreground),
        ("popover", base.popover),
        ("popover-foreground", base.popover_foreground),
        ("primary", base.primary),
        ("primary-foreground", base.primary_foreground),
        ("secondary", base.secondary),
        ("secondary-foreground", base.secondary_foreground),
        ("muted", base.muted),
        ("muted-foreground", base.muted_foreground),
        ("accent", base.accent),
        ("accent-foreground", base.accent_foreground),
        ("destructive", base.destructive),
        ("border", base.border),
        ("ring", base.ring),
    ];
    for (name, adaptive) in base_entries {
        let hsla = if dark { adaptive.dark } else { adaptive.light };
        colors.insert(
            name.to_owned(),
            JsonValue::String(nsh_color_to_hex(NshColor::from(hsla))),
        );
    }

    // 2. Override with the live surface's active `tokens()` when running inside an engine.
    if let Some(live_tokens) = try_live_tokens() {
        for (name, adaptive) in live_tokens.colors() {
            let hsla = if dark { adaptive.dark } else { adaptive.light };
            colors.insert(
                name.to_owned(),
                JsonValue::String(nsh_color_to_hex(NshColor::from(hsla))),
            );
        }
    }

    let mut root = JsonMap::new();
    root.insert("colors".to_owned(), JsonValue::Object(colors));
    let json = JsonValue::Object(root).to_string();
    TwTheme::from_json(&json).unwrap_or_default()
}

fn try_live_tokens() -> Option<std::sync::Arc<Tokens>> {
    // Only read ambient `tokens()` when running inside a live NSH engine.
    if nsh_core::prelude::try_os().is_some() {
        Some(nsh_core::prelude::tokens())
    } else {
        None
    }
}

/// Resolves a user-supplied color string into an [`activitykit::layout::Color`]:
/// - ActivityKit color names (`"red"`, `"green"`, `"primary"`, `"secondary"`, `"accent"`, etc.)
/// - NSH semantic theme tokens (`"foreground"`, `"muted-foreground"`, `"destructive"`, `"card"`, etc.)
/// - Any CSS color parsed by `nsh_core::Color::parse` / `Hsla` (`#RRGGBB`, `#RRGGBBAA`, `rgb()`, `oklch()`, etc.)
pub fn resolve_color(input: &str) -> Option<Color> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 1. Exact ActivityKit color name (`red`, `green`, `blue`, `primary`, `secondary`, `accent`, ...).
    if let Ok(named) = serde_json::from_value::<activitykit::layout::ColorName>(JsonValue::String(
        trimmed.to_owned(),
    )) {
        return Some(Color::Named(named));
    }

    // 2. NSH semantic theme token (adaptive light/dark pair).
    if let Some(adaptive) = lookup_semantic_color(trimmed) {
        return Some(adaptive_or_hex(
            NshColor::from(adaptive.light),
            NshColor::from(adaptive.dark),
        ));
    }

    // 3. Any CSS color via `nsh_core::Color::parse` or `Hsla::from_str`.
    if let Some(parsed) = NshColor::parse(trimmed) {
        return Some(Color::Hex(nsh_color_to_hex(parsed)));
    }
    if let Ok(hsla) = trimmed.parse::<Hsla>() {
        return Some(Color::Hex(nsh_color_to_hex(NshColor::from(hsla))));
    }

    None
}

fn lookup_semantic_color(name: &str) -> Option<AdaptiveColor> {
    if let Some(live) = try_live_tokens()
        && let Some(c) = live.colors().find(|(k, _)| *k == name).map(|(_, c)| c)
    {
        return Some(c);
    }
    let t = nsh_base::Theme::default();
    match name {
        "background" => Some(t.background),
        "foreground" => Some(t.foreground),
        "card" => Some(t.card),
        "card-foreground" => Some(t.card_foreground),
        "popover" => Some(t.popover),
        "popover-foreground" => Some(t.popover_foreground),
        "primary" => Some(t.primary),
        "primary-foreground" => Some(t.primary_foreground),
        "secondary" => Some(t.secondary),
        "secondary-foreground" => Some(t.secondary_foreground),
        "muted" => Some(t.muted),
        "muted-foreground" => Some(t.muted_foreground),
        "accent" => Some(t.accent),
        "accent-foreground" => Some(t.accent_foreground),
        "destructive" => Some(t.destructive),
        "border" => Some(t.border),
        "ring" => Some(t.ring),
        _ => None,
    }
}

fn map_weight(w: u16) -> FontWeight {
    match w {
        ..=150 => FontWeight::Thin,
        151..=250 => FontWeight::UltraLight,
        251..=350 => FontWeight::Light,
        351..=450 => FontWeight::Regular,
        451..=550 => FontWeight::Medium,
        551..=650 => FontWeight::Semibold,
        651..=750 => FontWeight::Bold,
        751..=850 => FontWeight::Heavy,
        851.. => FontWeight::Black,
    }
}

fn lp_points(lp: taffy::LengthPercentage) -> Option<f64> {
    match lp.expand() {
        ExpandedLengthPercentage::Length(v) if v.is_finite() => Some(f64::from(v)),
        _ => None,
    }
}

fn dim_points_or_full(dim: taffy::Dimension) -> (Option<f64>, bool) {
    match dim.expand() {
        ExpandedDimension::Length(v) if v.is_finite() => (Some(f64::from(v)), false),
        ExpandedDimension::Percent(p) if (p - 1.0).abs() < 0.001 => (None, true),
        _ => (None, false),
    }
}

fn lpa_points_or_full(lpa: taffy::LengthPercentageAuto) -> (Option<f64>, bool) {
    match lpa.expand() {
        ExpandedLengthPercentageAuto::Length(v) if v.is_finite() => (Some(f64::from(v)), false),
        ExpandedLengthPercentageAuto::Percent(p) if (p - 1.0).abs() < 0.001 => (None, true),
        _ => (None, false),
    }
}

/// Translates Tailwind `class` + explicit ActivityKit overrides into an
/// [`activitykit::layout::Style`] and stack hints.
pub fn translate_style(class: Option<&str>, overrides: &StyleOverrides) -> TranslatedStyle {
    let mut out = TranslatedStyle::default();
    let mut style = Style::new();
    let mut has_any_style = false;

    if let Some(raw_classes) = class
        && !raw_classes.trim().is_empty()
    {
        let light_theme = build_tw_theme(false);
        let dark_theme = build_tw_theme(true);

        let light_list = tailwind::parse(&light_theme, raw_classes);
        let dark_list = tailwind::parse(&dark_theme, raw_classes);

        // 1. Report unknown Tailwind classes as warnings (never panic).
        for unknown in light_list.unknown() {
            let msg = format!(
                "nsh-perform/live-activity: unknown or unsupported class `{unknown}` ignored"
            );
            log::warn!("{msg}");
            out.warnings.push(msg);
        }

        // 2. Apply in both light and dark modes to capture `dark:*` and adaptive theme tokens.
        let mut light_style = nsh_core::Style::default();
        let mut light_props = ClassProps::default();
        let light_cx = TwContext {
            env: ClassEnvironment {
                dark: false,
                platform: TwPlatform::Ios,
                reduce_motion: false,
                pointer: TwPointer::Coarse,
                terminal: false,
            },
            window: Size {
                width: Points(390.0),
                height: Points(844.0),
            },
            rtl: false,
            states: 0,
            position: 0,
            group: &|_| 0,
        };
        light_list.apply(
            &light_cx,
            &light_theme,
            &mut light_style,
            &mut light_props,
            |_| {},
        );

        let mut dark_style = nsh_core::Style::default();
        let mut dark_props = ClassProps::default();
        let dark_cx = TwContext {
            env: ClassEnvironment {
                dark: true,
                platform: TwPlatform::Ios,
                reduce_motion: false,
                pointer: TwPointer::Coarse,
                terminal: false,
            },
            window: light_cx.window,
            rtl: false,
            states: 0,
            position: 0,
            group: &|_| 0,
        };
        dark_list.apply(
            &dark_cx,
            &dark_theme,
            &mut dark_style,
            &mut dark_props,
            |_| {},
        );

        // 3. Warn on valid Tailwind properties that ActivityKit does not support.
        if light_style.view.effects.is_some() {
            let msg = "nsh-perform/live-activity: shadow/blur/gradient effects in `class` are not supported by ActivityKit and were ignored".to_owned();
            log::warn!("{msg}");
            out.warnings.push(msg);
        }
        if !light_style.view.transform.is_identity() {
            let msg = "nsh-perform/live-activity: CSS transforms in `class` are not supported by ActivityKit and were ignored".to_owned();
            log::warn!("{msg}");
            out.warnings.push(msg);
        }
        if light_style.view.borders.widths.top.0 > 0.0
            || light_style.view.borders.widths.right.0 > 0.0
            || light_style.view.borders.widths.bottom.0 > 0.0
            || light_style.view.borders.widths.left.0 > 0.0
        {
            let msg = "nsh-perform/live-activity: border utilities in `class` are not supported by ActivityKit (use `keyline` on the island or a `ZStack` backdrop instead)".to_owned();
            log::warn!("{msg}");
            out.warnings.push(msg);
        }

        // 4. Text properties -> ActivityKit Style.
        if let Some(sz) = light_style.text.font_size {
            let clamped = f64::from(sz.0).clamp(6.0, 96.0);
            style = style.size(clamped);
            has_any_style = true;
        }
        if let Some(w) = light_style.text.font_weight {
            style = style.weight(map_weight(w));
            has_any_style = true;
        }
        if let Some(family) = light_style.text.font_family {
            let mut matched = false;
            nsh_core::for_each_font_family(&family.name(), |name| {
                if matched {
                    return;
                }
                match name {
                    FamilyName::Monospace => {
                        style = style.clone().design(FontDesign::Monospaced);
                        has_any_style = true;
                        matched = true;
                    }
                    FamilyName::Serif => {
                        style = style.clone().design(FontDesign::Serif);
                        has_any_style = true;
                        matched = true;
                    }
                    FamilyName::Rounded => {
                        style = style.clone().design(FontDesign::Rounded);
                        has_any_style = true;
                        matched = true;
                    }
                    FamilyName::System => {
                        style = style.clone().design(FontDesign::Default);
                        has_any_style = true;
                        matched = true;
                    }
                    FamilyName::Named(n) => {
                        if n.eq_ignore_ascii_case("rounded") {
                            style = style.clone().design(FontDesign::Rounded);
                            has_any_style = true;
                            matched = true;
                        } else if !n.is_empty() && n.len() <= 64 {
                            style = style.clone().font_family(n);
                            has_any_style = true;
                            matched = true;
                        }
                    }
                    _ => {}
                }
            });
        }
        if light_style
            .text
            .font_variant
            .is_some_and(|v| v.0 & FontVariant::TABULAR_NUMS != 0)
        {
            style = style.monospaced_digit();
            has_any_style = true;
        }
        if let (Some(lc), Some(dc)) = (light_style.text.color, dark_style.text.color) {
            style = style.color(adaptive_or_hex(lc, dc));
            has_any_style = true;
        } else if let Some(lc) = light_style.text.color {
            style = style.color(Color::Hex(nsh_color_to_hex(lc)));
            has_any_style = true;
        }
        if let Some(align) = light_style.text.text_align {
            let mapped = match align {
                TextAlign::Left | TextAlign::Auto | TextAlign::Justify => {
                    HorizontalAlignment::Leading
                }
                TextAlign::Center => HorizontalAlignment::Center,
                TextAlign::Right => HorizontalAlignment::Trailing,
            };
            style = style.alignment(mapped);
            has_any_style = true;
        }
        if let Some(lines) = light_props.number_of_lines
            && lines > 0
        {
            style = style.line_limit(lines.min(10) as u8);
            has_any_style = true;
        }

        // 5. Visual properties -> ActivityKit Style.
        let light_bg = light_style.view.background_color;
        let dark_bg = dark_style.view.background_color;
        if light_bg != NshColor::TRANSPARENT || dark_bg != NshColor::TRANSPARENT {
            style = style.background(adaptive_or_hex(light_bg, dark_bg));
            has_any_style = true;
        }

        let light_tint = light_style
            .view
            .accent_color
            .or(light_style.view.tint_color);
        let dark_tint = dark_style.view.accent_color.or(dark_style.view.tint_color);
        if let (Some(lt), Some(dt)) = (light_tint, dark_tint) {
            style = style.tint(adaptive_or_hex(lt, dt));
            has_any_style = true;
        } else if let Some(lt) = light_tint {
            style = style.tint(Color::Hex(nsh_color_to_hex(lt)));
            has_any_style = true;
        }

        if light_style.view.border_radius.0 > 0.0 {
            let r = f64::from(light_style.view.border_radius.0).clamp(0.0, 64.0);
            style = style.corner_radius(r);
            has_any_style = true;
        }

        if (light_style.view.opacity - 1.0).abs() > 0.0001 {
            let o = f64::from(light_style.view.opacity).clamp(0.0, 1.0);
            style = style.opacity(o);
            has_any_style = true;
        }

        // 6. Layout properties (padding, frame, gap, align-items).
        let pad = light_style.layout.padding;
        let pt = lp_points(pad.top).unwrap_or(0.0).clamp(0.0, 64.0);
        let pr = lp_points(pad.right).unwrap_or(0.0).clamp(0.0, 64.0);
        let pb = lp_points(pad.bottom).unwrap_or(0.0).clamp(0.0, 64.0);
        let pl = lp_points(pad.left).unwrap_or(0.0).clamp(0.0, 64.0);
        if pt > 0.0 || pr > 0.0 || pb > 0.0 || pl > 0.0 {
            if (pt - pr).abs() < 0.01 && (pt - pb).abs() < 0.01 && (pt - pl).abs() < 0.01 {
                style = style.padding(Padding::All(pt));
            } else {
                // ActivityKit edge order: [top, leading, bottom, trailing].
                style = style.padding(Padding::Edges([pt, pl, pb, pr]));
            }
            has_any_style = true;
        }

        let mut frame = Frame::new();
        let mut has_frame = false;

        let (w_pts, w_full) = dim_points_or_full(light_style.layout.size.width);
        let (h_pts, h_full) = dim_points_or_full(light_style.layout.size.height);
        if let Some(w) = w_pts {
            frame = frame.width(w.clamp(0.0, 1024.0));
            has_frame = true;
        } else if w_full || light_style.layout.flex_grow > 0.0 {
            frame = frame.max_width(Dimension::Infinity);
            has_frame = true;
        }
        if let Some(h) = h_pts {
            frame = frame.height(h.clamp(0.0, 1024.0));
            has_frame = true;
        } else if h_full {
            frame = frame.max_height(Dimension::Infinity);
            has_frame = true;
        }

        if let (Some(mw), _) = lpa_points_or_full(light_style.layout.min_size.width)
            && mw > 0.0
        {
            frame = frame.min_width(mw.clamp(0.0, 1024.0));
            has_frame = true;
        }
        if let (Some(mh), _) = lpa_points_or_full(light_style.layout.min_size.height)
            && mh > 0.0
        {
            frame = frame.min_height(mh.clamp(0.0, 1024.0));
            has_frame = true;
        }

        let (max_w, max_w_full) = lpa_points_or_full(light_style.layout.max_size.width);
        if let Some(mw) = max_w {
            frame = frame.max_width(Dimension::Points(mw.clamp(0.0, 1024.0)));
            has_frame = true;
        } else if max_w_full {
            frame = frame.max_width(Dimension::Infinity);
            has_frame = true;
        }
        let (max_h, max_h_full) = lpa_points_or_full(light_style.layout.max_size.height);
        if let Some(mh) = max_h {
            frame = frame.max_height(Dimension::Points(mh.clamp(0.0, 1024.0)));
            has_frame = true;
        } else if max_h_full {
            frame = frame.max_height(Dimension::Infinity);
            has_frame = true;
        }

        // Stack hints (`gap-*` -> spacing, `items-*` + `justify-*` -> alignment).
        let gx = lp_points(light_style.layout.gap.width);
        let gy = lp_points(light_style.layout.gap.height);
        if let Some(g) = gx.or(gy).filter(|v| *v > 0.0) {
            out.stack.spacing = Some(g.clamp(0.0, 64.0));
        }

        let horiz_hint = match light_style.layout.align_items.keyword {
            AlignItemsKeyword::Start | AlignItemsKeyword::FlexStart => {
                out.stack.horizontal_alignment = Some(HorizontalAlignment::Leading);
                out.stack.vertical_alignment = Some(VerticalAlignment::Top);
                Some(HorizontalAlignment::Leading)
            }
            AlignItemsKeyword::Center => {
                out.stack.horizontal_alignment = Some(HorizontalAlignment::Center);
                out.stack.vertical_alignment = Some(VerticalAlignment::Center);
                Some(HorizontalAlignment::Center)
            }
            AlignItemsKeyword::End | AlignItemsKeyword::FlexEnd => {
                out.stack.horizontal_alignment = Some(HorizontalAlignment::Trailing);
                out.stack.vertical_alignment = Some(VerticalAlignment::Bottom);
                Some(HorizontalAlignment::Trailing)
            }
            AlignItemsKeyword::Baseline => {
                out.stack.vertical_alignment = Some(VerticalAlignment::FirstTextBaseline);
                None
            }
            _ => None,
        };

        let vert_hint = match light_style.layout.justify_content.keyword {
            AlignContentKeyword::Start | AlignContentKeyword::FlexStart => {
                Some(VerticalAlignment::Top)
            }
            AlignContentKeyword::Center => Some(VerticalAlignment::Center),
            AlignContentKeyword::End | AlignContentKeyword::FlexEnd => {
                Some(VerticalAlignment::Bottom)
            }
            _ => None,
        };

        if horiz_hint.is_some() || vert_hint.is_some() {
            let z = match (
                horiz_hint.unwrap_or(HorizontalAlignment::Center),
                vert_hint.unwrap_or(VerticalAlignment::Center),
            ) {
                (HorizontalAlignment::Leading, VerticalAlignment::Top) => Alignment::TopLeading,
                (HorizontalAlignment::Center, VerticalAlignment::Top) => Alignment::Top,
                (HorizontalAlignment::Trailing, VerticalAlignment::Top) => Alignment::TopTrailing,
                (HorizontalAlignment::Leading, VerticalAlignment::Center) => Alignment::Leading,
                (HorizontalAlignment::Center, VerticalAlignment::Center) => Alignment::Center,
                (HorizontalAlignment::Trailing, VerticalAlignment::Center) => Alignment::Trailing,
                (HorizontalAlignment::Leading, VerticalAlignment::Bottom) => {
                    Alignment::BottomLeading
                }
                (HorizontalAlignment::Center, VerticalAlignment::Bottom) => Alignment::Bottom,
                (HorizontalAlignment::Trailing, VerticalAlignment::Bottom) => {
                    Alignment::BottomTrailing
                }
                _ => Alignment::Center,
            };
            out.stack.z_alignment = Some(z);
        }

        if let Some(fa) = overrides.frame_alignment {
            frame = frame.alignment(fa.into());
            has_frame = true;
        }
        if has_frame {
            style = style.frame(frame);
            has_any_style = true;
        }
    } else if let Some(fa) = overrides.frame_alignment {
        style = style.frame(Frame::new().alignment(fa.into()));
        has_any_style = true;
    }

    // 7. Explicit ActivityKit prop overrides always win cleanly over `class`.
    if let Some(font) = overrides.font {
        // ActivityKit forbids `font` and `size` together; explicit `font` clears `size`.
        style.size = None;
        style = style.font(font.into());
        has_any_style = true;
    }
    if let Some(size) = overrides.size
        && size.is_finite()
    {
        // Explicit `size` clears `font` to satisfy mutual exclusion.
        style.font = None;
        style = style.size(size.clamp(6.0, 96.0));
        has_any_style = true;
    }
    if let Some(weight) = overrides.weight {
        style = style.weight(FontWeight::from(weight));
        has_any_style = true;
    }
    if let Some(design) = overrides.design {
        style.font_family = None;
        style = style.design(design.into());
        has_any_style = true;
    }
    if let Some(ref fam) = overrides.font_family
        && !fam.trim().is_empty()
    {
        style.design = None;
        style = style.font_family(fam.trim());
        has_any_style = true;
    }
    if let Some(mono) = overrides.monospaced_digit {
        style.monospaced_digit = Some(mono);
        has_any_style = true;
    }
    if let Some(ref color_str) = overrides.color {
        match resolve_color(color_str) {
            Some(c) => {
                style = style.color(c);
                has_any_style = true;
            }
            None => {
                let msg = format!("nsh-perform/live-activity: invalid color `{color_str}` ignored");
                log::warn!("{msg}");
                out.warnings.push(msg);
            }
        }
    }
    if let Some(ref bg_str) = overrides.background {
        match resolve_color(bg_str) {
            Some(c) => {
                style = style.background(c);
                has_any_style = true;
            }
            None => {
                let msg =
                    format!("nsh-perform/live-activity: invalid background `{bg_str}` ignored");
                log::warn!("{msg}");
                out.warnings.push(msg);
            }
        }
    }
    if let Some(ref tint_str) = overrides.tint {
        match resolve_color(tint_str) {
            Some(c) => {
                style = style.tint(c);
                has_any_style = true;
            }
            None => {
                let msg = format!("nsh-perform/live-activity: invalid tint `{tint_str}` ignored");
                log::warn!("{msg}");
                out.warnings.push(msg);
            }
        }
    }
    if let Some(r) = overrides.corner_radius
        && r.is_finite()
    {
        style = style.corner_radius(r.clamp(0.0, 64.0));
        has_any_style = true;
    }
    if let Some(o) = overrides.opacity
        && o.is_finite()
    {
        style = style.opacity(o.clamp(0.0, 1.0));
        has_any_style = true;
    }
    if let Some(lines) = overrides.line_limit
        && lines > 0
    {
        style = style.line_limit(lines.min(10));
        has_any_style = true;
    }
    if let Some(scale) = overrides.minimum_scale_factor
        && scale.is_finite()
    {
        style = style.minimum_scale_factor(scale.clamp(0.1, 1.0));
        has_any_style = true;
    }
    if let Some(align) = overrides.text_align {
        style = style.alignment(align.into());
        has_any_style = true;
    }
    if let Some(bs) = overrides.button_style {
        style = style.button_style(bs.into());
        has_any_style = true;
    }
    if let Some(ct) = overrides.content_transition {
        style = style.content_transition(ct.into());
        has_any_style = true;
    }

    if has_any_style {
        out.style = Some(style);
    }
    out
}

/// Helper to bind a static color option into `Bindable<Color>`.
pub fn parse_bindable_color(input: Option<&str>) -> Option<Bindable<Color>> {
    input.and_then(resolve_color).map(Bindable::Literal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailwind_classes_translate_via_nsh_core() {
        let res = translate_style(
            Some(
                "gap-3 px-4 py-2 rounded-xl text-sm font-semibold tabular-nums text-white bg-emerald-500 opacity-90 items-center",
            ),
            &StyleOverrides::default(),
        );
        assert!(res.warnings.is_empty(), "warnings: {:?}", res.warnings);
        assert_eq!(res.stack.spacing, Some(12.0));
        assert_eq!(
            res.stack.vertical_alignment,
            Some(VerticalAlignment::Center)
        );
        let style = res.style.expect("style");
        assert_eq!(style.size, Some(Bindable::Literal(14.0)));
        assert_eq!(style.weight, Some(Bindable::Literal(FontWeight::Semibold)));
        assert_eq!(style.monospaced_digit, Some(true));
        assert_eq!(style.corner_radius, Some(Bindable::Literal(12.0)));
        assert_eq!(style.padding, Some(Padding::Edges([8.0, 16.0, 8.0, 16.0])));
        assert_eq!(
            style.color,
            Some(Bindable::Literal(Color::Hex("#FFFFFF".into())))
        );
        assert!(style.background.is_some());
    }

    #[test]
    fn semantic_theme_tokens_and_dark_variants_produce_adaptive_colors() {
        let res = translate_style(
            Some("text-foreground bg-white dark:bg-zinc-900"),
            &StyleOverrides::default(),
        );
        let style = res.style.expect("style");
        assert!(matches!(
            style.color,
            Some(Bindable::Literal(Color::Adaptive { .. }))
        ));
        assert!(matches!(
            style.background,
            Some(Bindable::Literal(Color::Adaptive { .. }))
        ));
    }

    #[test]
    fn unknown_and_unsupported_classes_warn_without_panicking() {
        let res = translate_style(
            Some("not-a-real-tw-class shadow-lg text-xs"),
            &StyleOverrides::default(),
        );
        assert!(res.warnings.len() >= 2, "warnings: {:?}", res.warnings);
        let style = res.style.expect("style");
        assert_eq!(style.size, Some(Bindable::Literal(12.0)));
    }
}
