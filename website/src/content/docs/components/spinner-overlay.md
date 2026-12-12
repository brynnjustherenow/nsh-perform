---
title: SpinnerOverlay
description: A content-block loading overlay that wraps any content block, dimming the underlying view while preserving context and blocking duplicate taps.
group: feedback
order: 20
feature: spinner
demo: spinner-overlay
defaultDevice: desktop
rustExample: |
  use nsh_core::prelude::*;
  use nsh_perform::spinner_overlay;

  pub fn panel(loading: Signal<bool>, content: impl IntoElement) -> impl IntoElement {
      spinner_overlay()
          .loading(loading)
          .label("Loading transcript…")
          .dim(true)
          .block_input(true)
          .overflow_hidden()
          .rounded_xl()
          .child(content)
  }
---

`SpinnerOverlay` wraps any content view (cards, lists, forms, etc.) and, while `loading` is `true`, renders a centered `Spinner` with an optional caption; when `loading` becomes `false`, the overlay unmounts immediately, with zero animation and layout overhead at rest.

## Props

| Prop | Type | Default | Description |
| --- | --- | --- | --- |
| `loading` | `boolean` | `true` | Controls whether the overlay and centered `Spinner` are shown. |
| `label` | `string \| null` | `undefined` | Status caption displayed under the centered indicator. |
| `size` | `number` | `24` | Diameter of the centered indicator (pt). |
| `strokeWidth` | `number \| null` | Scales automatically | Stroke width of the indicator (pt). |
| `tone` | `SpinnerTone` | `"primary"` | Semantic theme color of the indicator. |
| `track` | `boolean` | `true` | Whether to draw the indicator's background track ring. |
| `duration` | `number` | `850` | Time per revolution (ms). |
| `dim` | `boolean` | `true` | Whether to dim the underlying content to `45%` opacity while loading. |
| `blockInput` | `boolean` | `true` | Whether to intercept click/touch events on the content under the overlay while loading. |
| `accessibilityLabel` | `string \| null` | Falls back to `label` | Screen reader name; the root container also maintains `accessibilityState.busy` automatically. |
| `overlayClass` / `overlayStyle` | `string` / `ViewStyle` | `undefined` | Overrides the styles of the translucent overlay. |
| `labelClass` / `labelStyle` | `string` / `ViewStyle` | `undefined` | Overrides the styles of the caption. |
| `children` | `JSX.Element` | Required | The wrapped content view. |
