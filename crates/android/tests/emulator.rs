//! The phone app on the virtual phone (`just android-e2e`): a lock made here by the real
//! core is put in the app's folder, then Android is watched.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use afe_lock_android::*;
use afe_lock_core::*;
use afe_lock_desktop::*;

const APP: &str = "io.github.plantaeart.afelock";
/// Apps of the virtual phone's image: one to lock, one that stays free.
const LOCKED: &str = "com.google.android.deskclock";
const FREE: &str = "com.google.android.contacts";

fn adb(args: &[&str]) -> String {
    let done = Command::new("adb").args(args).output().expect("adb runs");
    assert!(
        done.status.success(),
        "adb {args:?}: {}",
        String::from_utf8_lossy(&done.stderr)
    );
    String::from_utf8_lossy(&done.stdout).trim().to_owned()
}

fn shell(command: &str) -> String {
    adb(&["shell", command])
}

/// Tries for a while: Android does things in its own time.
fn within(seconds: u64, what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..seconds * 2 {
        if done() {
            return;
        }
        sleep(Duration::from_millis(500));
    }
    panic!("{what}; in front: {}", front());
}

/// The activity in front.
fn front() -> String {
    shell("dumpsys activity activities | grep -m1 -E 'topResumedActivity|mResumedActivity' || true")
}

/// As a tap on its icon.
fn open(package: &str) {
    let found = shell(&format!("cmd package resolve-activity --brief {package}"));
    let activity = found.lines().last().unwrap();
    shell(&format!(
        "am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n {activity}"
    ));
}

/// The phone's time, as the app will count it.
fn now() -> Tick {
    let uptime = shell("cat /proc/uptime");
    let seconds = uptime.split('.').next().unwrap().parse().unwrap();
    Tick {
        utc: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .cast_signed(),
        offset: 0,
        boot: shell("settings get global boot_count").parse().unwrap(),
        mono: seconds,
        synced: false,
    }
}

/// A group holding [`LOCKED`], locked for an hour, saved as the app saves it.
fn locked_data(folder: &Path) {
    let apps = [LOCKED, FREE].map(|id| Entry {
        id: id.into(),
        name: id.into(),
        wm_class: None,
        icon: None,
    });
    let phone = Phone::new(apps.into(), [].into());
    let mut service = Service::open(folder, phone, now());
    let seen = Seen {
        front: None,
        screen_off: false,
        seeing: true,
    };
    look(&mut service, seen, now());
    let app = App {
        platform: Platform::Phone,
        id: LOCKED.into(),
    };
    let rule = Rule {
        warning_minutes: 0,
        ..Rule::default()
    };
    for request in [
        Request::SaveGroup(Group {
            id: "fun".into(),
            name: "Fun".into(),
            apps: [app].into(),
            ..Group::default()
        }),
        Request::SaveProfile(Profile {
            id: "p".into(),
            name: "Work".into(),
            groups: [("fun".into(), rule)].into(),
            ..Profile::default()
        }),
        Request::LockNow {
            profile: "p".into(),
            minutes: 60,
        },
    ] {
        service.handle(request).unwrap();
    }
}

fn apk() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk")
}

/// A fresh install holding the lock, with the permission on.
fn set_up() {
    // Nothing to lock on screen when the service starts.
    shell("input keyevent KEYCODE_HOME");
    // The permission off before the app is touched: a service whose app is killed while
    // on stays marked as crashed, and is told nothing.
    shell("settings delete secure enabled_accessibility_services");
    sleep(Duration::from_secs(3));
    adb(&["install", "-r", apk().to_str().unwrap()]);
    shell(&format!("pm clear {APP}"));
    let folder = std::env::temp_dir().join(format!("afe-lock-phone-{}", new_id()));
    locked_data(&folder);
    shell("rm -rf /data/local/tmp/afe-lock");
    adb(&["push", folder.to_str().unwrap(), "/data/local/tmp/afe-lock"]);
    std::fs::remove_dir_all(&folder).unwrap();
    // A debug app lets the shell write in its own folder.
    shell(&format!(
        "run-as {APP} sh -c 'mkdir -p files && cp -r /data/local/tmp/afe-lock files/data'"
    ));
    shell(&format!("dumpsys deviceidle whitelist +{APP}"));
    shell(&format!(
        "settings put secure enabled_accessibility_services {APP}/{APP}.BlockService"
    ));
    shell("settings put secure accessibility_enabled 1");
    within(10, "the service does not run", || {
        let state = shell("dumpsys accessibility");
        state.contains("Crashed services:{}") && state.contains("label=afe-lock")
    });
}

fn left() {
    open(LOCKED);
    // Left, then the block screen of afe-lock comes.
    within(20, "the locked app was not left", || front().contains(APP));
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn t_and_010_a_lock_holds_after_a_restart_without_opening_the_app() {
    set_up();
    open(FREE);
    sleep(Duration::from_secs(3));
    assert!(front().contains(FREE), "a free app stays: {}", front());
    left();
    // Brought back as it was, which Android announces differently.
    shell("input keyevent KEYCODE_HOME");
    sleep(Duration::from_secs(3));
    left();
    // An update of the app, as a new release would be.
    adb(&["install", "-r", apk().to_str().unwrap()]);
    shell("input keyevent KEYCODE_HOME");
    sleep(Duration::from_secs(5));
    left();

    adb(&["reboot"]);
    adb(&["wait-for-device"]);
    within(180, "the phone did not start again", || {
        shell("getprop sys.boot_completed") == "1"
    });
    shell("input keyevent KEYCODE_WAKEUP && wm dismiss-keyguard");
    // Time for Android to start the accessibility service again.
    sleep(Duration::from_secs(10));
    left();
}
