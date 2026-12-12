---
title: SpinnerOverlay
description: 包裹任意内容区块的区域加载遮罩，保留上下文的同时柔化底层视图并阻断重复点击。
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
          .label("正在加载转写记录…")
          .dim(true)
          .block_input(true)
          .overflow_hidden()
          .rounded_xl()
          .child(content)
  }
---

`SpinnerOverlay` 包裹任意一块内容视图（卡片、列表、表单等），在 `loading` 为 `true` 时居中渲染 `Spinner` 与可选说明文案；当 `loading` 变为 `false` 时立即卸载遮罩，空闲状态下零动画与布局开销。

## Props

| 属性 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `loading` | `boolean` | `true` | 控制遮罩与居中 `Spinner` 是否显示。 |
| `label` | `string \| null` | `undefined` | 居中指示器下方的状态说明文案。 |
| `size` | `number` | `24` | 居中指示器直径（pt）。 |
| `strokeWidth` | `number \| null` | 自动缩放 | 指示器线宽（pt）。 |
| `tone` | `SpinnerTone` | `"primary"` | 指示器主题语义色。 |
| `track` | `boolean` | `true` | 是否绘制指示器底轨环。 |
| `duration` | `number` | `850` | 每圈旋转耗时（ms）。 |
| `dim` | `boolean` | `true` | 加载中是否将底层内容柔化至 `45%` 透明度。 |
| `blockInput` | `boolean` | `true` | 加载中是否拦截遮罩下方内容的点击/触控事件。 |
| `accessibilityLabel` | `string \| null` | 回退至 `label` | 读屏名称，同时根容器自动维护 `accessibilityState.busy`。 |
| `overlayClass` / `overlayStyle` | `string` / `ViewStyle` | `undefined` | 覆写半透明遮罩层样式。 |
| `labelClass` / `labelStyle` | `string` / `ViewStyle` | `undefined` | 覆写说明文案样式。 |
| `children` | `JSX.Element` | 必填 | 被包裹的内容视图。 |
