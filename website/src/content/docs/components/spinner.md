---
title: Spinner
description: A circular loading indicator drawn on Canvas and rotated on the native UI thread, with semantic theme colors, accessibility semantics, Reduce Motion, and terminal braille frames.
group: feedback
order: 10
feature: spinner
demo: spinner
defaultDevice: desktop
rustExample: |
  use nsh_core::prelude::*;
  use nsh_perform::{SpinnerTone, spinner};

  pub fn loading_row() -> impl IntoElement {
      spinner()
          .size(18.0)
          .tone(SpinnerTone::Primary)
          .accessibility_label("Loading")
          .child(text("Syncing sessions…").text_sm())
  }
---

`Spinner` draws its vector arc with the native NSH `Canvas` and loops its rotation on the platform UI thread via `bind_rotate` (zero redraws per frame, zero JS or engine-thread wake-ups).

## Props

| Prop | Type | Default | Description |
| --- | --- | --- | --- |
| `size` | `number` | `18` | Diameter of the indicator (pt, minimum `8`). |
| `strokeWidth` | `number \| null` | Scales with size automatically | Stroke width (pt); when omitted, `size * 0.125` clamped to `1.75..=4.0`. |
| `tone` | `"inherit" \| "primary" \| "muted" \| "destructive"` | `"inherit"` | Semantic theme color; `"inherit"` follows the surrounding text color (turns white automatically inside a primary-colored button). |
| `track` | `boolean` | `true` | Whether to draw an 18%-opacity background track ring. |
| `spinning` | `boolean` | `true` | Whether the spinner is rotating; automatically stops as a static arc when the system has Reduce Motion on. |
| `duration` | `number` | `850` | Time per revolution (ms, minimum `100`). |
| `accessibilityLabel` | `string \| null` | `undefined` | Screen reader name (ignored when `decorative` is `true`). |
| `decorative` | `boolean` | `false` | Set to `true` when adjacent text already describes the loading state (such as a "Saving…" button) to avoid duplicate screen reader announcements. |
| `children` | `JSX.Element` | `undefined` | Status text or content placed beside the indicator. |

## Platforms & Accessibility

- **Desktop / Mobile / Web**: exposes `role="progressbar"` and `accessibilityState.busy = spinning`; when `reduceMotion()` is on, stops the looping animation and shows a static 270° arc.
- **Terminal (TUI)**: automatically switches to braille frames (`⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`); when paused or with reduced motion, shows a static `◌` and starts no timer.
