---
title: UndoToast
description: Telegram 风格同心全圆角胶囊 UndoToast 与应用级 UndoToaster，支持环形倒计时、悬停暂停与严格一次的撤销/提交语义。
group: feedback
order: 30
feature: undo-toast
demo: undo-toast
defaultDevice: mobile
rustExample: |
  use std::time::Duration;
  use nsh_core::prelude::*;
  use nsh_perform::{UndoToastOptions, show_undo_toast, undo_toaster};

  // 1. 在应用根部挂载一次
  pub fn app_shell(content: impl IntoElement) -> impl IntoElement {
      view().flex_1().child(content).child(undo_toaster())
  }

  // 2. 在任意位置触发可撤销操作
  pub fn on_leave_group(rejoin: impl FnOnce() + 'static, finalize: impl FnOnce() + 'static) {
      let _id = show_undo_toast(
          UndoToastOptions::new("您已退出此群组。")
              .undo_label("撤销")
              .timeout(Duration::from_secs(5))
              .on_undo(rejoin)
              .on_commit(finalize),
      );
  }
---

`UndoToast` / `UndoToaster` 基于 `nsh-base` 的 `Toast`、`ToastStack` 与 `ToastManager` 构建，默认采用 **Telegram 风格同心全圆角胶囊**：

- **左侧**：`24pt` 矢量圆环（`12pt` 内边距 + `24pt` 外圆角严格同心）包裹绝对居中的 `tabular-nums` 整秒倒计时（`5 → 4 → 3 → 2 → 1`），圆弧按顺时针平滑收缩；
- **中间**：主标题与可选副标题；
- **右侧**：无底色框、以 `theme().primary` 字体颜色表达的纯文字「撤销」操作（底层仍为完整无障碍 `Button`）；
- **自由覆写**：可通过 `class` / `actionClass` / `progressClass` / `progressVariant="bar"` / `closeButton={true}` 切换为底部进度条、胶囊按钮或带关闭按钮样式。

## 生命周期契约（严格互斥、至多一次）

每条撤销提示最终只会进入 **一种** 终态，绝不重复触发，也绝不会同时触发：

1. **撤销（`onUndo`）**：用户点击「撤销」或调用 `triggerUndoToast(id)` → 执行 `onUndo` 一次，永不执行 `onCommit`。
2. **提交（`onCommit`）**：倒计时归零、滑动关闭、点击可选关闭按钮、按 `Escape`、同 `id` 新提示替换旧提示、调用 `commitUndoToast(id)` / `flushUndoToasts()`，或 `<UndoToaster />` 卸载（默认 `flushOnUnmount={true}`）→ 执行 `onCommit` 一次，永不执行 `onUndo`。
3. **静默取消（`cancelUndoToast(id)`）**：直接移除提示，两个回调都不执行。

## 命令式 API

| 函数 | 签名 | 说明 |
| --- | --- | --- |
| `undoToast` | `(options: UndoToastOptions) => string` | 展示一条撤销提示并返回 `id`。 |
| `triggerUndoToast` | `(id: string) => void` | 程序化触发该条提示的撤销逻辑。 |
| `commitUndoToast` | `(id: string) => void` | 立即提交并关闭指定提示。 |
| `cancelUndoToast` | `(id: string) => void` | 静默移除指定提示（不触发 `onUndo`/`onCommit`）。 |
| `flushUndoToasts` | `() => void` | 立即提交并关闭当前表面所有未结算提示。 |

## `UndoToastOptions`

| 字段 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `title` | `string` | 必填 | 主提示文案（如 `"您已退出此群组。"`）。 |
| `description` | `string` | `undefined` | 标题下方的补充说明。 |
| `undoLabel` | `string` | `"Undo"` | 右侧撤销操作文案。 |
| `timeout` | `number \| null` | `5000` | 自动提交倒计时（ms）；传 `null` 为常驻模式。 |
| `id` | `string` | 自动生成 | 稳定标识；推送相同 `id` 会先提交并替换旧提示。 |
| `showProgress` | `boolean` | `true` | 是否显示倒计时环（或进度条）。 |
| `closeButton` | `boolean` | `false` | 是否额外显示关闭 `×` 按钮。 |
| `dismissLabel` | `string` | `"Dismiss"` | 关闭按钮的读屏标签。 |
| `onUndo` | `() => void` | `undefined` | 撤销时执行一次。 |
| `onCommit` | `() => void` | `undefined` | 确认提交时执行一次。 |

## `UndoToaster` Props

| 属性 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `placement` | `Anchor \| null` | 桌面 `bottomRight` / 移动 `bottomCenter` | 停靠边缘位置。 |
| `maxVisible` | `number` | `3` | 同时展示的最大数量。 |
| `bottomOffset` | `number` | `16` | 额外底部安全留白（pt）；移动端有底部 TabBar 时建议传 `64`～`72`。 |
| `width` | `number \| null` | `360` | 桌面端卡片宽度（pt）。 |
| `progressVariant` | `"ring" \| "bar"` | `"ring"` | 倒计时表现形式：默认 `"ring"`（Telegram 环形）或 `"bar"`（底部细条）。 |
| `closeOnEscape` | `boolean` | `true` | 是否响应 `Escape` 提交并关闭最新一条。 |
| `flushOnUnmount` | `boolean` | `true` | 卸载时是否自动提交所有未结算提示。 |
| `toastClass` / `actionClass` / `progressClass` / `closeClass` | `string \| null` | `undefined` | 覆写各部位的 Tailwind 类（均有对应 `*Style`）。 |
