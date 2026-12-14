//! Declarative Dynamic Island & Live Activity module (`feature = "live-activity"`).
//!
//! Write Live Activities using reactive NSH components and Tailwind classes,
//! translated automatically into `activitykit` v2 layouts (`Layout`,
//! deduplicated `styles`, and lifted `values` bindings) and dispatched through
//! [`liveactivity`](https://crates.io/crates/liveactivity) on iOS (ActivityKit)
//! and Android (Live Updates), or the built-in interactive [`SimulatorBackend`]
//! on Web (`wasm32`) and Desktop previews.
//!
//! ## Detached authoring (recommended — never mounted on a `<Page>`)
//!
//! Mount [`LiveActivityHost`] (or [`LiveActivityPreview`]) once at your app
//! root, then start Live Activities from anywhere (stores, audio/download
//! services, event handlers) by passing a reactive render function:
//!
//! ```tsx
//! import {
//!   LiveActivityHost,
//!   startLiveActivity,
//!   LiveLockScreen,
//!   LiveIsland,
//!   LiveCompactLeading,
//!   LiveCompactTrailing,
//!   LiveRow,
//!   LiveText,
//!   LiveSymbol,
//! } from "nsh-perform";
//! ```

pub mod bridge;
pub mod components;
pub mod ir;
pub mod preview;
pub mod simulator;
pub mod style;
pub mod tsx;
pub mod types;

pub use bridge::{
    LiveActivityHandle, LiveActivityStartOptions, capabilities, end_live_activity,
    end_shown_activities, inspect_json, is_simulator_active, list_activities,
    open_promotion_settings, permissions, request_permissions, set_simulator_mode,
    start_live_activity, sync_events, write_image,
};
pub use components::{
    LiveActivity, LiveActivityElement, LiveActivityEvent, LiveActivityHost,
    LiveActivityHostElement, LiveActivityHostProps, LiveActivityProps, LiveButton,
    LiveButtonElement, LiveButtonEvent, LiveButtonProps, LiveCol, LiveColElement, LiveColProps,
    LiveCompactLeading, LiveCompactLeadingElement, LiveCompactTrailing, LiveCompactTrailingElement,
    LiveDivider, LiveDividerElement, LiveDividerProps, LiveExpandedBottom,
    LiveExpandedBottomElement, LiveExpandedCenter, LiveExpandedCenterElement, LiveExpandedLeading,
    LiveExpandedLeadingElement, LiveExpandedTrailing, LiveExpandedTrailingElement, LiveGauge,
    LiveGaugeElement, LiveGaugeProps, LiveImage, LiveImageElement, LiveImageProps, LiveIsland,
    LiveIslandElement, LiveIslandProps, LiveLink, LiveLinkElement, LiveLinkProps, LiveLockScreen,
    LiveLockScreenElement, LiveMinimal, LiveMinimalElement, LivePath, LivePathElement,
    LivePathProps, LiveProgress, LiveProgressElement, LiveProgressProps, LiveRow, LiveRowElement,
    LiveRowProps, LiveSmall, LiveSmallElement, LiveSpacer, LiveSpacerElement, LiveSpacerProps,
    LiveSymbol, LiveSymbolElement, LiveSymbolProps, LiveText, LiveTextElement, LiveTextProps,
    LiveTimer, LiveTimerElement, LiveTimerProps, LiveToggle, LiveToggleChangeEvent,
    LiveToggleElement, LiveToggleEvent, LiveToggleProps, LiveZStack, LiveZStackElement,
    LiveZStackProps, RegionProps, live_activity, live_activity_host, live_button, live_col,
    live_compact_leading, live_compact_trailing, live_divider, live_expanded_bottom,
    live_expanded_center, live_expanded_leading, live_expanded_trailing, live_gauge, live_image,
    live_island, live_link, live_lock_screen, live_minimal, live_path, live_progress, live_row,
    live_small, live_spacer, live_symbol, live_text, live_timer, live_toggle, live_z_stack,
};
pub use preview::{
    LiveActivityPreview, LiveActivityPreviewElement, LiveActivityPreviewProps,
    live_activity_preview,
};
pub use simulator::{SimulatedActivity, SimulatorBackend, SimulatorEvent, shared_simulator};
pub use style::{StackHints, StyleOverrides, TranslatedStyle, resolve_color, translate_style};
pub use tsx::{JsLiveActivityHandle, LiveActivityModule};
pub use types::{
    LiveActivityActionEvent, LiveActivityErrorEvent, LiveActivityPhase, LiveActivityStateEvent,
    LiveActivitySummary, LiveAlignment, LiveAndroidVisibility, LiveButtonStyle,
    LiveCapabilitiesInfo, LiveContentMode, LiveContentTransition, LiveEndPolicy, LiveFallback,
    LiveFont, LiveFontDesign, LiveFontWeight, LiveHorizontalAlignment, LiveIndicatorKind,
    LivePermissionKind, LivePermissionsInfo, LivePresentationMode, LivePushTokenEvent,
    LiveSymbolRendering, LiveTransition, LiveVerticalAlignment,
};
