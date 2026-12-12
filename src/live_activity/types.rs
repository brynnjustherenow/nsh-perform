//! Public prop enums, event payloads, and metadata types for `nsh-perform/live-activity`.

use activitykit::layout::{
    Alignment, ButtonStyle, ContentMode, ContentTransition, Font, FontDesign, FontWeight,
    HorizontalAlignment, IndicatorKind, SymbolRendering, Transition, VerticalAlignment,
};
use nsh_core::prelude::*;

/// System text style for Live Activity text nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveFont {
    /// Large title text style.
    LargeTitle,
    /// Primary title text style.
    Title,
    /// Secondary title text style.
    Title2,
    /// Tertiary title text style.
    Title3,
    /// Headline text style.
    Headline,
    /// Subheadline text style.
    Subheadline,
    /// Body text style.
    Body,
    /// Callout text style.
    Callout,
    /// Footnote text style.
    Footnote,
    /// Caption text style.
    Caption,
    /// Secondary caption text style.
    Caption2,
}

impl From<LiveFont> for Font {
    fn from(v: LiveFont) -> Self {
        match v {
            LiveFont::LargeTitle => Self::LargeTitle,
            LiveFont::Title => Self::Title,
            LiveFont::Title2 => Self::Title2,
            LiveFont::Title3 => Self::Title3,
            LiveFont::Headline => Self::Headline,
            LiveFont::Subheadline => Self::Subheadline,
            LiveFont::Body => Self::Body,
            LiveFont::Callout => Self::Callout,
            LiveFont::Footnote => Self::Footnote,
            LiveFont::Caption => Self::Caption,
            LiveFont::Caption2 => Self::Caption2,
        }
    }
}

/// Font weight for Live Activity text and symbol nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveFontWeight {
    /// Ultra-light (100).
    UltraLight,
    /// Thin (200).
    Thin,
    /// Light (300).
    Light,
    /// Regular (400).
    Regular,
    /// Medium (500).
    Medium,
    /// Semibold (600).
    Semibold,
    /// Bold (700).
    Bold,
    /// Heavy (800).
    Heavy,
    /// Black (900).
    Black,
}

impl From<LiveFontWeight> for FontWeight {
    fn from(v: LiveFontWeight) -> Self {
        match v {
            LiveFontWeight::UltraLight => Self::UltraLight,
            LiveFontWeight::Thin => Self::Thin,
            LiveFontWeight::Light => Self::Light,
            LiveFontWeight::Regular => Self::Regular,
            LiveFontWeight::Medium => Self::Medium,
            LiveFontWeight::Semibold => Self::Semibold,
            LiveFontWeight::Bold => Self::Bold,
            LiveFontWeight::Heavy => Self::Heavy,
            LiveFontWeight::Black => Self::Black,
        }
    }
}

/// System font design for Live Activity text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveFontDesign {
    /// Default SF Pro design.
    Default,
    /// SF Rounded design.
    Rounded,
    /// New York serif design.
    Serif,
    /// SF Mono monospaced design.
    Monospaced,
}

impl From<LiveFontDesign> for FontDesign {
    fn from(v: LiveFontDesign) -> Self {
        match v {
            LiveFontDesign::Default => Self::Default,
            LiveFontDesign::Rounded => Self::Rounded,
            LiveFontDesign::Serif => Self::Serif,
            LiveFontDesign::Monospaced => Self::Monospaced,
        }
    }
}

/// How text or symbol values animate when updated in a Live Activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveContentTransition {
    /// Digits roll upward as numbers increase.
    NumericText,
    /// Digits roll downward as numbers decrease.
    NumericTextDown,
    /// Cross-fade opacity transition.
    Opacity,
    /// Interpolate glyphs between values.
    Interpolate,
    /// Replace immediately without animation.
    Identity,
}

impl From<LiveContentTransition> for ContentTransition {
    fn from(v: LiveContentTransition) -> Self {
        match v {
            LiveContentTransition::NumericText => Self::NumericText,
            LiveContentTransition::NumericTextDown => Self::NumericTextDown,
            LiveContentTransition::Opacity => Self::Opacity,
            LiveContentTransition::Interpolate => Self::Interpolate,
            LiveContentTransition::Identity => Self::Identity,
        }
    }
}

/// SwiftUI button presentation style inside Lock Screen / Expanded Dynamic Island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveButtonStyle {
    /// Platform automatic button chrome.
    Automatic,
    /// Tinted translucent pill button.
    Bordered,
    /// Solid prominent accent button.
    BorderedProminent,
    /// Unstyled plain tappable region.
    Plain,
}

impl From<LiveButtonStyle> for ButtonStyle {
    fn from(v: LiveButtonStyle) -> Self {
        match v {
            LiveButtonStyle::Automatic => Self::Automatic,
            LiveButtonStyle::Bordered => Self::Bordered,
            LiveButtonStyle::BorderedProminent => Self::BorderedProminent,
            LiveButtonStyle::Plain => Self::Plain,
        }
    }
}

/// Enter/exit transition when a conditional node (`when`/`unless`) appears or disappears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveTransition {
    /// Fade opacity.
    Opacity,
    /// Slide in from leading edge and out to trailing edge.
    Slide,
    /// Move from/to the top edge.
    MoveTop,
    /// Move from/to the bottom edge.
    MoveBottom,
    /// Move from/to the leading edge.
    MoveLeading,
    /// Move from/to the trailing edge.
    MoveTrailing,
    /// Push from the top edge.
    PushTop,
    /// Push from the bottom edge.
    PushBottom,
    /// Push from the leading edge.
    PushLeading,
    /// Push from the trailing edge.
    PushTrailing,
}

impl From<LiveTransition> for Transition {
    fn from(v: LiveTransition) -> Self {
        match v {
            LiveTransition::Opacity => Self::Opacity,
            LiveTransition::Slide => Self::Slide,
            LiveTransition::MoveTop => Self::MoveTop,
            LiveTransition::MoveBottom => Self::MoveBottom,
            LiveTransition::MoveLeading => Self::MoveLeading,
            LiveTransition::MoveTrailing => Self::MoveTrailing,
            LiveTransition::PushTop => Self::PushTop,
            LiveTransition::PushBottom => Self::PushBottom,
            LiveTransition::PushLeading => Self::PushLeading,
            LiveTransition::PushTrailing => Self::PushTrailing,
        }
    }
}

/// SF Symbol rendering mode on iOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveSymbolRendering {
    /// Single-color monochrome glyph.
    Monochrome,
    /// Hierarchical opacity layers.
    Hierarchical,
    /// Palette coloring.
    Palette,
    /// Full multicolor SF Symbol.
    Multicolor,
}

impl From<LiveSymbolRendering> for SymbolRendering {
    fn from(v: LiveSymbolRendering) -> Self {
        match v {
            LiveSymbolRendering::Monochrome => Self::Monochrome,
            LiveSymbolRendering::Hierarchical => Self::Hierarchical,
            LiveSymbolRendering::Palette => Self::Palette,
            LiveSymbolRendering::Multicolor => Self::Multicolor,
        }
    }
}

/// Image scaling mode when `resizable` is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveContentMode {
    /// Aspect-fit inside the frame.
    Fit,
    /// Aspect-fill the frame.
    Fill,
}

impl From<LiveContentMode> for ContentMode {
    fn from(v: LiveContentMode) -> Self {
        match v {
            LiveContentMode::Fit => Self::Fit,
            LiveContentMode::Fill => Self::Fill,
        }
    }
}

/// Shape of a `Progress` or `Gauge` indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PropEnum)]
pub enum LiveIndicatorKind {
    /// Horizontal bar indicator (default).
    #[default]
    Linear,
    /// Circular ring indicator.
    Circular,
}

impl From<LiveIndicatorKind> for IndicatorKind {
    fn from(v: LiveIndicatorKind) -> Self {
        match v {
            LiveIndicatorKind::Linear => Self::Linear,
            LiveIndicatorKind::Circular => Self::Circular,
        }
    }
}

/// Horizontal alignment for `Col` (`vstack`) and multi-line text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveHorizontalAlignment {
    /// Leading edge (left in LTR).
    Leading,
    /// Horizontally centered.
    Center,
    /// Trailing edge (right in LTR).
    Trailing,
}

impl From<LiveHorizontalAlignment> for HorizontalAlignment {
    fn from(v: LiveHorizontalAlignment) -> Self {
        match v {
            LiveHorizontalAlignment::Leading => Self::Leading,
            LiveHorizontalAlignment::Center => Self::Center,
            LiveHorizontalAlignment::Trailing => Self::Trailing,
        }
    }
}

/// Vertical alignment for `Row` (`hstack`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveVerticalAlignment {
    /// Top edge.
    Top,
    /// Vertically centered.
    Center,
    /// Bottom edge.
    Bottom,
    /// First text baseline.
    FirstTextBaseline,
}

impl From<LiveVerticalAlignment> for VerticalAlignment {
    fn from(v: LiveVerticalAlignment) -> Self {
        match v {
            LiveVerticalAlignment::Top => Self::Top,
            LiveVerticalAlignment::Center => Self::Center,
            LiveVerticalAlignment::Bottom => Self::Bottom,
            LiveVerticalAlignment::FirstTextBaseline => Self::FirstTextBaseline,
        }
    }
}

/// Two-dimensional alignment for `ZStack` and `Frame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum LiveAlignment {
    /// Centered in both axes.
    Center,
    /// Leading center.
    Leading,
    /// Trailing center.
    Trailing,
    /// Top center.
    Top,
    /// Bottom center.
    Bottom,
    /// Top-leading corner.
    TopLeading,
    /// Top-trailing corner.
    TopTrailing,
    /// Bottom-leading corner.
    BottomLeading,
    /// Bottom-trailing corner.
    BottomTrailing,
}

impl From<LiveAlignment> for Alignment {
    fn from(v: LiveAlignment) -> Self {
        match v {
            LiveAlignment::Center => Self::Center,
            LiveAlignment::Leading => Self::Leading,
            LiveAlignment::Trailing => Self::Trailing,
            LiveAlignment::Top => Self::Top,
            LiveAlignment::Bottom => Self::Bottom,
            LiveAlignment::TopLeading => Self::TopLeading,
            LiveAlignment::TopTrailing => Self::TopTrailing,
            LiveAlignment::BottomLeading => Self::BottomLeading,
            LiveAlignment::BottomTrailing => Self::BottomTrailing,
        }
    }
}

/// When the platform dismisses an ended Live Activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PropEnum)]
pub enum LiveEndPolicy {
    /// Leave dismissal timing to the OS (up to 4 hours on iOS Lock Screen).
    #[default]
    Default,
    /// Remove the Live Activity immediately on end.
    Immediate,
}

/// Behavior when native Live Activity promotion is unavailable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PropEnum)]
pub enum LiveFallback {
    /// Show in the platform's ordinary presentation (e.g. ongoing Android notification).
    #[default]
    Notification,
    /// Fail with `UNSUPPORTED_FEATURE` instead of falling back.
    None,
}

/// Permission kind for `requestLiveActivityPermissions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PropEnum)]
pub enum LivePermissionKind {
    /// Live Activities permission on iOS.
    #[default]
    LiveActivities,
    /// Notification posting permission on Android.
    Notifications,
    /// Live Update promotion permission on Android 16+.
    Promotion,
}

/// Active presentation mode displayed in [`LiveActivityPreview`](super::preview::LiveActivityPreview).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PropEnum)]
pub enum LivePresentationMode {
    /// Compact Dynamic Island pill (leading + trailing).
    #[default]
    Compact,
    /// Minimal circular Dynamic Island badge.
    Minimal,
    /// Expanded Dynamic Island sheet (leading, trailing, center, bottom).
    Expanded,
    /// Lock Screen / notification banner card.
    LockScreen,
}

/// Lifecycle state reported for a Live Activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PropEnum)]
pub enum LiveActivityPhase {
    /// Not started yet.
    #[default]
    Idle,
    /// Scheduled and waiting to start.
    Pending,
    /// Currently active on screen.
    Active,
    /// Active, past its `staleAt` timestamp.
    Stale,
    /// Ended (may still remain visible until dismissal).
    Ended,
    /// Dismissed from screen.
    Dismissed,
    /// Unsupported on the current platform without simulator mode.
    Unsupported,
    /// Failed with a contract or native error.
    Error,
}

/// Lifecycle state change event for a Live Activity.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LiveActivityStateEvent {
    /// Application activity key (e.g. `"recording:1"`).
    pub activity_key: SharedString,
    /// Opaque backend activity handle, if started.
    pub activity_id: Option<SharedString>,
    /// Current lifecycle phase.
    pub state: LiveActivityPhase,
    /// Latest committed revision number.
    pub revision: u64,
}

/// Interactive button or toggle event originating from Dynamic Island / Lock Screen / Android notification.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LiveActivityActionEvent {
    /// Application activity key.
    pub activity_key: SharedString,
    /// Opaque backend activity handle.
    pub activity_id: SharedString,
    /// Action identifier of the pressed `Button` or `Toggle`.
    pub action_id: SharedString,
    /// Requested switch state for `Toggle` actions; `None` for `Button` presses.
    pub on: Option<bool>,
}

/// Error or diagnostic event emitted when compilation or backend calls fail.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LiveActivityErrorEvent {
    /// Application activity key.
    pub activity_key: SharedString,
    /// Stable error code (`"UNSUPPORTED_PLATFORM"`, `"INVALID_INPUT"`, `"COMPILE_ERROR"`, etc.).
    pub code: SharedString,
    /// Human-readable description of the failure.
    pub message: SharedString,
}

/// Push token reported by iOS ActivityKit for remote APNs updates.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LivePushTokenEvent {
    /// Application activity key, when known.
    pub activity_key: Option<SharedString>,
    /// Backend activity handle, when scoped to a single activity.
    pub activity_id: Option<SharedString>,
    /// Hex-encoded APNs push token.
    pub token: SharedString,
    /// Whether this is an app-level push-to-start token rather than an activity update token.
    pub push_to_start: bool,
}

/// Backend capabilities snapshot returned by `liveActivityCapabilities()`.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LiveCapabilitiesInfo {
    /// Active platform name (`"ios"`, `"android"`, `"simulator"`, etc.).
    pub platform: SharedString,
    /// Active backend name (`"activityKit"`, `"androidNotification"`, `"simulator"`, `"unsupported"`).
    pub backend: SharedString,
    /// Whether layout-based Live Activities are supported.
    pub supported: bool,
    /// Whether interactive buttons/toggles are supported.
    pub actions: bool,
    /// Whether push tokens are supported.
    pub push: bool,
    /// Maximum serialized payload size in bytes.
    pub max_payload_bytes: u32,
}

/// OS permission status snapshot returned by `liveActivityPermissions()`.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LivePermissionsInfo {
    /// Notification permission state (`"granted"`, `"denied"`, `"notDetermined"`, `"notApplicable"`).
    pub notifications: SharedString,
    /// Live Activities permission state.
    pub live_activities: SharedString,
    /// Android Live Update promotion permission state.
    pub promotion: SharedString,
    /// iOS frequent updates permission state.
    pub frequent_pushes: SharedString,
}

/// Summary of an active or tracked Live Activity returned by `listLiveActivities()`.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct LiveActivitySummary {
    /// Opaque backend activity handle.
    pub id: SharedString,
    /// Application activity key.
    pub activity_key: SharedString,
    /// Current lifecycle phase.
    pub state: LiveActivityPhase,
    /// Latest committed revision number.
    pub revision: u64,
    /// Backend reporting this activity.
    pub backend: SharedString,
}

/// Android notification lock-screen visibility option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PropEnum)]
pub enum LiveAndroidVisibility {
    /// Hide sensitive content on a secure lock screen (default).
    #[default]
    Private,
    /// Show the full notification on a locked screen.
    Public,
    /// Hide the notification completely on a locked screen.
    Secret,
}
