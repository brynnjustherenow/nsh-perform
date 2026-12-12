# Design & Motion Specification (`nsh-perform`)

`nsh-perform` is a personal-project supplement to `nsh-base`, providing themed, overridable components built on `nsh-core` and `nsh-base` using semantic theme tokens only (zero hardcoded hex colors).

## Semantic Token Usage

| Part | Token |
|---|---|
| `Spinner` default stroke | Inherited `currentColor` (`SpinnerTone::Inherit`) |
| `Spinner` tones | `theme().primary`, `theme().muted_foreground`, `theme().destructive` |
| `Spinner` track ring | `currentColor` at `18%` alpha |
| `SpinnerOverlay` veil & label | `theme().background` at `68%` alpha; content dimmed to `45%` opacity; caption `theme().muted_foreground` |
| `UndoToast` card surface | `theme().popover`, `theme().border`, concentric `26pt` stadium capsule (`ring`) or `rounded-xl` (`bar`), `shadow_lg` |
| `UndoToast` circular countdown | `theme().popover_foreground` ring (`28pt`, `2pt` round stroke, `12pt` inset = exact concentric center `(26, 26)`) + centered `13pt` `tabular-nums` remaining whole seconds |
| `UndoToast` typography | `theme().popover_foreground` (title), `theme().muted_foreground` (optional description) |
| `Undo` text action (default) | Borderless accent text in `theme().primary` (no button fill by default); focus ring `theme().ring`; fully overridable via `actionClass` / `actionStyle` |
| Optional close button | `theme().muted_foreground` -> hover `theme().muted` / `theme().popover_foreground`, vector `Canvas` cross (`×`), focus ring `theme().ring` |
| Optional bottom countdown bar (`progressVariant="bar"`) | Track `theme().muted`, fill `theme().primary` |

## Platform Targets

- **Desktop & Web (pointer)**: `UndoToaster` anchors `bottomRight` by default (360pt card, 16pt inset, swipe right). Compact padding with subtle opacity hover washes and `focus-visible` outlines.
- **Mobile (iOS & Android)**: `UndoToaster` anchors `bottomCenter` (full width up to 480pt, `safeArea().bottom + bottomOffset`, swipe down). Undo and optional close buttons expand touch targets via `hit_slop` to meet ≥44pt touch guidelines.
- **Terminal (TUI)**: `Spinner` & `SpinnerOverlay` render braille frames (`⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`, static `◌` when paused or reduced motion); `UndoToaster` / `UndoToast` renders a single compact status-line row with `[5s]` countdown prefix and accent Undo action.

## Motion Inventory

| State change | Tool & Tokens | Reduced motion (`reduce_motion()`) |
|---|---|---|
| `Spinner` / `SpinnerOverlay` rotation | `Animation::timing(&angle, 360.0, Timing::new(duration, Easing::Linear)).looped(None)` bound with `bind_rotate` (default `850ms`, UI thread, 0 redraws/frame). TUI: `80ms` braille interval. | Stopped at static 270° arc (`0°`); TUI shows static `◌` with no timer. |
| `SpinnerOverlay` content dim | `transition_opacity().duration(180.0)` (`fast`) between `1.0` and `0.45`. | Instant opacity switch (`!reduce_motion()`). |
| `UndoToast` enter / exit | `nsh_base::Toast` `startingClass="opacity-0 translate-y-2"`, `endingClass="opacity-0 scale-95"`, `transition_all().duration(200.0)`. Exiting toasts immediately set `pointerEvents="none"`. | Instant mount/unmount (no transition displacement). |
| `UndoToast` stack reflow & expand | `nsh_base::ToastStack` critically damped springs (`ToastMotion`, `200ms`). | Snaps immediately (`ToastStack` honors `reduce_motion()`). |
| `UndoToast` swipe to dismiss | `nsh_base::Toast` 1:1 pointer tracking (`swipingClass="transition-none"`), `200ms` release settle. | Same 1:1 tracking while dragged, snaps on release. |
| `UndoToast` circular countdown ring (`ring`) | `Canvas` arc start angle bound to `AnimatedValue` (`Painter::arc(..., &ring_start, ...)`) + opacity fade-out at 0; updated in place on `50ms` ticks (0 canvas op rebuilds, 0 layout passes, instant pause on hover/touch); whole-second text updates at 1 Hz only. | Identical direct angle update without spring/overshoot. |
| `UndoToast` bar countdown (`bar`) | `AnimatedValue` bound to `TransformKind::ScaleX` with `origin_left()` updated in place on `50ms` ticks. | Identical direct `ScaleX` update. |
| `Undo` text action hover & press | `transition_all().duration(150.0)`: hover `opacity(0.8)`, active `opacity(0.6)` + `scale(0.97)`. | Opacity feedback preserved; active scale stays `1.0`. |
