//! Undo Toast: reversible-action notifications built on `nsh-base`'s `Toast`,
//! `ToastStack`, and `ToastManager`.
//!
//! By default, each toast uses a Telegram-inspired capsule layout:
//! - Left: a circular countdown ring wrapping the remaining whole seconds (`5`,
//!   `4`, `3`, `2`, `1`) that unwinds smoothly clockwise and pauses on hover /
//!   touch.
//! - Middle: primary message and optional secondary description.
//! - Right: a borderless accent-colored text Undo action (`theme().primary`),
//!   with optional `actionClass` / `actionStyle` override and optional close
//!   button (`closeButton: true`).
//!
//! Each undo toast has an exactly-once mutually exclusive lifecycle:
//!
//! - Pressing **Undo** (or calling [`trigger_undo_toast`]) runs `on_undo` once
//!   and never runs `on_commit`.
//! - Letting the countdown expire, dismissing via swipe/close/Escape, calling
//!   [`commit_undo_toast`], replacing the toast with the same `id`, or
//!   unmounting [`UndoToaster`] (with `flush_on_unmount = true`, the default)
//!   runs `on_commit` once and never runs `on_undo`.
//! - Calling [`cancel_undo_toast`] dismisses the toast silently without
//!   invoking either callback.

mod state;
mod tsx;
mod view;

pub use state::{
    DEFAULT_UNDO_TIMEOUT, DEFAULT_UNDO_TIMEOUT_MS, UndoOutcome, UndoProgressVariant,
    UndoToastOptions,
};
pub use tsx::UndoToasts;
pub use view::{
    UndoToast, UndoToastElement, UndoToastEvent, UndoToastProps, UndoToaster, UndoToasterElement,
    UndoToasterProps, cancel_undo_toast, commit_undo_toast, flush_undo_toasts, show_undo_toast,
    trigger_undo_toast, undo_toast, undo_toaster,
};
