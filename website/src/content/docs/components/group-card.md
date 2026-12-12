---
title: GroupCard
description: iOS / macOS 风格分组列表容器与标准行组件，自动在行间插入 1pt 分隔线而无需手动传递 isLast。
group: layout
order: 40
feature: group-card
demo: group-card
defaultDevice: mobile
rustExample: |
  use nsh_core::prelude::*;
  use nsh_perform::{group_card, group_card_row};

  pub fn settings_section(language: Signal<SharedString>) -> impl IntoElement {
      group_card()
          .title("常规")
          .footer("更改语言后立即生效。")
          .divider_inset(16.0)
          .child(
              group_card_row()
                  .title("界面语言")
                  .value(move || Some(language.get()))
                  .chevron(true)
                  .on_press(move || log::info!("open language picker")),
          )
          .child(
              group_card_row()
                  .title("简体中文")
                  .selected(move || Some(language.get() == "简体中文"))
                  .on_press(move || language.set("简体中文".into())),
          )
  }
---

`GroupCard` 将同组多个子行视觉合并成一张带圆角边框的整体卡片，利用 NSH 原生 `children_each` 在每对相邻行之间自动绘制 1pt 细分隔线，**最后一行自动省略**——无论是静态 `<GroupCardRow>` 还是动态 `<Each>` 列表（包括 `SwipeRow` / `ContextMenu`），都不再需要手传 `isLast`。

## `GroupCard` Props

| 属性 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `title` | `string \| null` | `undefined` | 卡片上方分组标题（带 `role="header"` 语义）。 |
| `footer` | `string \| null` | `undefined` | 卡片下方说明文案。 |
| `header` | `JSX.Element \| null` | `undefined` | 自定义顶部槽位（提供时替代 `title`，适合「标题 + 右侧操作按钮」场景）。 |
| `dividers` | `boolean` | `true` | 是否自动在相邻子行之间插入 1pt 分隔线。 |
| `dividerInset` | `number` | `0` | 分隔线左侧缩进（pt），配合 `leading` 图标可设 `52`～`56` 对齐正文左缘。 |
| `cardClass` / `cardStyle` | `string` / `ViewStyle` | `undefined` | 覆写圆角卡片容器样式。 |
| `titleClass` / `footerClass` / `dividerClass` | `string \| null` | `undefined` | 覆写标题、脚注与分隔线样式（均有对应 `*Style`）。 |
| `children` | `JSX.Element` | `undefined` | 任意子行或 `<Each>` 动态列表。 |

## `GroupCardRow` Props

| 属性 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `title` | `string` | 必填 | 行主标题。 |
| `subtitle` | `string \| null` | `undefined` | 标题下方的副标题说明。 |
| `value` | `string \| null` | `undefined` | 右侧静音色摘要值（如当前语言、时长）。 |
| `leading` | `JSX.Element \| null` | `undefined` | 左侧槽位（图标胶囊、头像等）。 |
| `trailing` | `JSX.Element \| null` | `undefined` | 右侧自定义槽位（如 `Switch`、徽章）。 |
| `chevron` | `boolean` | `false` | 右侧绘制矢量 `›` 披露箭头，并自动让整行可点击。 |
| `selected` | `boolean \| null` | `undefined` | 单选行选中态：读屏播报 `selected`，未传 `trailing` 时自动绘制主题色 `✓` 勾选图标并自动可点击。 |
| `pressable` | `boolean \| null` | 自动推断 | 显式控制整行是否为可点击按钮；省略时在 `chevron` 或 `selected` 存在时自动开启，放 `Switch` 的行默认不劫持点击。 |
| `destructive` | `boolean` | `false` | 以 `theme().destructive` 强调危险操作文案。 |
| `disabled` | `boolean` | `false` | 禁用点击并降低透明度。 |
| `onPress` | `() => void` | `undefined` | 点击或键盘激活回调。 |
