---
title: 安装与配置
description: 在 TSX 或纯 Rust 的 Native Shell 应用中通过 GitHub 引入 nsh-perform，启用 LiveActivity 与补充组件。
group: start
order: 1
---

`nsh-perform` 是以 **LiveActivity（用写tsx组件的方式驱动灵动岛）** 为项目重心、并补充 [`nsh-base`](https://github.com/longbridge/nsh) 日常高频组件的独立 Rust **nshm** 扩展库。所有组件与桥接逻辑均在 Rust 中实现并自动生成 `.d.ts` TypeScript 声明，**TSX 应用与纯 Rust 应用共享同一份原生实现**。

源码仓库：[github.com/brynnjustherenow/nsh-perform](https://github.com/brynnjustherenow/nsh-perform)

## 在 TSX / Mixed 应用中安装

```sh
# 补充组件 + LiveActivity（灵动岛 / 锁屏实时活动）
nsh add github:brynnjustherenow/nsh-perform --features live-activity

# 只要 UI 补充组件（Spinner / UndoToast / GroupCard）
nsh add github:brynnjustherenow/nsh-perform

# 只要 LiveActivity
nsh add github:brynnjustherenow/nsh-perform --features liveactivity-only
```

## 在纯 Rust 应用中安装

```toml
[dependencies]
# 三选一：
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform" }                                              # 补充组件
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform", features = ["live-activity"] }     # 补充组件 + LiveActivity
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform", features = ["liveactivity-only"] }  # 仅 LiveActivity
```

## Cargo Features

Web 会按需引入。原生应用通过 Cargo feature 选择内容：

| Cargo features | 补充组件 | LiveActivity |
| --- | --- | --- |
| 不开启 | ✓ | — |
| `live-activity` | ✓ | ✓ |
| `liveactivity-only` | — | ✓ |

- 补充组件：`Spinner`、`SpinnerOverlay`、`SpinnerTone`、`UndoToast`、`UndoToaster`、`UndoToastOptions`、`UndoProgressVariant`、`undoToast`、`triggerUndoToast`、`commitUndoToast`、`cancelUndoToast`、`flushUndoToasts`、`GroupCard`、`GroupCardRow`
- LiveActivity：`startLiveActivity`、`LiveActivityHost`、`LiveActivityPreview`、`LiveActivity`、`LiveLockScreen`、`LiveIsland`、`LiveCompactLeading`/`Trailing`、`LiveMinimal`、`LiveExpanded*`、`LiveSmall`、`LiveRow`/`LiveCol`/`LiveZStack`/`LiveSpacer`/`LiveDivider`、`LiveText`/`LiveSymbol`/`LiveImage`/`LivePath`/`LiveProgress`/`LiveGauge`/`LiveTimer`、`LiveButton`/`LiveToggle`/`LiveLink` 与服务/模拟器函数

## 主题与样式覆写

所有组件（含 `LiveActivity` 的 Tailwind 样式翻译器）均消费 `nsh_base::theme()` 语义 Token（`popover`、`popover-foreground`、`primary`、`muted`、`muted-foreground`、`border`、`destructive`、`ring`），**零硬编码色值**，自动跟随浅色/深色模式与应用自己的 `nsh.json` 主题配置。

- 在 `LiveActivity` 中，语义 Token 与 `dark:*` 会自动编译为 ActivityKit 原生 `Color::adaptive(light, dark)`；
- 在补充 UI 组件中，每个组件均同时支持根元素 `class` / `style` 及各部位的 `*Class` / `*Style`（如 `actionClass`、`cardClass`、`overlayClass`、`dividerClass`）覆写。

## 独立示例源码

仓库 [`examples/`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples) 下每个能力都有完全独立的 NSH 示例工程：

- [`examples/live-activity`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/live-activity)（Web / Desktop 交互式灵动岛模拟器）
- [`examples/ios-sideload`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/ios-sideload)（最小 iOS 真机自签验证 App，含 `LiveActivityWidget.appex` 与手动 IPA 构建 Workflow）
- [`examples/spinner`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner)
- [`examples/spinner-overlay`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner-overlay)
- [`examples/undo-toast`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/undo-toast)
- [`examples/group-card`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/group-card)
