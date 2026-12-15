//! The supplementary components, with and without LiveActivity: the tests
//! need `Spinner`, `UndoToast` and `GroupCard`, which `liveactivity-only`
//! leaves out (`live-activity-only.rs` has that set).

#![cfg(not(feature = "liveactivity-only"))]

use std::time::{Duration, SystemTime};

use nsh_base::button;
use nsh_core::element::declarations;
use nsh_core::platform::{Idiom, Os};
use nsh_core::prelude::*;
use nsh_engine::{Clock, EngineConfig, Environment, Points, Root, Size};
use nsh_perform::{
    SpinnerTone, UndoProgressVariant, UndoToastOptions, cancel_undo_toast, commit_undo_toast,
    flush_undo_toasts, group_card, group_card_row, show_undo_toast, spinner, spinner_overlay,
    undo_toast, undo_toaster,
};
use nsh_testing::Headless;

fn desktop_config<C: Component<Props = ()> + 'static>() -> EngineConfig {
    let environment = Environment {
        os: Os::MacOs,
        idiom: Idiom::Desktop,
        ..Environment::default()
    };
    EngineConfig {
        viewport: Size::new(Points(1024.0), Points(768.0)),
        environment,
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(nsh_testing::windowed_root::<C>())
    }
}

fn terminal_config<C: Component<Props = ()> + 'static>(reduce_motion: bool) -> EngineConfig {
    let environment = Environment {
        os: Os::Linux,
        idiom: Idiom::Terminal,
        reduce_motion,
        ..Environment::default()
    };
    EngineConfig {
        viewport: Size::new(Points(640.0), Points(480.0)),
        environment,
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(Root::of::<C>())
    }
}

fn mobile_config<C: Component<Props = ()> + 'static>() -> EngineConfig {
    let environment = Environment {
        os: Os::Ios,
        idiom: Idiom::Phone,
        ..Environment::default()
    };
    EngineConfig {
        viewport: Size::new(Points(390.0), Points(844.0)),
        environment,
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(Root::of::<C>())
    }
}

// ---- Declarations & export hygiene ----------------------------------------

#[test]
fn module_specifier_and_docs_are_complete() {
    let reg = nsh_perform::registry();
    assert_eq!(reg.specifier(), Some("nsh-perform"));
    assert_eq!(reg.undocumented(), Vec::<String>::new());
}

#[test]
fn typescript_declarations_export_spinner_and_undo_toast_api() {
    let dts = declarations(&nsh_perform::registry(), &[]);
    for expected in [
        "export declare const Spinner: ((props: SpinnerProps) => JSX.Element);",
        "export declare const SpinnerOverlay: ((props: SpinnerOverlayProps) => JSX.Element);",
        "export type SpinnerTone =",
        "export type UndoProgressVariant =",
        "export declare const UndoToast: ((props: UndoToastProps) => JSX.Element);",
        "export declare const UndoToaster: ((props: UndoToasterProps) => JSX.Element);",
        "export declare const GroupCard: ((props: GroupCardProps) => JSX.Element);",
        "export declare const GroupCardRow: ((props: GroupCardRowProps) => JSX.Element);",
        "export interface UndoToastOptions",
        "export declare function undoToast(options: UndoToastOptions): string;",
        "export declare function triggerUndoToast(id: string): void;",
        "export declare function commitUndoToast(id: string): void;",
        "export declare function cancelUndoToast(id: string): void;",
        "export declare function flushUndoToasts(): void;",
        "export declare const DEFAULT_UNDO_TIMEOUT_MS: number;",
    ] {
        assert!(
            dts.contains(expected),
            "expected `{expected}` in generated declarations:\n{dts}"
        );
    }
}

// ---- Spinner & SpinnerOverlay tests ---------------------------------------

#[component]
fn SpinnerHarness() -> impl IntoElement {
    let spinning = signal(true);
    view()
        .flex_1()
        .gap(px(1.0))
        .child(
            spinner()
                .test_id("main-spinner")
                .size(20.0)
                .tone(SpinnerTone::Primary)
                .spinning(spinning)
                .accessibility_label("Loading items")
                .child(text("Syncing")),
        )
        .child(
            spinner()
                .test_id("decorative-spinner")
                .size(14.0)
                .decorative(true),
        )
        .child(
            button()
                .on_press(move || spinning.update(|v| *v = !*v))
                .child(text("Toggle")),
        )
}

#[test]
fn spinner_exposes_busy_progressbar_and_decorative_mode() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<SpinnerHarness>()).unwrap();
    app.wait_for("Syncing")?;

    assert_eq!(app.screen().count("role:progressbar")?, 1);
    assert!(app.screen().matches("label:Loading items")?);
    assert!(app.screen().accessibility_state("id:main-spinner")?.busy);

    app.press("Toggle")?;
    assert!(!app.screen().accessibility_state("id:main-spinner")?.busy);
    Ok(())
}

#[test]
fn spinner_respects_reduced_motion() -> Result<(), String> {
    let mut cfg = desktop_config::<SpinnerHarness>();
    cfg.environment.reduce_motion = true;
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("Syncing")?;
    assert!(app.screen().accessibility_state("id:main-spinner")?.busy);
    Ok(())
}

#[test]
fn spinner_renders_braille_in_terminal_and_static_when_paused_or_reduced() -> Result<(), String> {
    let mut app = Headless::start(terminal_config::<SpinnerHarness>(false)).unwrap();
    app.wait_for("Syncing")?;
    assert!(
        app.screen().shows("⠋"),
        "expected braille frame: {:?}",
        app.screen().texts()
    );

    app.press("Toggle")?;
    app.wait_for("◌")?;

    let mut reduced = Headless::start(terminal_config::<SpinnerHarness>(true)).unwrap();
    reduced.wait_for("◌")?;
    Ok(())
}

#[component]
fn SpinnerOverlayHarness() -> impl IntoElement {
    let loading = signal(true);
    let block_input = signal(true);
    let clicks = signal(0u32);

    view()
        .flex_1()
        .gap_3()
        .child(text(move || format!("clicks:{}", clicks.get())))
        .child(
            spinner_overlay()
                .test_id("card-overlay")
                .loading(loading)
                .block_input(block_input)
                .label("Refreshing records")
                .child(
                    view().p_4().child(
                        button()
                            .on_press(move || clicks.update(|n| *n += 1))
                            .child(text("InnerAction")),
                    ),
                ),
        )
        .child(
            button()
                .on_press(move || loading.update(|v| *v = !*v))
                .child(text("ToggleLoading")),
        )
        .child(
            button()
                .on_press(move || block_input.set(false))
                .child(text("AllowPassthrough")),
        )
}

#[test]
fn spinner_overlay_blocks_input_while_loading_and_restores_when_done() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<SpinnerOverlayHarness>()).unwrap();
    app.wait_for("Refreshing records")?;
    assert!(
        app.screen()
            .matches("role:progressbar[Refreshing records]")?
    );
    assert!(app.screen().accessibility_state("id:card-overlay")?.busy);

    // Clicking the covered button fails while `block_input` is true.
    assert!(app.press("InnerAction").is_err());
    assert!(app.screen().shows("clicks:0"));

    // Opting out of input blocking allows clicking through while still loading.
    app.press("AllowPassthrough")?;
    app.press("InnerAction")?;
    app.wait_for("text:clicks:1")?;

    // Finishing loading unmounts the overlay and clears busy.
    app.press("ToggleLoading")?;
    app.wait_for_gone("Refreshing records", Duration::from_secs(1))?;
    assert!(!app.screen().accessibility_state("id:card-overlay")?.busy);
    app.press("InnerAction")?;
    app.wait_for("text:clicks:2")?;
    Ok(())
}

// ---- UndoToaster end-to-end tests -----------------------------------------

#[component]
fn UndoApp() -> impl IntoElement {
    let status = signal(SharedString::from("idle"));
    let undo_count = signal(0u32);
    let commit_count = signal(0u32);
    let bg_clicks = signal(0u32);
    let last_id = stored(SharedString::default());

    view()
        .flex_1()
        .gap(px(1.0))
        .child(text(move || {
            format!(
                "state:{} undo:{} commit:{} bg:{}",
                status.get(),
                undo_count.get(),
                commit_count.get(),
                bg_clicks.get()
            )
        }))
        .child(
            button()
                .on_press(move || {
                    status.set("pending".into());
                    let id = show_undo_toast(
                        UndoToastOptions::new("Recording deleted")
                            .description("Standup")
                            .undo_label("Undo")
                            .timeout(Duration::from_secs(5))
                            .on_undo(move || {
                                undo_count.update(|n| *n += 1);
                                status.set("restored".into());
                            })
                            .on_commit(move || {
                                commit_count.update(|n| *n += 1);
                                status.set("committed".into());
                            }),
                    );
                    last_id.replace(id);
                })
                .child(text("Delete")),
        )
        .child(
            button()
                .on_press(move || {
                    status.set("pending".into());
                    let id = show_undo_toast(
                        UndoToastOptions::new("With close")
                            .close_button(true)
                            .timeout(Duration::from_secs(5))
                            .on_commit(move || {
                                commit_count.update(|n| *n += 1);
                                status.set("committed".into());
                            }),
                    );
                    last_id.replace(id);
                })
                .child(text("DeleteWithClose")),
        )
        .child(
            button()
                .on_press(move || {
                    show_undo_toast(
                        UndoToastOptions::new("First")
                            .id("slot-1")
                            .on_commit(move || commit_count.update(|n| *n += 1)),
                    );
                    show_undo_toast(
                        UndoToastOptions::new("Second")
                            .id("slot-1")
                            .on_undo(move || undo_count.update(|n| *n += 1))
                            .on_commit(move || commit_count.update(|n| *n += 1)),
                    );
                })
                .child(text("Replace")),
        )
        .child(
            button()
                .on_press(move || {
                    show_undo_toast(
                        UndoToastOptions::new("Step 1")
                            .timeout(Duration::from_secs(2))
                            .on_undo(move || {
                                undo_count.update(|n| *n += 1);
                                show_undo_toast(
                                    UndoToastOptions::new("Step 2")
                                        .undo_label("Redo")
                                        .on_undo(move || undo_count.update(|n| *n += 1)),
                                );
                            }),
                    );
                })
                .child(text("Reentrant")),
        )
        .child(
            button()
                .on_press(move || {
                    let id = last_id.with(|s| s.clone());
                    commit_undo_toast(&id);
                })
                .child(text("ForceCommit")),
        )
        .child(
            button()
                .on_press(move || {
                    let id = last_id.with(|s| s.clone());
                    cancel_undo_toast(&id);
                })
                .child(text("CancelSilent")),
        )
        .child(button().on_press(flush_undo_toasts).child(text("FlushAll")))
        .child(
            button()
                .on_press(move || bg_clicks.update(|n| *n += 1))
                .child(text("BackgroundAction")),
        )
        .child(undo_toaster())
}

#[test]
fn undo_button_rolls_back_once_and_never_commits() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<UndoApp>()).unwrap();
    app.wait_for("text:state:idle undo:0 commit:0 bg:0")?;

    // Background controls behind the overlay remain interactive.
    app.press("BackgroundAction")?;
    app.wait_for("text:state:idle undo:0 commit:0 bg:1")?;

    app.press("Delete")?;
    app.wait_for("Recording deleted")?;
    assert!(app.screen().shows("Standup"));
    // Telegram-style countdown digit starts at 5, and close button is off by default.
    assert!(app.screen().shows("5"));
    assert!(!app.screen().matches("label:Dismiss")?);

    // Finish enter transition, then click Undo.
    app.run_for(Duration::from_millis(250))?;
    app.press("role:button[Undo]")?;
    app.wait_for("text:state:restored undo:1 commit:0 bg:1")?;

    // Advance far past the original 5s timeout + exit animation: commit never runs.
    app.run_for(Duration::from_secs(7))?;
    assert!(app.screen().shows("state:restored undo:1 commit:0 bg:1"));
    assert!(!app.screen().shows("Recording deleted"));
    Ok(())
}

#[test]
fn countdown_ticks_seconds_and_expiry_commits_once() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<UndoApp>()).unwrap();
    app.wait_for("Delete")?;
    app.press("Delete")?;
    app.wait_for("Recording deleted")?;
    assert!(app.screen().shows("5"));

    // Enter (200ms) + 2s elapsed -> countdown shows 3, still pending.
    app.run_for(Duration::from_millis(2200))?;
    assert!(app.screen().shows("3"));
    assert!(app.screen().shows("state:pending undo:0 commit:0 bg:0"));
    assert!(app.screen().shows("Recording deleted"));

    // Remaining 3s + exit (200ms) + tick margin -> committed and removed.
    app.run_for(Duration::from_secs(4))?;
    app.wait_for("text:state:committed undo:0 commit:1 bg:0")?;
    assert!(!app.screen().shows("Recording deleted"));
    Ok(())
}

#[test]
fn hovering_toast_stack_pauses_auto_commit_countdown() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<UndoApp>()).unwrap();
    app.wait_for("Delete")?;
    app.press("Delete")?;
    app.wait_for("Recording deleted")?;
    app.run_for(Duration::from_millis(250))?;

    // Hover the toast so ToastStack expands and pauses timeouts.
    app.hover("Recording deleted")?;
    app.run_for(Duration::from_secs(8))?;
    assert!(
        app.screen().shows("state:pending undo:0 commit:0 bg:0"),
        "toast should stay pending while hovered"
    );
    assert!(app.screen().shows("Recording deleted"));

    // Move pointer away -> countdown resumes and commits.
    app.hover("BackgroundAction")?;
    app.run_for(Duration::from_secs(6))?;
    app.wait_for("text:state:committed undo:0 commit:1 bg:0")?;
    Ok(())
}

#[test]
fn optional_close_button_commits_immediately() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<UndoApp>()).unwrap();
    app.wait_for("DeleteWithClose")?;
    app.press("DeleteWithClose")?;
    app.wait_for("With close")?;
    app.run_for(Duration::from_millis(250))?;

    app.press("label:Dismiss")?;
    app.wait_for("text:state:committed undo:0 commit:1 bg:0")?;

    app.run_for(Duration::from_secs(6))?;
    assert!(app.screen().shows("state:committed undo:0 commit:1 bg:0"));
    assert!(!app.screen().shows("With close"));
    Ok(())
}

#[test]
fn escape_key_commits_newest_toast() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<UndoApp>()).unwrap();
    app.wait_for("Delete")?;
    app.press("Delete")?;
    app.wait_for("Recording deleted")?;
    app.run_for(Duration::from_millis(250))?;

    app.press_key("escape")?;
    app.wait_for("text:state:committed undo:0 commit:1 bg:0")?;
    Ok(())
}

#[test]
fn duplicate_id_commits_replaced_toast_and_reentrant_callback_is_safe() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<UndoApp>()).unwrap();
    app.wait_for("Replace")?;
    app.press("Replace")?;
    app.wait_for("Second")?;
    assert!(app.screen().shows("state:idle undo:0 commit:1 bg:0"));

    app.run_for(Duration::from_millis(250))?;
    app.press("role:button[Undo]")?;
    app.wait_for("text:state:idle undo:1 commit:1 bg:0")?;

    // Re-entrant toast pushed from inside `on_undo` must not panic.
    app.press("Reentrant")?;
    app.wait_for("Step 1")?;
    app.run_for(Duration::from_millis(250))?;
    app.press("role:button[Undo]")?;
    app.wait_for("Step 2")?;
    app.press("role:button[Redo]")?;
    app.wait_for("text:state:idle undo:3 commit:1 bg:0")?;
    Ok(())
}

#[test]
fn cancel_silent_skips_callbacks_and_flush_commits_all() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<UndoApp>()).unwrap();
    app.wait_for("Delete")?;
    app.press("Delete")?;
    app.wait_for("Recording deleted")?;
    app.press("CancelSilent")?;
    app.run_for(Duration::from_secs(6))?;
    assert!(app.screen().shows("state:pending undo:0 commit:0 bg:0"));

    app.press("Delete")?;
    app.wait_for("Recording deleted")?;
    app.press("FlushAll")?;
    app.wait_for("text:state:committed undo:0 commit:1 bg:0")?;
    Ok(())
}

#[component]
fn UnmountFlushHarness() -> impl IntoElement {
    let mounted = signal(true);
    let flush = signal(true);
    let committed = signal(0u32);

    view()
        .flex_1()
        .child(text(move || format!("committed:{}", committed.get())))
        .child(
            button()
                .on_press(move || {
                    show_undo_toast(
                        UndoToastOptions::new("Pending")
                            .persistent()
                            .on_commit(move || committed.update(|n| *n += 1)),
                    );
                })
                .child(text("Queue")),
        )
        .child(
            button()
                .on_press(move || flush.set(false))
                .child(text("DisableFlush")),
        )
        .child(
            button()
                .on_press(move || mounted.update(|m| *m = !*m))
                .child(text("ToggleToaster")),
        )
        .child(when(mounted, move || {
            undo_toaster().flush_on_unmount(flush)
        }))
}

#[test]
fn unmount_flushes_pending_toasts_by_default_and_honors_opt_out() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<UnmountFlushHarness>()).unwrap();
    app.wait_for("Queue")?;
    app.press("Queue")?;
    app.wait_for("Pending")?;
    app.press("ToggleToaster")?;
    app.wait_for("text:committed:1")?;

    // Queue while unmounted, remount to drain it, then disable flush and unmount.
    app.press("Queue")?;
    app.press("ToggleToaster")?;
    app.wait_for("Pending")?;
    app.press("DisableFlush")?;
    app.press("ToggleToaster")?;
    app.run_for(Duration::from_millis(200))?;
    assert!(app.screen().shows("committed:1"));
    Ok(())
}

#[component]
fn StandaloneUndoToastHarness() -> impl IntoElement {
    let events = signal(SharedString::from("none"));
    view()
        .flex_1()
        .child(text(move || format!("ev:{}", events.get())))
        .child(
            undo_toast()
                .title("Draft archived")
                .description("Inbox")
                .undo_label("Restore")
                .close_button(true)
                .progress(Some(0.8))
                .remaining_seconds(Some(4))
                .progress_variant(UndoProgressVariant::Ring)
                .on_undo(move || events.set("undo".into()))
                .on_dismiss(move || events.set("dismiss".into())),
        )
}

#[test]
fn standalone_undo_toast_emits_undo_and_dismiss() -> Result<(), String> {
    let mut app = Headless::start(desktop_config::<StandaloneUndoToastHarness>()).unwrap();
    app.wait_for("Draft archived")?;
    assert!(app.screen().shows("4"));
    app.press("role:button[Restore]")?;
    app.wait_for("text:ev:undo")?;
    app.press("label:Dismiss")?;
    app.wait_for("text:ev:dismiss")?;
    Ok(())
}

#[test]
fn undo_toaster_works_on_mobile_and_terminal_idioms() -> Result<(), String> {
    let mut mobile = Headless::start(mobile_config::<UndoApp>()).unwrap();
    mobile.wait_for("Delete")?;
    mobile.press("Delete")?;
    mobile.wait_for("Recording deleted")?;
    mobile.run_for(Duration::from_millis(250))?;
    mobile.press("role:button[Undo]")?;
    mobile.wait_for("text:state:restored undo:1 commit:0 bg:0")?;

    let mut term = Headless::start(terminal_config::<UndoApp>(false)).unwrap();
    term.wait_for("Delete")?;
    term.press("Delete")?;
    term.wait_for("Recording deleted")?;
    assert!(term.screen().shows("[5s]"));
    term.press("role:button[Undo]")?;
    term.wait_for("text:state:restored undo:1 commit:0 bg:0")?;
    Ok(())
}

// ---- GroupCard & GroupCardRow tests ---------------------------------------

#[component]
fn GroupCardHarness() -> impl IntoElement {
    let selected = signal(SharedString::from("zh"));
    let opened = signal(SharedString::from("none"));
    let enabled = signal(true);

    view()
        .flex_1()
        .gap_3()
        .child(text(move || {
            format!(
                "lang:{} opened:{} enabled:{}",
                selected.get(),
                opened.get(),
                enabled.get()
            )
        }))
        .child(
            group_card()
                .title("General")
                .footer("Applies immediately")
                .divider_inset(16.0)
                .child(
                    group_card_row()
                        .title("Appearance")
                        .value("System")
                        .chevron(true)
                        .on_press(move || opened.set("appearance".into())),
                )
                .child(
                    group_card_row()
                        .title("Auto-save")
                        .subtitle("Save transcripts automatically")
                        .trailing(
                            button()
                                .on_press(move || enabled.update(|v| *v = !*v))
                                .child(text("FlipAutoSave")),
                        ),
                )
                .child(
                    group_card_row()
                        .title("Delete cache")
                        .destructive(true)
                        .pressable(Some(true))
                        .disabled(true)
                        .on_press(move || opened.set("deleted".into())),
                ),
        )
        .child(
            group_card()
                .title("Language")
                .child(
                    group_card_row()
                        .test_id("lang-zh")
                        .title("Chinese")
                        .selected(move || Some(selected.get() == "zh"))
                        .on_press(move || selected.set("zh".into())),
                )
                .child(
                    group_card_row()
                        .test_id("lang-en")
                        .title("English")
                        .selected(move || Some(selected.get() == "en"))
                        .on_press(move || selected.set("en".into())),
                ),
        )
}

#[test]
fn group_card_supports_headers_footers_chevron_selection_and_trailing_controls()
-> Result<(), String> {
    let mut app = Headless::start(desktop_config::<GroupCardHarness>()).unwrap();
    app.wait_for("General")?;
    assert!(app.screen().matches("role:header[General]")?);
    assert!(app.screen().shows("Applies immediately"));

    // Chevron row is automatically pressable and fires on_press.
    app.press("label:Appearance, System")?;
    app.wait_for("text:lang:zh opened:appearance enabled:true")?;

    // Static row does not block inner trailing button.
    app.press("FlipAutoSave")?;
    app.wait_for("text:lang:zh opened:appearance enabled:false")?;

    // Disabled pressable row refuses press.
    assert!(app.press("label:Delete cache").is_err());

    // Single-select rows expose selected state and update on press.
    assert!(app.screen().selected("role:button[Chinese]")?);
    assert!(!app.screen().selected("role:button[English]")?);
    app.press("role:button[English]")?;
    app.wait_for("text:lang:en opened:appearance enabled:false")?;
    assert!(app.screen().selected("role:button[English]")?);
    assert!(!app.screen().selected("role:button[Chinese]")?);
    Ok(())
}

#[test]
fn group_card_works_in_terminal_idiom() -> Result<(), String> {
    let mut term = Headless::start(terminal_config::<GroupCardHarness>(false)).unwrap();
    term.wait_for("General")?;
    assert!(term.screen().shows(">"));
    assert!(term.screen().shows("*"));
    term.press("role:button[English]")?;
    term.wait_for("text:lang:en opened:none enabled:true")?;
    Ok(())
}

// ---- Live Activity (Dynamic Island / Simulator) tests ---------------------

#[cfg(feature = "live-activity")]
mod live_activity_tests {
    use super::*;
    use nsh_perform::live_activity::{
        LiveActivityStartOptions, LiveEndPolicy, LivePresentationMode, LiveToggleChangeEvent,
        end_live_activity, live_activity_host, live_activity_preview, live_button, live_col,
        live_compact_leading, live_compact_trailing, live_expanded_bottom, live_expanded_leading,
        live_expanded_trailing, live_island, live_lock_screen, live_minimal, live_progress,
        live_row, live_spacer, live_symbol, live_text, live_toggle, set_simulator_mode,
        shared_simulator, start_live_activity,
    };

    #[test]
    fn live_activity_exports_docs_and_declarations() {
        let reg = nsh_perform::registry();
        assert_eq!(reg.specifier(), Some("nsh-perform"));
        assert_eq!(reg.undocumented(), Vec::<String>::new());

        let dts = declarations(&reg, &[]);
        for expected in [
            "export declare const LiveActivityHost",
            "export declare const LiveActivityPreview",
            "export declare const LiveLockScreen",
            "export declare const LiveIsland",
            "export declare const LiveCompactLeading",
            "export declare const LiveCompactTrailing",
            "export declare const LiveMinimal",
            "export declare const LiveExpandedBottom",
            "export declare const LiveRow",
            "export declare const LiveCol",
            "export declare const LiveText",
            "export declare const LiveSymbol",
            "export declare const LiveProgress",
            "export declare const LiveButton",
            "export declare const LiveToggle",
            "export declare function startLiveActivity",
            "export declare function endLiveActivity",
            "export interface StartLiveActivityOptions",
            "export interface JsLiveActivityHandle",
        ] {
            assert!(
                dts.contains(expected),
                "expected `{expected}` in live-activity declarations:\n{dts}"
            );
        }
    }

    #[component]
    fn DetachedLiveActivityHarness() -> impl IntoElement {
        let status = signal(SharedString::from("Listening"));
        let elapsed = signal(SharedString::from("00:05"));
        let level = signal(0.35_f64);
        let muted = signal(false);
        let show_note = signal(false);
        let stops = signal(0_u32);
        let actions = signal(0_u32);
        let disposed = signal(0_u32);
        let active_handle = stored(None::<nsh_perform::live_activity::LiveActivityHandle>);

        view()
            .flex_1()
            .gap_3()
            .p_4()
            .child(text(move || {
                format!(
                    "stops:{} muted:{} actions:{} disposed:{}",
                    stops.get(),
                    muted.get(),
                    actions.get(),
                    disposed.get()
                )
            }))
            .child(
                view()
                    .flex_row()
                    .gap_2()
                    .child(
                        button()
                            .on_press(move || {
                                let opts = LiveActivityStartOptions::new("test:rec-1")
                                    .keyline("green")
                                    .url("kukac://session/1")
                                    .simulator(true)
                                    .on_action(move |_| actions.update(|n| *n += 1));
                                let handle = start_live_activity(opts, move || {
                                    cleanup(move || disposed.update(|n| *n += 1));
                                    view()
                                        .child(
                                            live_lock_screen().child(
                                                live_row()
                                                    .class("gap-3 p-4 items-center")
                                                    .child(
                                                        live_symbol()
                                                            .name("waveform")
                                                            .class("text-green-400"),
                                                    )
                                                    .child(
                                                        live_col()
                                                            .class("gap-1 items-start")
                                                            .child(
                                                                live_text()
                                                                    .value(status)
                                                                    .class("text-base font-semibold text-foreground"),
                                                            )
                                                            .child(when(show_note, || {
                                                                live_text()
                                                                    .value("Live Note")
                                                                    .class("text-xs text-muted-foreground")
                                                            })),
                                                    )
                                                    .child(live_spacer())
                                                    .child(
                                                        live_toggle()
                                                            .action_id("mute")
                                                            .checked(muted)
                                                            .on_change(
                                                                move |ev: &LiveToggleChangeEvent| {
                                                                    muted.set(ev.checked)
                                                                },
                                                            )
                                                            .child(
                                                                live_text()
                                                                    .value("Mute")
                                                                    .class("text-xs"),
                                                            ),
                                                    )
                                                    .child(
                                                        live_button()
                                                            .action_id("stop")
                                                            .class("rounded-full bg-destructive px-3 py-1.5")
                                                            .on_press(move || {
                                                                stops.update(|n| *n += 1)
                                                            })
                                                            .child(
                                                                live_text()
                                                                    .value("Stop")
                                                                    .class("text-xs text-white"),
                                                            ),
                                                    ),
                                            ),
                                        )
                                        .child(
                                            live_island()
                                                .child(live_compact_leading().child(
                                                    live_symbol()
                                                        .name("waveform")
                                                        .class("text-green-400"),
                                                ))
                                                .child(live_compact_trailing().child(
                                                    live_text()
                                                        .value(elapsed)
                                                        .class("text-xs tabular-nums"),
                                                ))
                                                .child(live_minimal().child(
                                                    live_symbol()
                                                        .name("waveform")
                                                        .class("text-green-400"),
                                                ))
                                                .child(live_expanded_leading().child(
                                                    live_symbol()
                                                        .name("waveform")
                                                        .class("text-green-400"),
                                                ))
                                                .child(live_expanded_trailing().child(
                                                    live_text()
                                                        .value(elapsed)
                                                        .class("text-xs tabular-nums"),
                                                ))
                                                .child(live_expanded_bottom().child(
                                                    live_progress()
                                                        .value(level)
                                                        .class("accent-primary"),
                                                )),
                                        )
                                });
                                active_handle.replace(Some(handle));
                            })
                            .child(text("StartLA")),
                    )
                    .child(
                        button()
                            .on_press(move || {
                                status.set("Transcribing".into());
                                elapsed.set("00:12".into());
                                level.set(0.8);
                            })
                            .child(text("UpdateValues")),
                    )
                    .child(
                        button()
                            .on_press(move || show_note.set(true))
                            .child(text("AddNode")),
                    )
                    .child(
                        button()
                            .on_press(move || {
                                if let Some(h) = active_handle.replace(None) {
                                    h.end(Some(LiveEndPolicy::Immediate));
                                }
                            })
                            .child(text("EndLA")),
                    ),
            )
            .child(
                live_activity_preview()
                    .activity_key(Some(SharedString::from("test:rec-1")))
                    .mode(LivePresentationMode::LockScreen),
            )
    }

    #[test]
    fn detached_live_activity_reactive_updates_actions_and_cleanup() -> Result<(), String> {
        shared_simulator().clear();
        let mut app = Headless::start(desktop_config::<DetachedLiveActivityHarness>()).unwrap();
        app.wait_for("StartLA")?;

        // 1. Start detached Live Activity (never mounted on a page).
        app.press("StartLA")?;
        app.wait_for("Listening")?;
        let snap0 = shared_simulator()
            .snapshot_for(Some("test:rec-1"))
            .expect("activity started");
        assert_eq!(snap0.revision, 0);
        let initial_layout = snap0.layout.clone();

        // 2. Reactive signal changes trigger lightweight `update_layout` (same structure, rev 1).
        app.press("UpdateValues")?;
        app.wait_for("Transcribing")?;
        let snap1 = shared_simulator()
            .snapshot_for(Some("test:rec-1"))
            .expect("activity updated");
        assert!(snap1.revision >= 1);
        assert_eq!(
            snap1.layout, initial_layout,
            "value-only signal updates should keep the same layout structure"
        );

        // 3. Structural change triggers `replace_layout`.
        app.press("AddNode")?;
        app.wait_for("Live Note")?;
        let snap2 = shared_simulator()
            .snapshot_for(Some("test:rec-1"))
            .expect("activity replaced");
        assert!(snap2.revision > snap1.revision);
        assert_ne!(snap2.layout, initial_layout);

        // 4. Interactive Button and Toggle inside LiveActivityPreview fire real callbacks.
        app.press("Stop")?;
        app.wait_for("text:stops:1 muted:false actions:1 disposed:0")?;
        app.press("Mute")?;
        app.wait_for("text:stops:1 muted:true actions:2 disposed:0")?;

        // 5. Switch to Compact Dynamic Island mode and verify trailing value renders.
        app.press("Compact")?;
        app.wait_for("00:12")?;

        // 6. Ending disposes the detached reactive root and removes the simulated activity.
        app.press("EndLA")?;
        app.wait_for("text:stops:1 muted:true actions:2 disposed:1")?;
        assert!(
            shared_simulator()
                .snapshot_for(Some("test:rec-1"))
                .is_none()
        );
        Ok(())
    }

    /// Ending by key, with nothing of this engine under it: only the simulator is up
    /// (`set_simulator_mode`), so the host has nothing to end and the call is about what the
    /// platform still shows.
    #[component]
    fn EndByKeyHarness() -> impl IntoElement {
        let status = signal(SharedString::from("idle"));
        view()
            .flex_1()
            .child(text(move || status.get()))
            .child(live_activity_host())
            .child(
                button()
                    .on_press(move || {
                        spawn(async move {
                            let ended =
                                end_live_activity("test:leftover", Some(LiveEndPolicy::Immediate))
                                    .await;
                            status.set(if ended { "ended:true" } else { "ended:false" }.into());
                        });
                    })
                    .child(text("EndByKey")),
            )
    }

    #[test]
    fn ending_by_key_also_ends_what_an_earlier_run_left_showing() -> Result<(), String> {
        set_simulator_mode(true);
        // What an earlier run of the app left: an activity under the key, with nothing of
        // this engine behind it. (Not `clear()`: the simulator is one for every test, and
        // another test's activity may be up.)
        shared_simulator()
            .sim_start_layout(
                "test:leftover".to_owned(),
                activitykit::contract::LayoutRegions::new(activitykit::layout::vstack([
                    activitykit::layout::text("Left over"),
                ])),
                std::collections::BTreeMap::new(),
                std::collections::BTreeMap::new(),
                0,
                None,
            )
            .map_err(|(_, message)| message)?;
        assert!(
            shared_simulator()
                .snapshot_for(Some("test:leftover"))
                .is_some()
        );

        let mut app = Headless::start(desktop_config::<EndByKeyHarness>()).unwrap();
        app.wait_for("EndByKey")?;
        app.press("EndByKey")?;
        app.wait_for("text:ended:true")?;
        assert!(
            shared_simulator()
                .snapshot_for(Some("test:leftover"))
                .is_none(),
            "the activity an earlier run left must be ended"
        );

        // Nothing left under the key: there is nothing to end.
        app.press("EndByKey")?;
        app.wait_for("text:ended:false")?;
        set_simulator_mode(false);
        Ok(())
    }

    #[component]
    fn UnsupportedPlatformHarness() -> impl IntoElement {
        let last_err = signal(SharedString::from("none"));

        view()
            .flex_1()
            .child(live_activity_host())
            .child(text(move || format!("err:{}", last_err.get())))
            .child(
                button()
                    .on_press(move || {
                        let opts = LiveActivityStartOptions::new("test:unsupported")
                            .simulator(false)
                            .on_error(move |ev| last_err.set(ev.code));
                        let _ = start_live_activity(opts, || {
                            live_lock_screen().child(live_text().value("Hello"))
                        });
                    })
                    .child(text("TryNative")),
            )
    }

    #[test]
    fn unsupported_platform_reports_error_without_panicking() -> Result<(), String> {
        let mut app = Headless::start(desktop_config::<UnsupportedPlatformHarness>()).unwrap();
        app.wait_for("TryNative")?;
        app.press("TryNative")?;
        app.wait_for("text:err:UNSUPPORTED_PLATFORM")?;
        Ok(())
    }
}
