---
title: 安装与配置
description: 在 TSX 或纯 Rust 的 Native Shell 应用中通过 GitHub 引入 nsh-perform，按需裁剪 Cargo features。
group: start
order: 1
---

`nsh-perform` 是基于个人项目需求对 [`nsh-base`](https://github.com/longbridge/nsh) 的独立补充组件库（标准 Rust **nshm**），所有组件在 Rust 中实现并自动生成 `.d.ts` TypeScript 声明，**TSX 应用与纯 Rust 应用共享同一份原生实现**。

源码仓库：[github.com/brynnjustherenow/nsh-perform](https://github.com/brynnjustherenow/nsh-perform)

## 在 TSX / Mixed 应用中安装

```sh
# 从 GitHub 安装
nsh add github:brynnjustherenow/nsh-perform

# 按需只开启需要的组件 feature（默认全开）
nsh add github:brynnjustherenow/nsh-perform --features spinner,undo-toast
```

## 在纯 Rust 应用中安装

```toml
[dependencies]
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform" }
```

## Cargo Features

| Feature | 默认开启 | 导出组件与函数 |
| --- | --- | --- |
| `spinner` | 是 | `Spinner`、`SpinnerOverlay`、`SpinnerTone` |
| `undo-toast` | 是 | `UndoToast`、`UndoToaster`、`UndoToastOptions`、`UndoProgressVariant`、`undoToast`、`triggerUndoToast`、`commitUndoToast`、`cancelUndoToast`、`flushUndoToasts` |
| `group-card` | 是 | `GroupCard`、`GroupCardRow` |
| `live-activity` | 否（按需开启） | `startLiveActivity`、`LiveActivityHost`、`LiveActivityPreview`、`LiveLockScreen`、`LiveIsland`、`LiveCompactLeading`/`Trailing`、`LiveMinimal`、`LiveExpanded*`、`LiveRow`/`LiveCol`/`LiveZStack`、`LiveText`/`LiveSymbol`/`LiveProgress`/`LiveGauge`/`LiveTimer`/`LiveButton`/`LiveToggle`/`LiveLink` |

## 主题与样式覆写

所有组件均消费 `nsh_base::theme()` 语义 Token（`popover`、`popover-foreground`、`primary`、`muted`、`muted-foreground`、`border`、`destructive`、`ring`），**零硬编码色值**，自动跟随浅色/深色模式与应用自己的 `nsh.json` 主题配置。

每个组件都同时支持根元素 `class` / `style` 及各部位的 `*Class` / `*Style`（如 `actionClass`、`cardClass`、`overlayClass`、`dividerClass`）覆写。

## 独立示例源码

仓库 [`examples/`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples) 下每个组件都有完全独立的 NSH 示例工程：

- [`examples/spinner`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner)
- [`examples/spinner-overlay`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner-overlay)
- [`examples/undo-toast`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/undo-toast)
- [`examples/group-card`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/group-card)
- [`examples/live-activity`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/live-activity)
