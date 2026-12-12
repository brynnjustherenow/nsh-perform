//! Flat TSX module (`undoToast`, `triggerUndoToast`, `commitUndoToast`,
//! `cancelUndoToast`, `flushUndoToasts`) and `JsValue` binding for
//! [`UndoToastOptions`].

use std::time::Duration;

use nsh_core::element::{Arg, JsHost, JsIn, JsKind, JsOwned, JsValue, PropError, TsTypes};
use nsh_core::prelude::*;

use super::state::{DEFAULT_UNDO_TIMEOUT_MS, UndoToastOptions};
use super::view::{
    cancel_undo_toast, commit_undo_toast, flush_undo_toasts, show_undo_toast, trigger_undo_toast,
};

/// Monotonic id counter for synchronous TSX `undoToast(...)` calls (which run
/// outside the reactive graph before dispatching to the core task).
fn next_js_id() -> SharedString {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    SharedString::from(format!("undo-toast-js-{n}"))
}

fn field<T: JsValue>(value: JsIn<'_>, key: &str) -> Result<Option<T>, PropError> {
    let owned = value.field(key)?;
    let v = owned.get();
    if v.is_nullish() {
        return Ok(None);
    }
    T::from_js(v)
        .map(Some)
        .map_err(|e| PropError(format!("`{key}`: {e}")))
}

impl JsValue for UndoToastOptions {
    fn ts_type(types: &mut TsTypes) -> String {
        types.declare("UndoToastOptions", |types| {
            let cb = <Callback<()> as Arg>::ts_type(types);
            format!(
                "/** Options for `undoToast`. */\nexport interface UndoToastOptions {{\n  \
                 /** Primary message describing the reversible action (e.g. \"Item deleted\"). */\n  \
                 title: string;\n  \
                 /** Secondary detail shown under the title. */\n  \
                 description?: string;\n  \
                 /** Label of the Undo action (default \"Undo\"). */\n  \
                 undoLabel?: string;\n  \
                 /** Accessible label of the optional close button (default \"Dismiss\"). */\n  \
                 dismissLabel?: string;\n  \
                 /** Whether to show an explicit close button alongside Undo (default `false`). */\n  \
                 closeButton?: boolean;\n  \
                 /** Whether to show the countdown indicator (default `true`). */\n  \
                 showProgress?: boolean;\n  \
                 /** Milliseconds before auto-commit (default `DEFAULT_UNDO_TIMEOUT_MS`, 5000); `null` stays until undone or dismissed. */\n  \
                 timeout?: number | null;\n  \
                 /** Stable identifier: pushing an active id commits and replaces the previous toast. */\n  \
                 id?: string;\n  \
                 /** Called once if the user activates Undo. Never called if `onCommit` ran. */\n  \
                 onUndo?: {cb};\n  \
                 /** Called once when the undo window ends without Undo (timeout, dismiss, replacement, or unmount flush). */\n  \
                 onCommit?: {cb};\n}}"
            )
        })
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        if value.kind() != JsKind::Object {
            return Err(value.expected("an undo toast options object: { title, .. }"));
        }
        let title: String =
            field(value, "title")?.ok_or_else(|| PropError("`title` is required".into()))?;
        let mut opts = UndoToastOptions::new(title);

        if let Some(description) = field::<String>(value, "description")? {
            opts = opts.description(description);
        }
        if let Some(undo_label) = field::<String>(value, "undoLabel")? {
            opts = opts.undo_label(undo_label);
        }
        if let Some(dismiss_label) = field::<String>(value, "dismissLabel")? {
            opts = opts.dismiss_label(dismiss_label);
        }
        if let Some(close_button) = field::<bool>(value, "closeButton")? {
            opts = opts.close_button(close_button);
        }
        if let Some(show_progress) = field::<bool>(value, "showProgress")? {
            opts = opts.show_progress(show_progress);
        }

        let timeout = value.field("timeout")?;
        let timeout = timeout.get();
        match timeout.kind() {
            JsKind::Undefined => {}
            JsKind::Null => opts = opts.persistent(),
            _ => {
                let ms = timeout
                    .as_number()
                    .ok_or_else(|| timeout.expected("milliseconds or null"))?;
                if ms.is_infinite() && ms.is_sign_positive() {
                    opts = opts.persistent();
                } else if ms.is_finite() && ms >= 0.0 {
                    opts = opts.timeout(Duration::from_secs_f64(ms / 1000.0));
                } else {
                    return Err(PropError(
                        "`timeout`: expected a non-negative number, Infinity, or null".into(),
                    ));
                }
            }
        }

        if let Some(id) = field::<SharedString>(value, "id")? {
            opts = opts.id(id);
        }

        let on_undo = value.field("onUndo")?;
        let on_undo = on_undo.get();
        if !on_undo.is_nullish() {
            let cb: Callback<()> = <Callback<()> as Arg>::from_js(on_undo)
                .map_err(|e| PropError(format!("`onUndo`: {e}")))?;
            opts = opts.on_undo(move || cb.post(()));
        }

        let on_commit = value.field("onCommit")?;
        let on_commit = on_commit.get();
        if !on_commit.is_nullish() {
            let cb: Callback<()> = <Callback<()> as Arg>::from_js(on_commit)
                .map_err(|e| PropError(format!("`onCommit`: {e}")))?;
            opts = opts.on_commit(move || cb.post(()));
        }

        Ok(opts)
    }

    fn to_js<'a>(&self, _host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        Err(PropError("UndoToastOptions is an input-only object".into()))
    }
}

/// Imperative undo toast functions exported flat from `nsh-perform`:
/// `import { undoToast, triggerUndoToast, commitUndoToast, cancelUndoToast, flushUndoToasts } from "nsh-perform"`.
#[module]
pub struct UndoToasts;

#[module(flat)]
impl UndoToasts {
    /// Default auto-commit timeout in milliseconds (`5000`).
    pub const DEFAULT_UNDO_TIMEOUT_MS: u32 = DEFAULT_UNDO_TIMEOUT_MS;

    /// Shows an undo toast in the surface's `UndoToaster` and returns its id.
    ///
    /// Either `onUndo` or `onCommit` is guaranteed to run at most once and
    /// never both.
    pub fn undo_toast(options: UndoToastOptions, cx: CallCx) -> SharedString {
        let id = options.id.clone().unwrap_or_else(next_js_id);
        let options = options.id(id.clone());
        cx.start(async move {
            show_undo_toast(options);
        });
        id
    }

    /// Programmatically triggers Undo for toast `id` (runs `onUndo` once and
    /// dismisses the toast).
    pub fn trigger_undo_toast(id: SharedString, cx: CallCx) {
        cx.start(async move {
            trigger_undo_toast(&id);
        });
    }

    /// Immediately commits toast `id` (runs `onCommit` once and dismisses the
    /// toast).
    pub fn commit_undo_toast(id: SharedString, cx: CallCx) {
        cx.start(async move {
            commit_undo_toast(&id);
        });
    }

    /// Silently dismisses toast `id` without invoking `onUndo` or `onCommit`.
    pub fn cancel_undo_toast(id: SharedString, cx: CallCx) {
        cx.start(async move {
            cancel_undo_toast(&id);
        });
    }

    /// Immediately commits and dismisses all pending undo toasts on the surface.
    pub fn flush_undo_toasts(cx: CallCx) {
        cx.start(async move {
            flush_undo_toasts();
        });
    }
}
