---
title: Spinner
description: 基于 Canvas 与原生 UI 线程旋转的圆形加载指示器，支持语义主题色、无障碍语义、Reduce Motion 与终端盲文帧。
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
          .accessibility_label("正在加载")
          .child(text("正在同步会话…").text_sm())
  }
---

`Spinner` 使用 NSH 原生 `Canvas` 绘制矢量圆弧，并通过 `bind_rotate` 在平台 UI 线程执行循环旋转（每帧零重绘、零 JS 或引擎线程唤醒）。

## Props

| 属性 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `size` | `number` | `18` | 指示器直径（pt，最小 `8`）。 |
| `strokeWidth` | `number \| null` | 自动按尺寸缩放 | 线宽（pt），省略时按 `size * 0.125` 限制在 `1.75..=4.0`。 |
| `tone` | `"inherit" \| "primary" \| "muted" \| "destructive"` | `"inherit"` | 主题语义色；`"inherit"` 继承周围文本色（放入主色按钮内自动变白）。 |
| `track` | `boolean` | `true` | 是否绘制 18% 透明度的底轨圆环。 |
| `spinning` | `boolean` | `true` | 是否处于旋转状态；系统开启 Reduce Motion 时自动停为静态圆弧。 |
| `duration` | `number` | `850` | 每圈旋转耗时（ms，最小 `100`）。 |
| `accessibilityLabel` | `string \| null` | `undefined` | 读屏名称（`decorative` 为 `true` 时忽略）。 |
| `decorative` | `boolean` | `false` | 紧邻已有加载文案（如「保存中…」按钮）时设为 `true` 避免读屏重复播报。 |
| `children` | `JSX.Element` | `undefined` | 放置在指示器旁边的状态文案或内容。 |

## 平台与无障碍

- **桌面 / 移动 / Web**：暴露 `role="progressbar"` 与 `accessibilityState.busy = spinning`；`reduceMotion()` 开启时停止循环动画并展示静态 270° 圆弧。
- **终端（TUI）**：自动切换为盲文帧（`⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`），暂停或减少动态效果时显示静态 `◌` 且不启动定时器。
