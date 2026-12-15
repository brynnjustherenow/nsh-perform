//! The `liveactivity-only` set: LiveActivity, and none of the supplementary
//! components (`perform.rs` needs them).

#![cfg(feature = "liveactivity-only")]

use nsh_core::element::description::SetDescription;

#[test]
fn the_set_is_live_activity_alone() {
    let reg = nsh_perform::registry();
    assert_eq!(reg.specifier(), Some("nsh-perform"));
    assert_eq!(reg.undocumented(), Vec::<String>::new());

    let set = SetDescription::of(&reg).expect("a UI set");
    let names: Vec<&str> = set
        .exports
        .iter()
        .map(|export| export.name.as_str())
        .collect();
    for expected in [
        "LiveActivityHost",
        "LiveActivityPreview",
        "LiveActivity",
        "LiveLockScreen",
        "LiveIsland",
        "LiveRow",
        "LiveText",
        "LiveProgress",
        "LiveButton",
        "LiveToggle",
        "startLiveActivity",
        "endLiveActivity",
        "JsLiveActivityHandle",
    ] {
        assert!(
            names.contains(&expected),
            "expected `{expected}` in the `liveactivity-only` set: {names:?}"
        );
    }
    for absent in [
        "Spinner",
        "SpinnerOverlay",
        "UndoToast",
        "UndoToaster",
        "undoToast",
        "triggerUndoToast",
        "commitUndoToast",
        "cancelUndoToast",
        "flushUndoToasts",
        "GroupCard",
        "GroupCardRow",
    ] {
        assert!(
            !names.contains(&absent),
            "`{absent}` is in the `liveactivity-only` set: {names:?}"
        );
    }
}
