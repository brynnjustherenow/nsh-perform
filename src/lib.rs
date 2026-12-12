//! Personal-project supplement to [`nsh-base`](https://github.com/longbridge/nsh)
//! for [Native Shell](https://nsh.dev) apps, usable from both Rust and TSX
//! (`nsh add github:brynnjustherenow/nsh-perform`):
//!
//! - [`Spinner`] and [`SpinnerOverlay`] (feature `spinner`, on by default):
//!   vector circular loading indicator with native UI-thread rotation,
//!   reduced-motion fallback, TUI braille frames, and a content-block loading
//!   overlay wrapper.
//! - [`UndoToast`], [`UndoToaster`], [`UndoToastOptions`], and imperative
//!   helpers [`show_undo_toast`], [`commit_undo_toast`], [`cancel_undo_toast`],
//!   and [`flush_undo_toasts`] (feature `undo-toast`, on by default):
//!   Telegram-style concentric capsule with a circular countdown ring +
//!   borderless accent Undo text action, optional bottom progress bar and
//!   close button, pause-on-hover/touch, and guaranteed exactly-once mutually
//!   exclusive `on_undo` / `on_commit` settlement.
//! - [`GroupCard`] and [`GroupCardRow`] (feature `group-card`, on by default):
//!   iOS/macOS-style grouped list container that automatically inserts hairline
//!   dividers between adjacent rows (no manual `isLast` prop needed) with
//!   optional section title, footer hint, inset dividers, and standard
//!   interactive/selectable rows.
//! - [`live_activity`] (feature `live-activity`, opt-in): declarative Dynamic
//!   Island, Lock Screen, and Android Live Update components (`LiveLockScreen`,
//!   `LiveIsland`, `LiveRow`, `LiveText`, `LiveSymbol`, `LiveProgress`,
//!   `LiveButton`, `LiveToggle`, `LiveActivityHost`, `LiveActivityPreview`,
//!   `startLiveActivity`) backed by `activitykit` / `liveactivity` plus a
//!   built-in interactive simulator backend for Web (`wasm32`) and Desktop.
//!
//! All components ship with clean theme-token defaults (`nsh_base::theme()`)
//! and allow callers to override root and part styles through `class`, `style`,
//! and part props.

#[cfg(feature = "spinner")]
pub mod spinner;

#[cfg(feature = "undo-toast")]
pub mod undo_toast;

#[cfg(feature = "group-card")]
pub mod group_card;

#[cfg(feature = "live-activity")]
pub mod live_activity;

#[cfg(feature = "spinner")]
pub use spinner::{
    Spinner, SpinnerElement, SpinnerOverlay, SpinnerOverlayElement, SpinnerOverlayProps,
    SpinnerProps, SpinnerTone, spinner, spinner_overlay,
};

#[cfg(feature = "undo-toast")]
pub use undo_toast::{
    DEFAULT_UNDO_TIMEOUT, DEFAULT_UNDO_TIMEOUT_MS, UndoOutcome, UndoProgressVariant, UndoToast,
    UndoToastElement, UndoToastEvent, UndoToastOptions, UndoToastProps, UndoToaster,
    UndoToasterElement, UndoToasterProps, cancel_undo_toast, commit_undo_toast, flush_undo_toasts,
    show_undo_toast, trigger_undo_toast, undo_toast, undo_toaster,
};

#[cfg(feature = "group-card")]
pub use group_card::{
    GroupCard, GroupCardElement, GroupCardProps, GroupCardRow, GroupCardRowElement,
    GroupCardRowEvent, GroupCardRowProps, group_card, group_card_row,
};

#[cfg(feature = "live-activity")]
pub use live_activity::{
    JsLiveActivityHandle, LiveActivity, LiveActivityActionEvent, LiveActivityElement,
    LiveActivityErrorEvent, LiveActivityEvent, LiveActivityHandle, LiveActivityHost,
    LiveActivityHostElement, LiveActivityHostProps, LiveActivityModule, LiveActivityPhase,
    LiveActivityPreview, LiveActivityPreviewElement, LiveActivityPreviewProps, LiveActivityProps,
    LiveActivityStartOptions, LiveActivityStateEvent, LiveActivitySummary, LiveAlignment,
    LiveAndroidVisibility, LiveButton, LiveButtonElement, LiveButtonEvent, LiveButtonProps,
    LiveButtonStyle, LiveCapabilitiesInfo, LiveCol, LiveColElement, LiveColProps,
    LiveCompactLeading, LiveCompactLeadingElement, LiveCompactTrailing, LiveCompactTrailingElement,
    LiveContentMode, LiveContentTransition, LiveDivider, LiveDividerElement, LiveDividerProps,
    LiveEndPolicy, LiveExpandedBottom, LiveExpandedBottomElement, LiveExpandedCenter,
    LiveExpandedCenterElement, LiveExpandedLeading, LiveExpandedLeadingElement,
    LiveExpandedTrailing, LiveExpandedTrailingElement, LiveFallback, LiveFont, LiveFontDesign,
    LiveFontWeight, LiveGauge, LiveGaugeElement, LiveGaugeProps, LiveHorizontalAlignment,
    LiveImage, LiveImageElement, LiveImageProps, LiveIndicatorKind, LiveIsland, LiveIslandElement,
    LiveIslandProps, LiveLink, LiveLinkElement, LiveLinkProps, LiveLockScreen,
    LiveLockScreenElement, LiveMinimal, LiveMinimalElement, LivePath, LivePathElement,
    LivePathProps, LivePermissionKind, LivePermissionsInfo, LivePresentationMode, LiveProgress,
    LiveProgressElement, LiveProgressProps, LivePushTokenEvent, LiveRow, LiveRowElement,
    LiveRowProps, LiveSmall, LiveSmallElement, LiveSpacer, LiveSpacerElement, LiveSpacerProps,
    LiveSymbol, LiveSymbolElement, LiveSymbolProps, LiveSymbolRendering, LiveText, LiveTextElement,
    LiveTextProps, LiveTimer, LiveTimerElement, LiveTimerProps, LiveToggle, LiveToggleChangeEvent,
    LiveToggleElement, LiveToggleEvent, LiveToggleProps, LiveTransition, LiveVerticalAlignment,
    LiveZStack, LiveZStackElement, LiveZStackProps, RegionProps, live_activity, live_activity_host,
    live_activity_preview, live_button, live_col, live_compact_leading, live_compact_trailing,
    live_divider, live_expanded_bottom, live_expanded_center, live_expanded_leading,
    live_expanded_trailing, live_gauge, live_image, live_island, live_link, live_lock_screen,
    live_minimal, live_path, live_progress, live_row, live_small, live_spacer, live_symbol,
    live_text, live_timer, live_toggle, live_z_stack, start_live_activity,
};

use nsh_core::prelude::*;

/// Registers the `nsh-perform` module for TSX apps (`nsh add`).
///
/// The `#[native_module]` macro also generates `pub fn registry() -> Registry`
/// at the crate root.
#[native_module("nsh-perform")]
fn native(registry: &mut Registry) {
    #[cfg(feature = "spinner")]
    registry.register::<Spinner>().register::<SpinnerOverlay>();

    #[cfg(feature = "undo-toast")]
    registry
        .register::<UndoToast>()
        .register::<UndoToaster>()
        .module::<undo_toast::UndoToasts>();

    #[cfg(feature = "group-card")]
    registry.register::<GroupCard>().register::<GroupCardRow>();

    #[cfg(feature = "live-activity")]
    registry
        .register::<LiveActivityHost>()
        .register::<LiveActivityPreview>()
        .register::<LiveActivity>()
        .register::<LiveLockScreen>()
        .register::<LiveIsland>()
        .register::<LiveCompactLeading>()
        .register::<LiveCompactTrailing>()
        .register::<LiveMinimal>()
        .register::<LiveExpandedLeading>()
        .register::<LiveExpandedTrailing>()
        .register::<LiveExpandedCenter>()
        .register::<LiveExpandedBottom>()
        .register::<LiveSmall>()
        .register::<LiveRow>()
        .register::<LiveCol>()
        .register::<LiveZStack>()
        .register::<LiveSpacer>()
        .register::<LiveDivider>()
        .register::<LiveText>()
        .register::<LiveSymbol>()
        .register::<LiveImage>()
        .register::<LivePath>()
        .register::<LiveProgress>()
        .register::<LiveGauge>()
        .register::<LiveTimer>()
        .register::<LiveButton>()
        .register::<LiveToggle>()
        .register::<LiveLink>()
        .class::<JsLiveActivityHandle>()
        .module::<LiveActivityModule>();
}
