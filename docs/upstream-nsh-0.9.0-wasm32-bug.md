# Upstream Bug Note: `nsh-testing 0.9.0` fails to compile on `wasm32-unknown-unknown`

## Status

- **Affected release**: `nsh` / `nsh-testing` `0.9.0` (on crates.io)
- **Upstream status**: **Already fixed on `longbridge/nsh` `main`** in [PR #5115](https://github.com/longbridge/nsh/pull/5115) (*`testing: Build Screen::chain for wasm32, which the pointer hit test now uses`*), not yet included in the `0.9.0` crates.io release.
- **Action needed**: No PR needed to `longbridge/nsh` — upgrade `nsh` once the next release (or nightly) containing PR #5115 is published.

## Reproduction

In any NSH app that links a Rust `nshm` (such as `examples/undo-toast` linking `nsh-perform`) using `nsh 0.9.0`:

```sh
nsh run --target web
```

`nsh run --target web` builds the generated web crate with `--features dev` (`nsh-platform-web/dev`), which pulls `nsh-testing = 0.9.0` into the `wasm32-unknown-unknown` build.

## Error

```text
error[E0599]: `&screen::Screen` is not an iterator
    --> nsh-testing-0.9.0/src/screen.rs:2789:14
     |
2788 |         let accessory = self
2789 |             .chain(target)
     |              ^^^^^ `&screen::Screen` is not an iterator
```

## Root Cause

In `nsh-testing 0.9.0` (`crates/nsh-testing/src/screen.rs`):

- Line 2787–2793: `Screen::hit_pointer_for` calls `self.chain(target)` unconditionally on all targets (including `wasm32`).
- Line 3128–3129: `Screen::chain` was still gated by `#[cfg(not(target_arch = "wasm32"))]`, so on `wasm32` Rust resolved `.chain(...)` against `Iterator::chain` and failed to compile.

PR #5115 removed the `#[cfg(not(target_arch = "wasm32"))]` attribute from `Screen::chain`.

## Workaround (on `nsh 0.9.0`)

Use `nsh package --target web` instead of `nsh run --target web`:

```sh
nsh package --target web
```

`nsh package --target web` compiles `nsh-platform-web/browser` without the `dev` feature (and therefore without `nsh-testing`), producing a static web bundle under `.nsh/out/` that can be served by any local HTTP server (or `nsh package --target web --run`).
