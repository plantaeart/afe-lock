//! The phone app on the virtual phone (`just android-e2e`): a lock made here by the real
//! core is put in the app's folder, then Android is watched.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::thread::sleep;
use std::time::Duration;

use afe_lock_core::Rule;
use common::{APP, VIRTUAL};

/// Apps of the virtual phone's image: one to lock, one that stays free.
const LOCKED: &str = "com.google.android.deskclock";
const FREE: &str = "com.google.android.contacts";

/// A fresh install holding the lock, with the permission on.
fn set_up() {
    // Nothing to lock on screen when the service starts.
    VIRTUAL.shell("input keyevent KEYCODE_HOME");
    // The permission off before the app is touched: a service whose app is killed while
    // on stays marked as crashed, and is told nothing.
    VIRTUAL.switch_service(false);
    VIRTUAL.reinstall();
    VIRTUAL.shell(&format!("pm clear {APP}"));
    let rule = Rule {
        warning_minutes: 0,
        ..Rule::default()
    };
    VIRTUAL.put_data(&[LOCKED], rule, Some(60));
    VIRTUAL.shell(&format!("dumpsys deviceidle whitelist +{APP}"));
    VIRTUAL.switch_service(true);
}

fn left() {
    VIRTUAL.open(LOCKED);
    // Left, then the block screen of afe-lock comes.
    VIRTUAL.within(20, "the locked app was not left", || {
        VIRTUAL.front().contains(APP)
    });
}

/// Whether the section bar is at the foot of the screen: the block screen has none.
fn sections() -> bool {
    // Raw: a header, then four bytes a pixel.
    let raw = VIRTUAL.bytes("screencap");
    let word = |at: usize| u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()) as usize;
    let (width, height) = (word(0), word(4));
    let pixels = &raw[raw.len() - width * height * 4..];
    // The row of the bar's icons.
    let row = &pixels[height * 925 / 1000 * width * 4..][..width * 4];
    row.chunks(4).any(|pixel| pixel != &row[..4])
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn t_and_024_a_block_screen_left_with_home_does_not_come_back() {
    set_up();
    VIRTUAL.shell(&format!(
        "pm grant {APP} android.permission.POST_NOTIFICATIONS"
    ));
    left();
    sleep(Duration::from_secs(3));
    assert!(!sections(), "the block screen");
    VIRTUAL.shell("input keyevent KEYCODE_HOME");
    sleep(Duration::from_secs(3));
    VIRTUAL.open(APP);
    VIRTUAL.within(10, "the app's own screens did not show", sections);
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn t_and_022_nothing_is_looked_at_while_the_screen_is_off() {
    let written = || VIRTUAL.shell(&format!("run-as {APP} stat -c %Y files/data/afe-lock.db"));
    set_up();
    left();
    VIRTUAL.shell("input keyevent KEYCODE_HOME");
    VIRTUAL.shell("input keyevent KEYCODE_SLEEP");
    sleep(Duration::from_secs(5));
    let before = written();
    // Looking would write the time seen once a minute.
    sleep(Duration::from_secs(75));
    let after = written();
    VIRTUAL.shell("input keyevent KEYCODE_WAKEUP && wm dismiss-keyguard");
    assert_eq!(after, before, "written with the screen off");
    left();
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn t_and_010_a_lock_holds_after_a_restart_without_opening_the_app() {
    set_up();
    VIRTUAL.open(FREE);
    sleep(Duration::from_secs(3));
    assert!(
        VIRTUAL.front().contains(FREE),
        "a free app stays: {}",
        VIRTUAL.front()
    );
    left();
    // Brought back as it was, which Android announces differently.
    VIRTUAL.shell("input keyevent KEYCODE_HOME");
    sleep(Duration::from_secs(3));
    left();
    // An update of the app, as a new release would be.
    VIRTUAL.reinstall();
    VIRTUAL.shell("input keyevent KEYCODE_HOME");
    sleep(Duration::from_secs(5));
    left();

    VIRTUAL.adb(&["reboot"]);
    VIRTUAL.adb(&["wait-for-device"]);
    VIRTUAL.within(180, "the phone did not start again", || {
        VIRTUAL.shell("getprop sys.boot_completed") == "1"
    });
    VIRTUAL.shell("input keyevent KEYCODE_WAKEUP && wm dismiss-keyguard");
    // Time for Android to start the accessibility service again.
    sleep(Duration::from_secs(10));
    left();
}
