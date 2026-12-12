# nsh-perform

基于个人项目需求对 [`nsh-base`](https://github.com/longbridge/nsh) 的独立补充组件库（Rust `nshm`），面向 [Native Shell (NSH)](https://nsh.dev) 应用，同时支持 **TSX** 与 **Rust**。

- **文档与在线交互演示**：https://brynnjustherenow.github.io/nsh-perform/
- **GitHub 仓库**：https://github.com/brynnjustherenow/nsh-perform

包含组件（均可按 Cargo feature 裁剪，默认全开）：

- **`Spinner`** / **`SpinnerOverlay`**（`spinner`）：矢量 `Canvas` + 原生 UI 线程旋转加载指示器，以及包裹任意内容区块的区域加载遮罩。
- **`UndoToast`** / **`UndoToaster`**（`undo-toast`）：Telegram 风格同心全圆角胶囊（左侧环形倒计时 + 整秒读数、右侧纯文字强调色撤销），保证 `onUndo` / `onCommit` 严格互斥且至多执行一次。
- **`GroupCard`** / **`GroupCardRow`**（`group-card`）：iOS / macOS 风格分组列表容器，自动插入行间 1pt 分隔线（无需手传 `isLast`），配套标准交互/单选行组件。
- **`LiveActivity` / 灵动岛组件集**（`live-activity`，按需开启）：基于 `activitykit` / `liveactivity` 的灵动岛与实时活动声明式组件（`LiveLockScreen`、`LiveIsland`、`LiveRow`、`LiveText`、`LiveSymbol`、`LiveProgress`、`LiveButton`、`LiveToggle` 等），支持通过 `startLiveActivity({ render: () => ... })` 脱离页面挂载并保持 NSH 响应式更新，直接复用 `nsh_core::tailwind` 翻译样式，WASM 与桌面端自动走内置交互模拟器（`<LiveActivityPreview />`）。

一个额外的功能api （需要显示指定feature）：
- **`live-activity`** : 通过统一接口接入灵动岛（ios/macos）以及 即时通知（android） 
## Installation

### TSX / mixed NSH app

```sh
# From GitHub
nsh add github:brynnjustherenow/nsh-perform

# Optional Cargo features (all enabled by default)
nsh add github:brynnjustherenow/nsh-perform --features spinner,undo-toast
```

### Pure Rust NSH app

```toml
[dependencies]
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform" }
```

## Components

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

Each component has its own standalone NSH app in [`examples/`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples):

- [`examples/spinner`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner)
- [`examples/spinner-overlay`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner-overlay)
- [`examples/undo-toast`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/undo-toast)
- [`examples/group-card`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/group-card)

## Development & Verification

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo check --no-default-features --features spinner
cargo check --no-default-features --features undo-toast
cargo check --no-default-features --features group-card

# Build standalone WebAssembly demos + docs website
cd website
npm install
npm run build:all
```

## License

Dual-licensed under Apache-2.0 or MIT.
