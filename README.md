# nsh-perform

[简体中文](README.zh-CN.md)

**Drive the Dynamic Island by writing TSX components** — a standalone Rust `nshm` extension library centered on **LiveActivity** that also supplements [`nsh-base`](https://github.com/longbridge/nsh) with everyday high-frequency components, for [Native Shell (NSH)](https://nsh.dev) apps, supporting both **TSX** and **Rust**.

- **Docs & live interactive demos**: https://brynnjustherenow.github.io/nsh-perform/
- **GitHub repository**: https://github.com/brynnjustherenow/nsh-perform

## Core Capabilities

- **`LiveActivity` / Dynamic Island component set** (`feature = "live-activity"`, or `"liveactivity-only"` for it alone): built on `activitykit` / `liveactivity`, it composes the iOS Dynamic Island, Lock Screen, StandBy, Apple Watch / CarPlay, and Android Live Updates with declarative NSH components and Tailwind classes. `startLiveActivity({ activityKey, render: () => ... })` mounts detached from any page while keeping NSH reactivity, reuses `nsh_core::tailwind` directly to generate light/dark adaptive colors automatically, and ships a built-in interactive simulator on WASM and desktop (`<LiveActivityPreview />`).

## Supplementary Components (built on `nsh-base`)

- **`Spinner`** / **`SpinnerOverlay`**: a vector `Canvas` loading indicator rotated on the native UI thread, and a content-block loading overlay that wraps any content block.
- **`UndoToast`** / **`UndoToaster`**: a Telegram-style concentric fully-rounded capsule (circular countdown ring + whole-second readout on the left, plain-text accent-colored Undo on the right), guaranteeing that `onUndo` / `onCommit` are strictly mutually exclusive and run at most once.
- **`GroupCard`** / **`GroupCardRow`**: an iOS / macOS-style grouped list container that automatically inserts 1pt dividers between rows (no manual `isLast`), with matching standard interactive / single-select row components.

## Installation

On the web, an app bundles only the components it imports. A native app gets what its Cargo features select:

- Default features: the supplementary components.
- `live-activity`: the supplementary components and LiveActivity (Dynamic Island and Live Updates).
- `liveactivity-only`: LiveActivity only.

### TSX / mixed NSH app

```sh
# The supplementary components and LiveActivity
nsh add github:brynnjustherenow/nsh-perform --features live-activity

# The supplementary components alone
nsh add github:brynnjustherenow/nsh-perform

# LiveActivity alone
nsh add github:brynnjustherenow/nsh-perform --features liveactivity-only
```

### Pure Rust NSH app

```toml
[dependencies]
# Pick one:
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform" }                                              # supplementary components
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform", features = ["live-activity"] }     # + LiveActivity
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform", features = ["liveactivity-only"] }  # LiveActivity only
```

## Quick Start

### `LiveActivity` (driving the Dynamic Island detached from any page)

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

// 1. Mount once at the app root (zero visual footprint)
// <LiveActivityHost />

// 2. Start from any store / callback; still updates reactively after navigating to another page
const progress = signal(0.65);

const handle = await startLiveActivity({
  activityKey: "recording:1",
  keyline: "green",
  render: () => (
    <>
      <LiveLockScreen>
        <LiveRow class="gap-3 p-4 items-center">
          <LiveSymbol name="waveform" variableValue={progress()} class="text-green-400" />
          <LiveText value="Offline voice recording" class="text-sm font-semibold text-foreground" />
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

See [`docs/live-activity-setup.md`](https://github.com/brynnjustherenow/nsh-perform/blob/main/docs/live-activity-setup.md) for native iOS `.appex` and Android packaging configuration.

### `Spinner` & `SpinnerOverlay`

```tsx
import { Text, View } from "nsh";
import { Spinner, SpinnerOverlay } from "nsh-perform";

<Spinner />
<Spinner size={24} tone="primary" accessibilityLabel="Loading sessions" />
<Spinner size={14} decorative />

<SpinnerOverlay loading={loading()} label="Loading…" class="overflow-hidden rounded-xl">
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
  title: "You have left this group.",
  undoLabel: "Undo",
  timeout: 5000,
  onUndo: () => rejoinGroup(),
  onCommit: () => finalizeLeave(),
});
```

### `GroupCard` & `GroupCardRow`

```tsx
import { GroupCard, GroupCardRow } from "nsh-perform";

<GroupCard title="General" footer="Changes take effect immediately after switching the language." dividerInset={56}>
  <GroupCardRow title="Interface Language" value="Simplified Chinese" chevron onPress={() => openLanguage()} />
  <GroupCardRow title="Simplified Chinese" selected={true} onPress={() => selectLang("zh")} />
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
# The three sets: the supplementary components, with LiveActivity, and LiveActivity alone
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
