---
title: LiveActivity
subtitle: Drive the Dynamic Island by writing TSX components
description: Write the iOS Dynamic Island, Lock Screen, StandBy, and Android Live Updates with NSH declarative components and Tailwind classes, mounted detached from any page while staying reactive; WASM and desktop automatically use the built-in interactive simulator.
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

  // 1. Mount once at the app root (zero visual footprint, never unmounted on page navigation)
  // live_activity_host()

  // 2. Start a Live Activity detached from any page from any store / background service
  let status = signal(SharedString::from("Recording"));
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
                                  .on_press(|| { /* stop recording */ })
                                  .child(live_text().value("Stop").class("text-xs font-semibold text-white")),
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

  // End, automatically disposing the reactive root detached from any page
  handle.end(Some(LiveEndPolicy::Immediate));
---

## Why a "detached" functional authoring style?

The lifecycle of the iOS Dynamic Island and Live Activities (Lock Screen / StandBy / Android Live Updates) belongs to **the task itself** (recording, delivery, timers, transcription, upload), not to any single `<Page>`.

Once the `live-activity` Cargo feature is enabled, all components and imperative functions are exported directly from `"nsh-perform"` (all named `Live*`, with zero naming collisions with `nsh`'s `View` / `Text` / `Button`):

1. Mount `<LiveActivityHost />` once at the app root (or mount `<LiveActivityPreview />`, which automatically embeds the Host, directly in development and web previews);
2. Call **`startLiveActivity({ activityKey, render: () => ... })`** from any business store, event callback, or background task;
3. The component tree returned by `render` is **never mounted into any page view**, but is hosted by an isolated NSH reactive root — the `signal`, `computed`, and `effect` inside keep reacting after page navigation;
4. Value or text-only changes automatically take the lightweight `update_layout` path (supporting rolling digits via `contentTransition="numericText"`), `replace_layout` is hot-switched automatically only when the node structure changes, and the reactive root is disposed automatically after `handle.end()` is called;
5. An activity outlives the app that started it: when the app is killed while one shows, the system goes on drawing it. Call `endLiveActivity(key, "immediate")` once at startup for each of your keys, which ends what an earlier run left; a start under a key that is still taken ends what is shown under it and starts over.

## Components & Primitives

`live-activity` provides a declarative TSX / Rust component system that maps one-to-one onto the ActivityKit Contract v2, divided by responsibility into five categories — **hosting & containers**, **regions**, **layout primitives**, **content & indicator primitives**, and **interactive primitives** — all sharing one set of conditional rendering, transitions, and accessibility attributes.

### 1. Hosting, Preview & Container Components

| Component | Role | Core props & behavior |
| --- | --- | --- |
| `LiveActivityHost` | Zero-footprint host at the app root | No props. Mounted at the app root (e.g. beside `<UndoToaster />`), with zero width/height and no event interception, dedicated to running the page-detached reactive subtrees registered by `startLiveActivity`, never unmounted across routes. |
| `LiveActivityPreview` | Built-in interactive simulator | `activityKey?`, `mode` (`"compact" \| "minimal" \| "expanded" \| "lockScreen"`, default `"compact"`), `showControls` (default `true`), `embedHost` (default `true`, automatically embedded when no external Host is mounted). Supports switching between every presentation, simulating `Stale` / `StandBy`, tapping buttons/toggles directly to deliver callbacks, and inspecting the live JSON. |
| `LiveActivity` | Optional inline declarative container | Binds the activity lifecycle directly to the current component's mount/unmount. Supports `activityKey`, `active` (default `true`), `background`, `keyline`, `url`, `endPolicy`, `fallback`, `staleAt`, `relevance`, `pushToken`, `transient`, `androidVisibility`, `simulator`, plus the `onStateChange` / `onAction` / `onError` / `onPushToken` events. |

### 2. Region Components

iOS ActivityKit splits a single Live Activity into multiple platform presentation slots; compose the corresponding region components directly inside `render`:

| Region component | Displayed at | Constraints & notes |
| --- | --- | --- |
| `LiveLockScreen` | Lock Screen banner / Notification Center / Android Live Updates | **Required region**; every Live Activity must contain one `LiveLockScreen`. |
| `LiveIsland` | Overall Dynamic Island container | Wraps the 7 Dynamic Island sub-regions below, and configures island-level options: `expandedMargin`, `compactLeadingMargin`, `compactTrailingMargin`, `minimalMargin` (0–64 pt), `leadingPriority` / `trailingPriority` / `centerPriority` / `bottomPriority` (0–100), `leadingBelowIfTooWide`, `trailingBelowIfTooWide`. |
| `LiveCompactLeading` | Leading side of the Compact Dynamic Island | Left half of the pill when a single activity is active, **max 3 nodes**, no interactive controls. |
| `LiveCompactTrailing` | Trailing side of the Compact Dynamic Island | Right half of the pill when a single activity is active, **max 3 nodes**, no interactive controls. |
| `LiveMinimal` | Minimal circular badge | Standalone dot region when multiple activities coexist, **max 3 nodes**, no interactive controls. |
| `LiveExpandedLeading` | Leading side of the Expanded Dynamic Island | Left region after long-pressing the Dynamic Island to expand, max 12 nodes, supports interactive controls. |
| `LiveExpandedTrailing` | Trailing side of the Expanded Dynamic Island | Right region after long-pressing the Dynamic Island to expand, max 12 nodes, supports interactive controls. |
| `LiveExpandedCenter` | Center of the Expanded Dynamic Island | Centered title region directly below the camera, max 12 nodes. |
| `LiveExpandedBottom` | Bottom of the Expanded Dynamic Island | Full-width bottom region in the expanded state (usually holding progress bars and action button rows), max 12 nodes, supports interactive controls. |
| `LiveSmall` | Small activity family | Optional. For Apple Watch Smart Stack (iOS 18+) and CarPlay (iOS 26+). |

### 3. Layout Primitives

| Primitive | SwiftUI counterpart | Core props | Description |
| --- | --- | --- | --- |
| `LiveRow` | `HStack` | `class`, `spacing` (0–64 pt), `alignment` (`"top" \| "center" \| "bottom" \| "firstTextBaseline" \| "lastTextBaseline"`), `background`, `cornerRadius`, `opacity`, `frameAlignment` | Lays out 1–12 child nodes horizontally; supports extracting spacing and alignment automatically from the Tailwind `gap-*` and `items-*` classes. |
| `LiveCol` | `VStack` | `class`, `spacing` (0–64 pt), `alignment` (`"leading" \| "center" \| "trailing"`), `background`, `cornerRadius`, `opacity`, `frameAlignment` | Lays out 1–12 child nodes vertically; likewise supports Tailwind `gap-*`, `items-*`, `p-*`, and other classes. |
| `LiveZStack` | `ZStack` | `class`, `alignment` (two-dimensional 9-grid, e.g. `"center"` / `"topLeading"` / `"bottomTrailing"`), `background`, `cornerRadius`, `opacity` | Layered overlay container (often used for badge bases and circular icon backgrounds + SVG Path). |
| `LiveSpacer` | `Spacer` | `minLength` (0–256 pt) | Flexibly fills the remaining space inside a `LiveRow` or `LiveCol`. |
| `LiveDivider` | `Divider` | `class` | Hairline separator; supports adjusting opacity or tint through `class`. |

### 4. Content & Indicator Primitives

| Primitive | Core props | Description |
| --- | --- | --- |
| `LiveText` | `value` (required), `class`, `font` (system text style, e.g. `"headline"` / `"caption"`, mutually exclusive with `size`), `size` (6–96 pt), `weight`, `design` (`"default" \| "rounded" \| "serif" \| "monospaced"`), `fontFamily`, `monospacedDigit`, `color`, `lineLimit` (1–10), `minimumScaleFactor` (0.1–1.0), `textAlign`, `contentTransition` (`"numericText" \| "numericTextDown" \| "opacity" \| "interpolate" \| "identity"`), `dynamic` (default `true`) | Text primitive. Reactive `value` changes automatically take the lightweight `update_layout` path; static labels can set `dynamic={false}` to inline the literal directly, not consuming the limit of 32 dynamic value slots. |
| `LiveSymbol` | `name` (required, SF Symbol name), `class`, `rendering` (`"monochrome" \| "hierarchical" \| "palette" \| "multicolor"`), `variableValue` (`0.0..=1.0`), `color`, `size`, `weight`, `contentTransition` | Native SF Symbols vector icon; `variableValue` drives variable icons such as waveforms, signal bars, and volume in real time. |
| `LiveImage` | `asset` or `file`, `resizable` (default `true`), `contentMode` (`"fit" \| "fill"`), `class` | Bitmap display: `asset` reads from the Widget Extension's Asset Catalog; `file` reads dynamic images written to the App Group through `writeLiveActivityImage(name, png)`. |
| `LivePath` | `d` (required, SVG path, ≤ 512 bytes), `width` (default `24`), `height` (default `24`), `stroke` (0.5–16 pt, solid fill when omitted), `class`, `color` | Custom vector icon supporting the `M L H V C S Q T Z` commands, drawn directly as vectors in both the real-device Widget and the simulator. |
| `LiveProgress` | `value` (`0.0..=1.0`), `kind` (`"linear" \| "circular"`, default `"linear"`), `class`, `tint` | Linear progress bar or circular progress indicator (`kind="circular"` fits well inside `LiveMinimal`). |
| `LiveGauge` | `value`, `min` (default `0`), `max` (default `1`), `kind` (`"linear" \| "circular"`), `class`, `tint` | Gauge component with upper and lower bounds, suited to displaying speed, battery level, temperature, or completion. |
| `LiveTimer` | `start`, `end` (Unix millisecond timestamps, must satisfy `end > start`), `countsDown` (default `true` counts down, `false` counts up), `class`, `font`, `color` | Maps to the system `timerText`, ticking natively and autonomously on the Lock Screen and Dynamic Island under iOS / Android, **still keeping exact time with zero wake-up power cost after the App enters the background or is suspended**, with monospaced digits (`monospacedDigit`) enabled automatically by default. |

### 5. Interactive Primitives

> Interactive controls may only be placed inside the `LiveLockScreen` and `LiveExpanded*` regions (the Compact and Minimal Dynamic Island are non-interactive by system limitation).

| Primitive | Core props & callbacks | Description |
| --- | --- | --- |
| `LiveButton` | `actionId` (required, matching `^[A-Za-z0-9][A-Za-z0-9._:-]{0,63}$`), `buttonStyle` (`"automatic" \| "bordered" \| "borderedProminent" \| "plain"`), `tint`, `class`, `onPress`, `children` | Tappable action button (iOS 17.2+, Android notification actions, and the built-in simulator can all trigger `onPress` and the activity-level `onAction` directly). |
| `LiveToggle` | `actionId` (required), `checked` (required boolean), `tint`, `class`, `onChange` (receives `{ value: { checked } }`), `children` | Interactive switch control; `checked` changes are synced incrementally and automatically. |
| `LiveLink` | `url` (required, RFC 3986 URI, e.g. `"myapp://order/42"`), `class`, `children` | Deep-link wrapper; tapping opens the main App directly and passes the target route URL through. |

### 6. Shared Conditional Rendering, Transitions & Accessibility Attributes

Most layout, content, and interactive primitives ship with the following shared attributes, letting view state be switched declaratively on the native side without frequently triggering a rebuild of the whole tree:

| Attribute | Type | Description |
| --- | --- | --- |
| `when` / `unless` | `boolean` | Declarative conditional visibility (shown when `when={true}`, hidden when `unless={true}`), driven by dynamic-value boolean slots, without rebuilding the layout tree on toggle. |
| `ifStale` | `boolean` | Render only after the activity goes stale past `staleAt` (`true`) or only while fresh (`false`). |
| `ifFullscreen` | `boolean` | Render only in the iOS StandBy landscape fullscreen standby mode (`true`) or only in the regular card state (`false`). |
| `transition` | `"opacity" \| "slide" \| "moveTop" \| "moveBottom" \| "moveLeading" \| "moveTrailing" \| "pushTop" \| "pushBottom" \| "pushLeading" \| "pushTrailing"` | Enter/exit animation applied when `when` / `unless` toggles. |
| `sensitive` | `boolean` | Marks the content as privacy-sensitive; the system automatically redacts and protects it while the iPhone Lock Screen is not unlocked. |
| `accessibilityLabel` / `accessibilityValue` / `accessibilityHint` / `accessibilityHidden` | `string` / `boolean` | Full VoiceOver / TalkBack accessibility semantics. |

## Style Translation

- Under the hood, **`nsh_core::tailwind`** is reused directly to parse `class` strings (no second hand-written parser), reading `nsh_base::theme()` and the app's custom `tokens()` in light and dark contexts respectively to generate ActivityKit `Color::adaptive(light, dark)` automatically;
- The style table is deduplicated and merged automatically to satisfy ActivityKit's contract limits of **24 style slots** and **32 dynamically bound values**, and is strictly validated by `activitykit::contract::Validate` before being sent to the native backend;
- Tailwind classes unsupported by ActivityKit (such as `shadow-*`, `border-*`, `rotate-*` / `scale-*`, or typos) emit a warning through `log::warn!` and are safely ignored without interrupting rendering.

| Category | Supported Tailwind class examples | Maps to |
| --- | --- | --- |
| Typography & text | `text-xs`..`text-4xl`, `font-medium`..`font-black`, `font-mono` / `font-serif`, `tabular-nums`, `text-center`, `line-clamp-2` | `size`, `weight`, `design`, `monospaced_digit`, `alignment`, `line_limit` |
| Color & semantic tokens | `text-foreground`, `text-muted-foreground`, `text-green-400`, `bg-card`, `bg-orange-500/20`, `accent-primary`, `dark:*` | `color`, `background`, `tint` (different light/dark values are converted automatically to `Color::adaptive`) |
| Spacing & sizing | `p-*`, `px-*`, `py-*`, `pt-*`, `w-*`, `h-*`, `w-full`, `flex-1`, `rounded-*`, `opacity-*` | `padding`, `frame`, `corner_radius`, `opacity` |
| Stack container hints | `gap-*`, `items-start` / `items-center` / `items-end` | Passed through automatically to `LiveRow` / `LiveCol` as `spacing` and `alignment` |

## Imperative API

### Starting & Handles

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
handle.id;          // Activity ID assigned by the native backend or simulator
handle.json();      // Exports the current Contract v2 JSON in simulator mode
await handle.end("immediate");
```

### Service & Simulator Helpers

| Function | Description |
| --- | --- |
| `startLiveActivity(options)` | Starts a reactive Live Activity detached from any page and returns `Promise<JsLiveActivityHandle>`. |
| `endLiveActivity(activityKey, policy?)` | Ends what is shown under `activityKey`: the activity this app started with it, and any the platform still shows under it, such as one a previous run of the app left behind. Call it once at startup for each of your keys. `policy`: `"default" \| "immediate"`. |
| `liveActivityCapabilities()` | Queries the current platform, backend name, and whether layouts and interactive actions are supported. |
| `liveActivityPermissions()` | Queries the system Live Activities / notification permission state. |
| `requestLiveActivityPermissions(kind?)` | Requests system permission (`"liveActivities" \| "notifications" \| "liveUpdatePromotion"`). |
| `openLiveActivityPromotionSettings()` | Opens the Android 16+ Live Update promotion settings page. |
| `writeLiveActivityImage(name, png)` | Writes PNG bytes to the shared container for `<LiveImage file={name} />`. |
| `listLiveActivities()` | Lists summaries of the currently active or tracked Live Activities. |
| `syncLiveActivityEvents()` | Flushes the pending native event queue (used for Android notification action receipts). |
| `setLiveActivitySimulatorMode(enabled)` | Manually toggles the built-in interactive simulator on desktop (`wasm32` is always on by default). |
| `inspectLiveActivityJson(activityKey?)` | Reads the full ActivityKit v2 JSON of the specified or latest simulated activity. |
| `setLiveActivitySimulatedStale(activityKey, stale)` | Toggles the stale state in the simulator, used to verify `ifStale` branch rendering. |

## Platform & Simulator Strategy

| Platform | Default backend | Behavior |
| --- | --- | --- |
| iOS 16.1+ / iPadOS 17+ | `liveactivity` (`ActivityKitBackend`) | Real-device Dynamic Island, Lock Screen, StandBy, Apple Watch, CarPlay (requires packaging and embedding `LiveActivityWidget.appex`) |
| Android 8+ / 16+ | `liveactivity` (`LiveUpdateBackend`) | Ongoing notification / Android 16 Live Updates |
| Web (`wasm32`) | Built-in `SimulatorBackend` | Automatically enables the real-time interactive simulator (no `wasm-bindgen` needed) |
| Desktop (`macOS` / `Windows` / `Linux`) | `UnsupportedBackend` / simulator | Returns the `UNSUPPORTED_PLATFORM` error event by default (never panics); mounting `<LiveActivityPreview />` or calling `setLiveActivitySimulatorMode(true)` switches to the interactive simulator automatically |

See the repository's [`docs/live-activity-setup.md`](https://github.com/brynnjustherenow/nsh-perform/blob/main/docs/live-activity-setup.md) for the native iOS `.appex` and Android `.aar` integration steps, and [`examples/ios-sideload`](https://github.com/brynnjustherenow/nsh-perform/tree/main/examples/ios-sideload) for a quick real-device self-signed verification project.
