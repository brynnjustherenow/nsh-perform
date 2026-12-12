---
title: LiveActivity
description: 使用 NSH 声明式组件与 Tailwind 类名编写灵动岛 / 锁屏实时活动，脱离页面挂载保持响应式，WASM 与桌面端自动走内置交互模拟器。
group: feedback
order: 5
feature: live-activity
demo: live-activity
rustSnippet: |
  use nsh_core::prelude::*;
  use nsh_perform::live_activity::{
      LiveActivityStartOptions, LiveEndPolicy, live_activity_host, live_button, live_col,
      live_compact_leading, live_compact_trailing, live_expanded_bottom, live_expanded_leading,
      live_expanded_trailing, live_island, live_lock_screen, live_minimal, live_progress, live_row,
      live_spacer, live_symbol, live_text, start_live_activity,
  };

  // 1. 在应用根部挂载一次（零像素占位，不随页面跳转卸载）
  // live_activity_host()

  // 2. 在任意 store / 后台服务中启动脱离页面的 Live Activity
  let status = signal(SharedString::from("正在录音"));
  let elapsed = signal(SharedString::from("00:18"));
  let level = signal(0.65_f64);

  let handle = start_live_activity(
      LiveActivityStartOptions::new("recording:1")
          .keyline("green")
          .url("myapp://recording/1"),
      move || {
          view()
              .child(
                  live_lock_screen().child(
                      live_row()
                          .class("gap-3 p-4 items-center")
                          .child(live_symbol().name("waveform").class("text-green-400"))
                          .child(
                              live_col()
                                  .class("gap-0.5 items-start")
                                  .child(live_text().value(status).class("text-sm font-semibold text-foreground"))
                                  .child(live_text().value(elapsed).class("text-xs tabular-nums text-muted-foreground")),
                          )
                          .child(live_spacer())
                          .child(
                              live_button()
                                  .action_id("stop")
                                  .class("rounded-full bg-destructive px-3 py-1.5")
                                  .on_press(|| { /* 停止录音 */ })
                                  .child(live_text().value("停止").class("text-xs font-semibold text-white")),
                          ),
                  ),
              )
              .child(
                  live_island()
                      .child(live_compact_leading().child(live_symbol().name("waveform").class("text-green-400")))
                      .child(live_compact_trailing().child(live_text().value(elapsed).class("text-xs tabular-nums")))
                      .child(live_minimal().child(live_symbol().name("waveform").class("text-green-400")))
                      .child(live_expanded_leading().child(live_symbol().name("waveform").class("text-green-400")))
                      .child(live_expanded_trailing().child(live_text().value(elapsed).class("text-xs tabular-nums")))
                      .child(live_expanded_bottom().child(live_progress().value(level).class("accent-green-400"))),
              )
      },
  );

  // 结束并自动释放脱离页面的响应式 root
  handle.end(Some(LiveEndPolicy::Immediate));
---

## 为什么采用"脱离页面"的函数式写法？

灵动岛（iOS Dynamic Island）与实时活动（Lock Screen / Android Live Updates）的生命周期属于**任务本身**（录音、外送、计时器、上传），而不是某一个页面。

开启 Cargo feature `live-activity` 后，所有组件与函数直接从 `"nsh-perform"` 导出（与 `nsh` 的 `View`/`Text`/`Button` 零重名冲突，且支持单组件 WASM tree-shaking）：

1. 在应用根部挂载一次 `<LiveActivityHost />`（或在开发/网页预览中直接挂载已内置 Host 的 `<LiveActivityPreview />`）；
2. 在任意业务 store、事件回调或后台任务中调用 **`startLiveActivity({ activityKey, render: () => ... })`**；
3. `render` 返回的组件树**不挂载到任何 `<Page>`**，但由 NSH 独立的响应式 root 托管——内部的 `signal`、`computed`、`effect` 在页面切换后依然持续响应；
4. 值变化自动编译为轻量的 `update_layout`（支持 `contentTransition="numericText"` 数字滚动），结构变化自动热切换 `replace_layout`，调用 `handle.end()` 时自动释放响应式 root。

## 样式翻译机制

- 底层直接复用 **`nsh_core::tailwind`** 解析 Tailwind 类名（不手搓解析器），并分别在浅色与深色环境下读取 `nsh_base::theme()` 与应用自定义 Token，自动生成 ActivityKit `Color::adaptive(light, dark)`；
- 相同样式自动去重合并，满足 ActivityKit 的 24 个样式表与 32 个绑定值上限，并在发往原生后端前经 `activitykit::contract::Validate` 校验；
- 遇到灵动岛不支持的 Tailwind 类（如阴影、边框、3D 变换或拼写错误）会通过 `log::warn!` 输出警告并安全忽略，不会中断渲染。

## 平台与模拟器策略

| 平台 | 默认后端 | 行为 |
| --- | --- | --- |
| iOS 16.1+ / iPadOS 17+ | `liveactivity` (`ActivityKitBackend`) | 真机灵动岛、锁屏、StandBy、Apple Watch、CarPlay（需配置 Widget Extension） |
| Android 8+ / 16+ | `liveactivity` (`LiveUpdateBackend`) | 常驻通知 / Android 16 实时更新 |
| Web (`wasm32`) | 内置 `SimulatorBackend` | 自动启用实时交互模拟器（无需 `wasm-bindgen`） |
| Desktop (`macOS`/`Windows`/`Linux`) | `UnsupportedBackend` / 模拟器 | 默认返回 `UNSUPPORTED_PLATFORM` 错误事件（不 panic）；挂载 `<LiveActivityPreview />` 或调用 `setLiveActivitySimulatorMode(true)` 即自动切入交互模拟器 |

原生端 iOS `.appex` 与 Android `.aar` 打包配置见仓库 [`docs/live-activity-setup.md`](https://github.com/brynnjustherenow/nsh-perform/blob/main/docs/live-activity-setup.md)。

## 导出组件与 API（`feature = "live-activity"`）

### 托管与预览
| 名称 | 说明 |
| --- | --- |
| `LiveActivityHost` | 挂载在应用根部的零像素托管器，执行 `startLiveActivity` 注册的脱离页面组件树 |
| `LiveActivityPreview` | 交互式灵动岛与锁屏模拟器（Compact / Minimal / Expanded / Lock Screen + Stale / StandBy / JSON 检视），自动内嵌 `LiveActivityHost` |
| `LiveActivity` | 可选的声明式内联容器（生命周期随父组件挂载/卸载） |

### 区域组件
`LiveLockScreen`（必填）、`LiveIsland`、`LiveCompactLeading`、`LiveCompactTrailing`、`LiveMinimal`、`LiveExpandedLeading`、`LiveExpandedTrailing`、`LiveExpandedCenter`、`LiveExpandedBottom`、`LiveSmall`（Apple Watch / CarPlay）。

### 布局与内容原语
`LiveRow`（hstack）、`LiveCol`（vstack）、`LiveZStack`、`LiveSpacer`、`LiveDivider`、`LiveText`、`LiveSymbol`（SF Symbols + `variableValue`）、`LiveImage`（`asset` / `file`）、`LivePath`（SVG path）、`LiveProgress`（`linear` / `circular`）、`LiveGauge`、`LiveTimer`（系统自主跳动计时器）、`LiveButton`（`actionId` + `onPress`）、`LiveToggle`（`actionId` + `checked` + `onChange`）、`LiveLink`（`url`）。

### 命令式函数
- `startLiveActivity(options): Promise<JsLiveActivityHandle>`
- `endLiveActivity(activityKey, policy?): Promise<boolean>`
- `liveActivityCapabilities()` / `liveActivityPermissions()` / `requestLiveActivityPermissions(kind?)`
- `openLiveActivityPromotionSettings()` / `writeLiveActivityImage(name, png)` / `listLiveActivities()` / `syncLiveActivityEvents()`
- `setLiveActivitySimulatorMode(enabled)` / `inspectLiveActivityJson(activityKey?)` / `setLiveActivitySimulatedStale(activityKey, stale)`
