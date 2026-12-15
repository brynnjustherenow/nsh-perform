# nsh-perform

[English](README.md)

**用写tsx组件的方式驱动灵动岛** —— 以 **LiveActivity** 为项目重心、同时补充 [`nsh-base`](https://github.com/longbridge/nsh) 日常高频组件的独立 Rust `nshm` 扩展库，面向 [Native Shell (NSH)](https://nsh.dev) 应用，同时支持 **TSX** 与 **Rust**。

- **文档与在线交互演示**：https://brynnjustherenow.github.io/nsh-perform/zh-cn/
- **GitHub 仓库**：https://github.com/brynnjustherenow/nsh-perform

## 核心能力

- **`LiveActivity` / 灵动岛组件集**（`feature = "live-activity"`，或只用 `"liveactivity-only"`）：基于 `activitykit` / `liveactivity`，用声明式 NSH 组件与 Tailwind 类名编排 iOS 灵动岛、锁屏、StandBy、Apple Watch / CarPlay 与 Android 实时通知。通过 `startLiveActivity({ activityKey, render: () => ... })` 脱离页面挂载并保持 NSH 响应式更新，直接复用 `nsh_core::tailwind` 自动生成浅/深自适应色，WASM 与桌面端内置交互模拟器（`<LiveActivityPreview />`）。

## 补充组件（基于 `nsh-base`）

- **`Spinner`** / **`SpinnerOverlay`**：矢量 `Canvas` + 原生 UI 线程旋转加载指示器，以及包裹任意内容区块的区域加载遮罩。
- **`UndoToast`** / **`UndoToaster`**：Telegram 风格同心全圆角胶囊（左侧环形倒计时 + 整秒读数、右侧纯文字强调色撤销），保证 `onUndo` / `onCommit` 严格互斥且至多执行一次。
- **`GroupCard`** / **`GroupCardRow`**：iOS / macOS 风格分组列表容器，自动插入行间 1pt 分隔线（无需手传 `isLast`），配套标准交互/单选行组件。

## Installation

Web 会按需引入。原生应用通过 Cargo feature 选择内容：

- 默认 feature：获取补充组件。
- `live-activity`：获取补充组件和 LiveActivity（灵动岛和 Live Updates）。
- `liveactivity-only`：只获取 LiveActivity 相关能力。

### TSX / mixed NSH app

```sh
# 补充组件 + LiveActivity
nsh add github:brynnjustherenow/nsh-perform --features live-activity

# 只要补充组件
nsh add github:brynnjustherenow/nsh-perform

# 只要 LiveActivity
nsh add github:brynnjustherenow/nsh-perform --features liveactivity-only
```

### Pure Rust NSH app

```toml
[dependencies]
# 三选一：
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform" }                                              # 补充组件
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform", features = ["live-activity"] }     # 补充组件 + LiveActivity
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform", features = ["liveactivity-only"] }  # 仅 LiveActivity
```

## Quick Start

### `LiveActivity`（脱离页面驱动灵动岛）

```tsx
import { signal } from "nsh";
import {
  LiveActivityHost,
  LiveCompactLeading,
  LiveCompactTrailing,
  LiveExpandedBottom,
  LiveIsland,
  LiveLockScreen,
  LiveMinimal,
  LiveProgress,
  LiveRow,
  LiveSymbol,
  LiveText,
  startLiveActivity,
} from "nsh-perform";

// 1. 在应用根部挂载一次（零像素占位）
// <LiveActivityHost />

// 2. 在任意 store / 回调中启动，切页面后依然响应式更新
const progress = signal(0.65);

const handle = await startLiveActivity({
  activityKey: "recording:1",
  keyline: "green",
  render: () => (
    <>
      <LiveLockScreen>
        <LiveRow class="gap-3 p-4 items-center">
          <LiveSymbol name="waveform" variableValue={progress()} class="text-green-400" />
          <LiveText value="离线语音录音" class="text-sm font-semibold text-foreground" />
        </LiveRow>
      </LiveLockScreen>
      <LiveIsland>
        <LiveCompactLeading>
          <LiveSymbol name="waveform" class="text-green-400 text-sm" />
        </LiveCompactLeading>
        <LiveCompactTrailing>
          <LiveText value="00:18" class="text-xs tabular-nums text-green-400" />
        </LiveCompactTrailing>
        <LiveMinimal>
          <LiveSymbol name="waveform" class="text-green-400 text-sm" />
        </LiveMinimal>
        <LiveExpandedBottom>
          <LiveProgress value={progress()} class="accent-green-400 w-full" />
        </LiveExpandedBottom>
      </LiveIsland>
    </>
  ),
});
```

原生 iOS `.appex` 与 Android 打包配置详见 [`docs/live-activity-setup.md`](https://github.com/brynnjustherenow/nsh-perform/blob/main/docs/live-activity-setup.md)。

### `Spinner` & `SpinnerOverlay`

```tsx
import { Text, View } from "nsh";
import { Spinner, SpinnerOverlay } from "nsh-perform";

<Spinner />
<Spinner size={24} tone="primary" accessibilityLabel="Loading sessions" />
<Spinner size={14} decorative />

<SpinnerOverlay loading={loading()} label="正在加载…" class="overflow-hidden rounded-xl">
  <View class="p-4">
    <Text>Your content stays visible in context while refreshing</Text>
  </View>
</SpinnerOverlay>
```

### `UndoToaster` & `UndoToast`

```tsx
import { platform } from "nsh";
import { UndoToaster, undoToast } from "nsh-perform";

// Mount once at app root:
<UndoToaster bottomOffset={platform.desktop ? 16 : 64} />

// Trigger from anywhere:
undoToast({
  title: "您已退出此群组。",
  undoLabel: "撤销",
  timeout: 5000,
  onUndo: () => rejoinGroup(),
  onCommit: () => finalizeLeave(),
});
```

### `GroupCard` & `GroupCardRow`

```tsx
import { GroupCard, GroupCardRow } from "nsh-perform";

<GroupCard title="常规" footer="更改语言后立即生效。" dividerInset={56}>
  <GroupCardRow title="界面语言" value="简体中文" chevron onPress={() => openLanguage()} />
  <GroupCardRow title="简体中文" selected={true} onPress={() => selectLang("zh")} />
</GroupCard>
```

## Standalone Examples

Each capability has its own standalone NSH app in [`examples/`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples):

- [`examples/live-activity`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/live-activity)
- [`examples/ios-sideload`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/ios-sideload)
- [`examples/spinner`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner)
- [`examples/spinner-overlay`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner-overlay)
- [`examples/undo-toast`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/undo-toast)
- [`examples/group-card`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/group-card)

## Development & Verification

```sh
# 三种集合：补充组件、补充组件 + LiveActivity、仅 LiveActivity
for features in "" live-activity liveactivity-only; do
  cargo test --features "$features"
  cargo clippy --all-targets --features "$features" -- -D warnings
  cargo check --target wasm32-unknown-unknown --features "$features"
done

# Build standalone WebAssembly demos + docs website
cd website
npm install
npm run build:all
```

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
