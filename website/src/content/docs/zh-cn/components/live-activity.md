---
title: LiveActivity
subtitle: 用写tsx组件的方式驱动灵动岛
description: 使用 NSH 声明式组件与 Tailwind 类名编写 iOS 灵动岛、锁屏、StandBy 与 Android 实时活动，脱离页面挂载保持响应式，WASM 与桌面端自动走内置交互模拟器。
group: live-activity
order: 5
feature: live-activity
demo: live-activity
defaultDevice: desktop
realDeviceShowcase: true
rustExample: |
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

灵动岛（iOS Dynamic Island）与实时活动（Lock Screen / StandBy / Android Live Updates）的生命周期属于**任务本身**（录音、外送、计时器、转写、上传），而不是某一个 `<Page>`。

开启 Cargo feature `live-activity` 后，所有组件与命令式函数直接从 `"nsh-perform"` 导出（均以 `Live*` 命名，与 `nsh` 的 `View` / `Text` / `Button` 零重名冲突）：

1. 在应用根部挂载一次 `<LiveActivityHost />`（或在开发与网页预览中直接挂载已自动内嵌 Host 的 `<LiveActivityPreview />`）；
2. 在任意业务 store、事件回调或后台任务中调用 **`startLiveActivity({ activityKey, render: () => ... })`**；
3. `render` 返回的组件树**不挂载到任何页面视图中**，但由 NSH 独立的响应式 root 托管——内部的 `signal`、`computed`、`effect` 在页面切换后依然持续响应；
4. 仅数值或文案变更时自动走轻量级 `update_layout`（支持 `contentTransition="numericText"` 滚动数字），仅当节点结构变动时自动热切换 `replace_layout`，调用 `handle.end()` 后自动销毁响应式 root；
5. 活动比启动它的应用活得久：应用在活动显示期间被杀，系统会继续画它。启动时为自己的每个 key 调一次 `endLiveActivity(key, "immediate")`，把上一次运行留下的收掉；发起时 key 仍被占着，会先收掉它名下正在显示的，再重新发起。

## 组件与原语介绍

`live-activity` 提供一套与 ActivityKit Contract v2 一一对应的声明式 TSX / Rust 组件体系，按职责分为 **托管与容器**、**展示区域（Regions）**、**布局原语**、**内容与指标原语**、**交互控制原语** 五大类，并共享一套条件渲染、过渡动画与无障碍属性。

### 1. 托管、预览与容器组件

| 组件 | 定位 | 核心属性与行为 |
| --- | --- | --- |
| `LiveActivityHost` | 应用根部零像素托管器 | 无 props。挂载在应用根部（如与 `<UndoToaster />` 同级），零宽高且不拦截事件，专门运行 `startLiveActivity` 注册的脱离页面响应式子树，跨路由不卸载。 |
| `LiveActivityPreview` | 内置交互模拟器 | `activityKey?`、`mode`（`"compact" \| "minimal" \| "expanded" \| "lockScreen"`，默认 `"compact"`）、`showControls`（默认 `true`）、`embedHost`（默认 `true`，未挂载外部 Host 时自动内嵌）。支持切换全部形态、模拟 `Stale` / `StandBy`、直接点击按钮/开关回传回调及检视实时 JSON。 |
| `LiveActivity` | 可选的内联声明式容器 | 将活动生命周期直接绑定到当前组件的挂载/卸载。支持 `activityKey`、`active`（默认 `true`）、`background`、`keyline`、`url`、`endPolicy`、`fallback`、`staleAt`、`relevance`、`pushToken`、`transient`、`androidVisibility`、`simulator`，以及 `onStateChange` / `onAction` / `onError` / `onPushToken` 事件。 |

### 2. 展示区域组件（Regions）

iOS ActivityKit 将同一个实时活动拆分为多个平台展示槽位，在 `render` 中直接组合对应区域组件即可：

| 区域组件 | 展示位置 | 约束与说明 |
| --- | --- | --- |
| `LiveLockScreen` | 锁屏横幅 / 通知中心 / Android 实时通知 | **必填区域**，每个 Live Activity 必须包含一个 `LiveLockScreen`。 |
| `LiveIsland` | 灵动岛总容器 | 包裹下方 7 个灵动岛子区域，并可配置岛级参数：`expandedMargin`、`compactLeadingMargin`、`compactTrailingMargin`、`minimalMargin`（0–64 pt）、`leadingPriority` / `trailingPriority` / `centerPriority` / `bottomPriority`（0–100）、`leadingBelowIfTooWide`、`trailingBelowIfTooWide`。 |
| `LiveCompactLeading` | 紧凑态灵动岛左侧 | 单活动时的胶囊左半侧，**最多 3 个节点**，不可放交互控件。 |
| `LiveCompactTrailing` | 紧凑态灵动岛右侧 | 单活动时的胶囊右半侧，**最多 3 个节点**，不可放交互控件。 |
| `LiveMinimal` | 极简态圆形徽章 | 多活动共存时的独立圆点区域，**最多 3 个节点**，不可放交互控件。 |
| `LiveExpandedLeading` | 展开态灵动岛左侧 | 长按灵动岛展开后的左区，最多 12 个节点，支持交互控件。 |
| `LiveExpandedTrailing` | 展开态灵动岛右侧 | 长按灵动岛展开后的右区，最多 12 个节点，支持交互控件。 |
| `LiveExpandedCenter` | 展开态灵动岛中央 | 摄像头正下方的居中标题区，最多 12 个节点。 |
| `LiveExpandedBottom` | 展开态灵动岛底部 | 展开态底部通栏区（常放进度条、操作按钮栏），最多 12 个节点，支持交互控件。 |
| `LiveSmall` | 小尺寸活动家族 | 可选。面向 Apple Watch Smart Stack（iOS 18+）与 CarPlay（iOS 26+）。 |

### 3. 布局原语（Layout Primitives）

| 原语 | 对应 SwiftUI | 核心属性 | 说明 |
| --- | --- | --- | --- |
| `LiveRow` | `HStack` | `class`、`spacing`（0–64 pt）、`alignment`（`"top" \| "center" \| "bottom" \| "firstTextBaseline" \| "lastTextBaseline"`）、`background`、`cornerRadius`、`opacity`、`frameAlignment` | 横向排列 1–12 个子节点；支持从 Tailwind `gap-*` 与 `items-*` 自动提取间距和对齐。 |
| `LiveCol` | `VStack` | `class`、`spacing`（0–64 pt）、`alignment`（`"leading" \| "center" \| "trailing"`）、`background`、`cornerRadius`、`opacity`、`frameAlignment` | 纵向排列 1–12 个子节点；同样支持 Tailwind `gap-*`、`items-*`、`p-*` 等类。 |
| `LiveZStack` | `ZStack` | `class`、`alignment`（二维 9 宫格，如 `"center"` / `"topLeading"` / `"bottomTrailing"`）、`background`、`cornerRadius`、`opacity` | 图层叠加容器（常用于徽章底盘、圆形图标背景 + SVG Path）。 |
| `LiveSpacer` | `Spacer` | `minLength`（0–256 pt） | 弹性撑开 `LiveRow` 或 `LiveCol` 内的剩余空间。 |
| `LiveDivider` | `Divider` | `class` | 发丝级分隔线，支持通过 `class` 调整透明度或色调。 |

### 4. 内容与视觉原语（Content & Indicator Primitives）

| 原语 | 核心属性 | 说明 |
| --- | --- | --- |
| `LiveText` | `value`（必填）、`class`、`font`（系统字阶，如 `"headline"` / `"caption"`，与 `size` 互斥）、`size`（6–96 pt）、`weight`、`design`（`"default" \| "rounded" \| "serif" \| "monospaced"`）、`fontFamily`、`monospacedDigit`、`color`、`lineLimit`（1–10）、`minimumScaleFactor`（0.1–1.0）、`textAlign`、`contentTransition`（`"numericText" \| "numericTextDown" \| "opacity" \| "interpolate" \| "identity"`）、`dynamic`（默认 `true`） | 文本原语。响应式 `value` 变化自动走轻量 `update_layout`；静态标签可设 `dynamic={false}` 直接内联字面量，不占用 32 个动态值槽位上限。 |
| `LiveSymbol` | `name`（必填，SF Symbol 名称）、`class`、`rendering`（`"monochrome" \| "hierarchical" \| "palette" \| "multicolor"`）、`variableValue`（`0.0..=1.0`）、`color`、`size`、`weight`、`contentTransition` | 原生 SF Symbols 矢量图标；`variableValue` 可实时驱动声波、信号格、音量等可变图标。 |
| `LiveImage` | `asset` 或 `file`、`resizable`（默认 `true`）、`contentMode`（`"fit" \| "fill"`）、`class` | 位图展示：`asset` 读取 Widget Extension 的 Asset Catalog；`file` 读取通过 `writeLiveActivityImage(name, png)` 写入 App Group 的动态图片。 |
| `LivePath` | `d`（必填，SVG 路径，≤ 512 字节）、`width`（默认 `24`）、`height`（默认 `24`）、`stroke`（0.5–16 pt，省略则为实心填充）、`class`、`color` | 自定义矢量图标，支持 `M L H V C S Q T Z` 指令，在真机 Widget 与模拟器中直接矢量绘制。 |
| `LiveProgress` | `value`（`0.0..=1.0`）、`kind`（`"linear" \| "circular"`，默认 `"linear"`）、`class`、`tint` | 线性进度条或环形进度指示器（`kind="circular"` 非常适合放入 `LiveMinimal`）。 |
| `LiveGauge` | `value`、`min`（默认 `0`）、`max`（默认 `1`）、`kind`（`"linear" \| "circular"`）、`class`、`tint` | 带上下界刻度的仪表盘组件，适合速度、电量、温度或完成度展示。 |
| `LiveTimer` | `start`、`end`（Unix 毫秒时间戳，需满足 `end > start`）、`countsDown`（默认 `true` 倒计时，`false` 正计时）、`class`、`font`、`color` | 对应系统 `timerText`，由 iOS / Android 系统在锁屏与灵动岛原生自主跳动，**App 进入后台或挂起后仍精确计时且零唤醒耗电**，默认自动开启等宽数字（`monospacedDigit`）。 |

### 5. 交互控制原语（Interactive Primitives）

> 交互控件仅允许放置在 `LiveLockScreen` 与 `LiveExpanded*` 区域内（紧凑态与极简态灵动岛由系统限制不可交互）。

| 原语 | 核心属性与回调 | 说明 |
| --- | --- | --- |
| `LiveButton` | `actionId`（必填，匹配 `^[A-Za-z0-9][A-Za-z0-9._:-]{0,63}$`）、`buttonStyle`（`"automatic" \| "bordered" \| "borderedProminent" \| "plain"`）、`tint`、`class`、`onPress`、`children` | 可点击动作按钮（iOS 17.2+、Android 通知动作与内置模拟器均可直接触发 `onPress` 及活动级 `onAction`）。 |
| `LiveToggle` | `actionId`（必填）、`checked`（必填布尔值）、`tint`、`class`、`onChange`（接收 `{ value: { checked } }`）、`children` | 交互式开关控件，`checked` 变更自动增量同步。 |
| `LiveLink` | `url`（必填，RFC 3986 URI，如 `"myapp://order/42"`）、`class`、`children` | 深链跳转包裹器，点击直接拉起主 App 并透传目标路由 URL。 |

### 6. 通用条件渲染、过渡动效与无障碍属性

大多数布局、内容与交互原语均内置以下通用属性，无需频繁触发整棵树重建即可在原生端声明式切换视图状态：

| 属性 | 类型 | 说明 |
| --- | --- | --- |
| `when` / `unless` | `boolean` | 声明式条件显隐（`when={true}` 时显示，`unless={true}` 时隐藏），由动态值布尔槽驱动，切换时不重建布局树。 |
| `ifStale` | `boolean` | 仅在活动超过 `staleAt` 过期后显示（`true`）或仅在新鲜态显示（`false`）。 |
| `ifFullscreen` | `boolean` | 仅在 iOS StandBy 横屏全屏待机模式下显示（`true`）或仅在常规卡片态显示（`false`）。 |
| `transition` | `"opacity" \| "slide" \| "moveTop" \| "moveBottom" \| "moveLeading" \| "moveTrailing" \| "pushTop" \| "pushBottom" \| "pushLeading" \| "pushTrailing"` | 配合 `when` / `unless` 切换时的进出场动画。 |
| `sensitive` | `boolean` | 标记为隐私敏感内容，iPhone 锁屏未解锁时由系统自动打码保护。 |
| `accessibilityLabel` / `accessibilityValue` / `accessibilityHint` / `accessibilityHidden` | `string` / `boolean` | 完整 VoiceOver / TalkBack 无障碍语义。 |

## 样式翻译机制

- 底层直接复用 **`nsh_core::tailwind`** 解析 `class` 字符串（不手写第二套解析器），分别在浅色与深色上下文中读取 `nsh_base::theme()` 与应用自定义 `tokens()`，自动生成 ActivityKit `Color::adaptive(light, dark)`；
- 样式表会自动去重合并，满足 ActivityKit 的 **24 个样式槽位** 与 **32 个动态绑定值** 契约上限，并在送往原生后端前经 `activitykit::contract::Validate` 严格校验；
- 遇到 ActivityKit 不支持的 Tailwind 类（如 `shadow-*`、`border-*`、`rotate-*` / `scale-*` 或拼写错误）会通过 `log::warn!` 输出警告并安全忽略，不会中断渲染。

| 类别 | 支持的 Tailwind 类示例 | 映射目标 |
| --- | --- | --- |
| 排版与文字 | `text-xs`..`text-4xl`、`font-medium`..`font-black`、`font-mono` / `font-serif`、`tabular-nums`、`text-center`、`line-clamp-2` | `size`、`weight`、`design`、`monospaced_digit`、`alignment`、`line_limit` |
| 颜色与语义 Token | `text-foreground`、`text-muted-foreground`、`text-green-400`、`bg-card`、`bg-orange-500/20`、`accent-primary`、`dark:*` | `color`、`background`、`tint`（浅/深不同自动转为 `Color::adaptive`） |
| 间距与尺寸 | `p-*`、`px-*`、`py-*`、`pt-*`、`w-*`、`h-*`、`w-full`、`flex-1`、`rounded-*`、`opacity-*` | `padding`、`frame`、`corner_radius`、`opacity` |
| 栈容器提示 | `gap-*`、`items-start` / `items-center` / `items-end` | 自动透传给 `LiveRow` / `LiveCol` 的 `spacing` 与 `alignment` |

## 命令式 API

### 启动与句柄

```ts
const handle = await startLiveActivity({
  activityKey: "order:42",
  keyline: "blue",
  url: "myapp://order/42",
  staleAt: Date.now() + 5 * 60 * 1000,
  endPolicy: "immediate",
  onStateChange: (ev) => console.log(ev.state, ev.revision),
  onAction: (ev) => console.log(ev.actionId, ev.on),
  onError: (ev) => console.warn(ev.code, ev.message),
  render: () => (
    <>
      <LiveLockScreen>...</LiveLockScreen>
      <LiveIsland>...</LiveIsland>
    </>
  ),
});

handle.activityKey; // "order:42"
handle.id;          // 原生或模拟器分配的活动 ID
handle.json();      // 模拟器模式下导出当前 Contract v2 JSON
await handle.end("immediate");
```

### 服务与模拟器辅助函数

| 函数 | 说明 |
| --- | --- |
| `startLiveActivity(options)` | 启动脱离页面的响应式 Live Activity，返回 `Promise<JsLiveActivityHandle>`。 |
| `endLiveActivity(activityKey, policy?)` | 结束 `activityKey` 名下正在显示的一切：本应用用它发起的活动，以及平台仍在显示的同名活动，比如应用上一次运行被杀时留下的那一枚。启动时为自己的每个 key 调一次。`policy`：`"default" \| "immediate"`。 |
| `liveActivityCapabilities()` | 查询当前平台、后端名称、是否支持布局与交互动作。 |
| `liveActivityPermissions()` | 查询系统 Live Activities / 通知权限状态。 |
| `requestLiveActivityPermissions(kind?)` | 请求系统权限（`"liveActivities" \| "notifications" \| "liveUpdatePromotion"`）。 |
| `openLiveActivityPromotionSettings()` | 跳转 Android 16+ 实时更新提升设置页。 |
| `writeLiveActivityImage(name, png)` | 将 PNG 字节写入共享容器供 `<LiveImage file={name} />` 使用。 |
| `listLiveActivities()` | 列出当前活跃或受管的 Live Activity 摘要列表。 |
| `syncLiveActivityEvents()` | 同步待处理的原生事件队列（用于 Android 通知动作回执）。 |
| `setLiveActivitySimulatorMode(enabled)` | 在桌面端手动开关内置交互模拟器（`wasm32` 默认始终开启）。 |
| `inspectLiveActivityJson(activityKey?)` | 读取指定或最新模拟活动的完整 ActivityKit v2 JSON。 |
| `setLiveActivitySimulatedStale(activityKey, stale)` | 在模拟器中切换过期态，用于验证 `ifStale` 分支渲染。 |

## 平台与模拟器策略

| 平台 | 默认后端 | 行为 |
| --- | --- | --- |
| iOS 16.1+ / iPadOS 17+ | `liveactivity` (`ActivityKitBackend`) | 真机灵动岛、锁屏、StandBy、Apple Watch、CarPlay（需打包嵌入 `LiveActivityWidget.appex`） |
| Android 8+ / 16+ | `liveactivity` (`LiveUpdateBackend`) | 常驻通知 / Android 16 实时更新 |
| Web (`wasm32`) | 内置 `SimulatorBackend` | 自动启用实时交互模拟器（无需 `wasm-bindgen`） |
| Desktop (`macOS` / `Windows` / `Linux`) | `UnsupportedBackend` / 模拟器 | 默认返回 `UNSUPPORTED_PLATFORM` 错误事件（绝不 panic）；挂载 `<LiveActivityPreview />` 或调用 `setLiveActivitySimulatorMode(true)` 即自动切入交互模拟器 |

原生端 iOS `.appex` 与 Android `.aar` 集成步骤详见仓库 [`docs/live-activity-setup.md`](https://github.com/brynnjustherenow/nsh-perform/blob/main/docs/live-activity-setup.md)，快速真机自签验证工程见 [`examples/ios-sideload`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/ios-sideload)。
