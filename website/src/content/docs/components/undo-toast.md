---
title: UndoToast
description: A Telegram-style concentric fully-rounded capsule UndoToast and an app-level UndoToaster, with a circular countdown ring, pause on hover, and strict once-only undo/commit semantics.
group: feedback
order: 30
feature: undo-toast
demo: undo-toast
defaultDevice: mobile
rustExample: |
  use std::time::Duration;
  use nsh_core::prelude::*;
  use nsh_perform::{UndoToastOptions, show_undo_toast, undo_toaster};

  // 1. Mount once at the app root
  pub fn app_shell(content: impl IntoElement) -> impl IntoElement {
      view().flex_1().child(content).child(undo_toaster())
  }

  // 2. Trigger a reversible action from anywhere
  pub fn on_leave_group(rejoin: impl FnOnce() + 'static, finalize: impl FnOnce() + 'static) {
      let _id = show_undo_toast(
          UndoToastOptions::new("You have left this group.")
              .undo_label("Undo")
              .timeout(Duration::from_secs(5))
              .on_undo(rejoin)
              .on_commit(finalize),
      );
  }
---

`UndoToast` / `UndoToaster` are built on `nsh-base`'s `Toast`, `ToastStack`, and `ToastManager`, and default to a **Telegram-style concentric fully-rounded capsule**:

- **Left**: a `24pt` vector ring (`12pt` padding + `24pt` outer corner radius, strictly concentric) wraps the absolutely centered `tabular-nums` whole-second countdown (`5 → 4 → 3 → 2 → 1`), with the arc shrinking smoothly clockwise;
- **Middle**: primary title and optional secondary description;
- **Right**: a plain-text "Undo" action with no fill or border, expressed in the `theme().primary` text color (still a fully accessible `Button` underneath);
- **Freely overridable**: switch to a bottom progress bar, a pill button, or a style with a close button via `class` / `actionClass` / `progressClass` / `progressVariant="bar"` / `closeButton={true}`.

## Lifecycle Contract (Strictly Mutually Exclusive, At Most Once)

Each undo toast ultimately enters only **one** terminal state — it never fires more than once, and never fires both:

1. **Undo (`onUndo`)**: the user clicks "Undo" or `triggerUndoToast(id)` is called → runs `onUndo` once, never runs `onCommit`.
2. **Commit (`onCommit`)**: the countdown reaches zero, the toast is swiped away, the optional close button is clicked, `Escape` is pressed, a new toast with the same `id` replaces the old one, `commitUndoToast(id)` / `flushUndoToasts()` is called, or `<UndoToaster />` unmounts (default `flushOnUnmount={true}`) → runs `onCommit` once, never runs `onUndo`.
3. **Silent cancel (`cancelUndoToast(id)`)**: removes the toast directly, running neither callback.

## Imperative API

| Function | Signature | Description |
| --- | --- | --- |
| `undoToast` | `(options: UndoToastOptions) => string` | Shows an undo toast and returns its `id`. |
| `triggerUndoToast` | `(id: string) => void` | Programmatically triggers that toast's undo logic. |
| `commitUndoToast` | `(id: string) => void` | Immediately commits and closes the specified toast. |
| `cancelUndoToast` | `(id: string) => void` | Silently removes the specified toast (does not fire `onUndo`/`onCommit`). |
| `flushUndoToasts` | `() => void` | Immediately commits and closes every unsettled toast on the current surface. |

## `UndoToastOptions`

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `title` | `string` | Required | Primary message (e.g. `"You have left this group."`). |
| `description` | `string` | `undefined` | Supplementary description under the title. |
| `undoLabel` | `string` | `"Undo"` | Label of the Undo action on the right. |
| `timeout` | `number \| null` | `5000` | Auto-commit countdown (ms); pass `null` to keep the toast open. |
| `id` | `string` | Auto-generated | Stable identifier; pushing the same `id` commits and replaces the old toast first. |
| `showProgress` | `boolean` | `true` | Whether to show the countdown ring (or progress bar). |
| `closeButton` | `boolean` | `false` | Whether to additionally show the close `×` button. |
| `dismissLabel` | `string` | `"Dismiss"` | Screen reader label of the close button. |
| `onUndo` | `() => void` | `undefined` | Runs once on undo. |
| `onCommit` | `() => void` | `undefined` | Runs once on commit. |

## `UndoToaster` Props

| Prop | Type | Default | Description |
| --- | --- | --- | --- |
| `placement` | `Anchor \| null` | `bottomRight` on desktop / `bottomCenter` on mobile | Edge position the stack anchors to. |
| `maxVisible` | `number` | `3` | Maximum number shown at once. |
| `bottomOffset` | `number` | `16` | Extra bottom safe spacing (pt); when the mobile app has a bottom tab bar, `64`–`72` is recommended. |
| `width` | `number \| null` | `360` | Card width on desktop (pt). |
| `progressVariant` | `"ring" \| "bar"` | `"ring"` | Countdown presentation: `"ring"` by default (Telegram-style ring) or `"bar"` (slim bottom strip). |
| `closeOnEscape` | `boolean` | `true` | Whether pressing `Escape` commits and closes the newest toast. |
| `flushOnUnmount` | `boolean` | `true` | Whether to automatically commit all unsettled toasts on unmount. |
| `toastClass` / `actionClass` / `progressClass` / `closeClass` | `string \| null` | `undefined` | Tailwind classes overriding each part (each has a matching `*Style`). |
