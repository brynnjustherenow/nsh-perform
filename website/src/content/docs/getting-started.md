---
title: Installation & Configuration
description: Add nsh-perform from GitHub in a TSX or pure Rust Native Shell app and enable LiveActivity and the supplementary components.
group: start
order: 1
---

`nsh-perform` is a standalone Rust **nshm** extension library centered on **LiveActivity (driving the Dynamic Island by writing TSX components)** that also supplements [`nsh-base`](https://github.com/longbridge/nsh) with everyday high-frequency components. All components and bridge logic are implemented in Rust with `.d.ts` TypeScript declarations generated automatically, so **TSX apps and pure Rust apps share the same native implementation**.

Source repository: [github.com/brynnjustherenow/nsh-perform](https://github.com/brynnjustherenow/nsh-perform)

## Install in a TSX / Mixed App

```sh
# The supplementary components and LiveActivity (Dynamic Island / Lock Screen Live Activities)
nsh add github:brynnjustherenow/nsh-perform --features live-activity

# The UI supplementary components alone (Spinner / UndoToast / GroupCard)
nsh add github:brynnjustherenow/nsh-perform

# LiveActivity alone
nsh add github:brynnjustherenow/nsh-perform --features liveactivity-only
```

## Install in a Pure Rust App

```toml
[dependencies]
# Pick one:
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform" }                                              # supplementary components
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform", features = ["live-activity"] }     # + LiveActivity
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform", features = ["liveactivity-only"] }  # LiveActivity only
```

## Cargo Features

On the web, an app bundles only the components it imports. A native app gets what its Cargo features select:

| Cargo features | Supplementary components | LiveActivity |
| --- | --- | --- |
| none | ✓ | — |
| `live-activity` | ✓ | ✓ |
| `liveactivity-only` | — | ✓ |

- Supplementary components: `Spinner`, `SpinnerOverlay`, `SpinnerTone`, `UndoToast`, `UndoToaster`, `UndoToastOptions`, `UndoProgressVariant`, `undoToast`, `triggerUndoToast`, `commitUndoToast`, `cancelUndoToast`, `flushUndoToasts`, `GroupCard`, `GroupCardRow`
- LiveActivity: `startLiveActivity`, `LiveActivityHost`, `LiveActivityPreview`, `LiveActivity`, `LiveLockScreen`, `LiveIsland`, `LiveCompactLeading`/`Trailing`, `LiveMinimal`, `LiveExpanded*`, `LiveSmall`, `LiveRow`/`LiveCol`/`LiveZStack`/`LiveSpacer`/`LiveDivider`, `LiveText`/`LiveSymbol`/`LiveImage`/`LivePath`/`LiveProgress`/`LiveGauge`/`LiveTimer`, `LiveButton`/`LiveToggle`/`LiveLink`, and the service / simulator functions

## Theme & Style Overrides

All components (including the `LiveActivity` Tailwind style translator) consume `nsh_base::theme()` semantic tokens (`popover`, `popover-foreground`, `primary`, `muted`, `muted-foreground`, `border`, `destructive`, `ring`) with **zero hardcoded color values**, and automatically follow light/dark mode and the app's own `nsh.json` theme configuration.

- In `LiveActivity`, semantic tokens and `dark:*` are compiled automatically into native ActivityKit `Color::adaptive(light, dark)`;
- In the supplementary UI components, every component supports overriding both the root element's `class` / `style` and each part's `*Class` / `*Style` (such as `actionClass`, `cardClass`, `overlayClass`, `dividerClass`).

## Standalone Example Sources

Every capability in the repository's [`examples/`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples) directory has a fully standalone NSH example project:

- [`examples/live-activity`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/live-activity) (Web / Desktop interactive Dynamic Island simulator)
- [`examples/ios-sideload`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/ios-sideload) (minimal iOS real-device self-signed verification app, including `LiveActivityWidget.appex` and a manual IPA build Workflow)
- [`examples/spinner`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner)
- [`examples/spinner-overlay`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/spinner-overlay)
- [`examples/undo-toast`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/undo-toast)
- [`examples/group-card`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/group-card)
