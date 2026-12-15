# Live Activity Native Setup (iOS ActivityKit & Android Live Updates)

`nsh-perform` (`feature = "live-activity"`, or `"liveactivity-only"` for LiveActivity
without the supplementary components) compiles your declarative NSH components into the
[`liveactivity`](https://crates.io/crates/liveactivity) v2 layout contract
(`activitykit` on iOS, `liveupdate` on Android) and falls back to the built-in
interactive `SimulatorBackend` on Web (`wasm32`) and Desktop previews.

## 1. Enable the feature

### TSX / Mixed NSH app

```sh
nsh add github:brynnjustherenow/nsh-perform --features live-activity
```

Or in `nsh.json`:

```json
{
  "dependencies": {
    "nsh-perform": {
      "github": "brynnjustherenow/nsh-perform",
      "features": ["live-activity"]
    }
  }
}
```

### Pure Rust NSH app

```toml
[dependencies]
nsh-perform = { git = "https://github.com/brynnjustherenow/nsh-perform", features = ["live-activity"] }
```

Use `liveactivity-only` instead of `live-activity` to get LiveActivity without the
supplementary components (`Spinner`, `UndoToast`, `GroupCard`).

`nsh-perform` automatically contributes `NSSupportsLiveActivities = true` to
iOS `Info.plist` via `[package.metadata.nsh.features.live-activity.ios.infoPlist]`.

---

## 2. iOS Setup (Dynamic Island, Lock Screen, StandBy, Watch & CarPlay)

Apple requires every app that displays Live Activities to embed a **Widget Extension**
(`.appex`) inside `PlugIns/` linking `activitykit`'s `ActivityKitWidget` SwiftPM product.

1. Locate the `activitykit` Swift package already fetched by Cargo:
   ```sh
   cargo metadata --format-version 1 \
     | jq -r '.packages[] | select(.name == "activitykit") | .manifest_path'
   ```
   The `swift/` directory next to that `Cargo.toml` is the local Swift package.
2. Create a minimal Widget Extension target (iOS 16.1+ deployment target) linking
   `ActivityKitWidget` with one Swift file:
   ```swift
   import ActivityKitWidget
   import SwiftUI
   import WidgetKit

   @main
   struct LiveActivityWidgets: WidgetBundle {
       var body: some Widget {
           ActivityKitLayoutWidget()
       }
   }
   ```
3. In the Widget Extension's `Info.plist`, declare contract version `2`:
   ```xml
   <key>NSExtension</key>
   <dict>
     <key>NSExtensionPointIdentifier</key>
     <string>com.apple.widgetkit-extension</string>
   </dict>
   <key>ActivityKitLayout</key>
   <integer>2</integer>
   ```
   Optional keys:
   - `ActivityKitAppGroup`: App Group ID when using `writeLiveActivityImage` + `<Image file="..." />`.
   - `ActivityKitSmallFamily`: `true` to render `<Small>` on Apple Watch Smart Stack (iOS 18+) and CarPlay (iOS 26+).
4. Build the `.appex` for device and simulator, then declare it in your NSH app's `nsh.json`:
   ```json
   {
     "ios": {
       "infoPlist": {
         "NSSupportsLiveActivities": true
       },
       "extensions": [
         {
           "path": "ios/build/iphoneos/LiveActivityWidget.appex",
           "simulatorPath": "ios/build/iphonesimulator/LiveActivityWidget.appex"
         }
       ]
     }
   }
   ```
5. For interactive `<Button>` and `<Toggle>` actions on iOS 17.2+, also link
   `ActivityKitIntent` in the iOS app target (see
   [`liveactivity-rs/docs/ios-setup.md`](https://github.com/1eedaegon/liveactivity-rs/blob/main/docs/ios-setup.md)).

---

## 3. Android Setup (Live Updates / Ongoing Notifications)

On Android (API 26+; Live Update promotion on Android 16 / API 36+):

1. Download `liveupdate-android-0.12.3.aar` from
   [`liveupdate-rs` releases](https://github.com/1eedaegon/liveupdate-rs/releases)
   and place it in your project (e.g. `android/libs/liveupdate-android-0.12.3.aar`).
2. Reference it in `nsh.json` under `android.libraries` (together with Kotlin stdlib):
   ```json
   {
     "android": {
       "targetSdk": 36,
       "libraries": [
         "android/libs/liveupdate-android-0.12.3.aar"
       ]
     }
   }
   ```
3. Request notification permission at runtime via `requestLiveActivityPermissions("notifications")`
   and call `syncLiveActivityEvents()` when resuming the app to drain queued taps.

---

## 4. Web (`wasm32`) & Desktop Simulator

- **Web (`wasm32`)**: Always routes to the built-in `SimulatorBackend` (zero `wasm-bindgen`, zero panics).
- **Desktop (`macos` / `windows` / `linux`)**:
  - Defaults to `liveactivity`'s `UnsupportedBackend` (returns `UNSUPPORTED_PLATFORM` error event without panicking).
  - Mounting `<LiveActivityPreview />` or calling `setLiveActivitySimulatorMode(true)` automatically activates the interactive Dynamic Island & Lock Screen simulator.
