---
title: GroupCard
description: An iOS / macOS-style grouped list container with standard row components, automatically inserting 1pt dividers between rows without manually passing isLast.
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
          .title("General")
          .footer("Changes take effect immediately after switching the language.")
          .divider_inset(16.0)
          .child(
              group_card_row()
                  .title("Interface Language")
                  .value(move || Some(language.get()))
                  .chevron(true)
                  .on_press(move || log::info!("open language picker")),
          )
          .child(
              group_card_row()
                  .title("Simplified Chinese")
                  .selected(move || Some(language.get() == "Simplified Chinese"))
                  .on_press(move || language.set("Simplified Chinese".into())),
          )
  }
---

`GroupCard` visually merges the child rows of one group into a single rounded, bordered card and uses the native NSH `children_each` to automatically draw a 1pt divider between each pair of adjacent rows, **omitted automatically after the last row** — whether the children are static `<GroupCardRow>`s or a dynamic `<Each>` list (including `SwipeRow` / `ContextMenu`), there is no longer any need to pass `isLast` by hand.

## `GroupCard` Props

| Prop | Type | Default | Description |
| --- | --- | --- | --- |
| `title` | `string \| null` | `undefined` | Group title above the card (with `role="header"` semantics). |
| `footer` | `string \| null` | `undefined` | Caption below the card. |
| `header` | `JSX.Element \| null` | `undefined` | Custom top slot (replaces `title` when provided; suited to "title + right-side action button" layouts). |
| `dividers` | `boolean` | `true` | Whether to automatically insert 1pt dividers between adjacent child rows. |
| `dividerInset` | `number` | `0` | Leading inset of the dividers (pt); set `52`–`56` to align with the left edge of the body text when using a `leading` icon. |
| `cardClass` / `cardStyle` | `string` / `ViewStyle` | `undefined` | Overrides the styles of the rounded card container. |
| `titleClass` / `footerClass` / `dividerClass` | `string \| null` | `undefined` | Overrides the title, footer, and divider styles (each has a matching `*Style`). |
| `children` | `JSX.Element` | `undefined` | Any child rows or a dynamic `<Each>` list. |

## `GroupCardRow` Props

| Prop | Type | Default | Description |
| --- | --- | --- | --- |
| `title` | `string` | Required | Primary title of the row. |
| `subtitle` | `string \| null` | `undefined` | Secondary description under the title. |
| `value` | `string \| null` | `undefined` | Muted-colored summary value on the right (such as the current language or duration). |
| `leading` | `JSX.Element \| null` | `undefined` | Leading slot (icon pill, avatar, etc.). |
| `trailing` | `JSX.Element \| null` | `undefined` | Custom trailing slot (such as a `Switch` or badge). |
| `chevron` | `boolean` | `false` | Draws a vector `›` disclosure chevron on the right and automatically makes the whole row pressable. |
| `selected` | `boolean \| null` | `undefined` | Selected state for single-select rows: announces `selected` to screen readers, and when no `trailing` is passed, automatically draws a theme-colored `✓` checkmark and makes the row pressable. |
| `pressable` | `boolean \| null` | Inferred automatically | Explicitly controls whether the whole row is a pressable button; when omitted, it turns on automatically if `chevron` or `selected` is present, and rows holding a `Switch` do not steal taps by default. |
| `destructive` | `boolean` | `false` | Emphasizes destructive-action text with `theme().destructive`. |
| `disabled` | `boolean` | `false` | Disables presses and lowers the opacity. |
| `onPress` | `() => void` | `undefined` | Callback on click or keyboard activation. |
