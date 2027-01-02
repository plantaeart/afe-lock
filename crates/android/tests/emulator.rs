//! The phone app on the virtual phone (`just android-e2e`): a lock made here by the real
//! core is put in the app's folder, then Android is watched.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

use afe_lock_android::{Phone, Seen, look};
use afe_lock_core::{App, Group, Platform, Profile, Rule};
use afe_lock_desktop::{Node, Reach, Request, Response, Service, State, new_id};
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
    // Cleared, the app asks to notify: its prompt would stand in front of the block screen.
    VIRTUAL.shell(&format!(
        "pm grant {APP} android.permission.POST_NOTIFICATIONS"
    ));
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

/// What the app last said the phone allows, once it says `wanted`.
fn told(wanted: &str) {
    VIRTUAL.open(APP);
    VIRTUAL.within(20, &format!("the phone was not read as {wanted}"), || {
        let said = VIRTUAL.try_shell("logcat -d -s afe-lock");
        let last = said.lines().rfind(|line| line.contains("phone:"));
        last.is_some_and(|line| line.contains(wanted))
    });
    VIRTUAL.shell("input keyevent KEYCODE_HOME");
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn t_and_029_a_restriction_in_the_background_is_read_from_the_phone() {
    set_up();
    VIRTUAL.shell("logcat -c");
    told("off [] ");
    let restrict = |to: &str| {
        VIRTUAL.shell(&format!("cmd appops set {APP} RUN_ANY_IN_BACKGROUND {to}"));
    };
    restrict("ignore");
    told("off [\"battery\"]");
    restrict("allow");
    told("off [] ");
}

/// Where the countdown is drawn over the app in front: left, top, right and bottom.
fn countdown() -> Option<[i32; 4]> {
    let windows = VIRTUAL.shell("dumpsys window windows");
    let window = windows
        .split("Window #")
        .find(|window| window.contains(APP) && window.contains("ACCESSIBILITY_OVERLAY"))?;
    let frame = window.split_once(" frame=[")?.1;
    let mut sides = frame
        .split(|c: char| !c.is_ascii_digit())
        .filter(|side| !side.is_empty())
        .map(|side| side.parse().ok());
    Some([
        sides.next()??,
        sides.next()??,
        sides.next()??,
        sides.next()??,
    ])
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn t_and_023_the_countdown_can_be_closed() {
    set_up();
    VIRTUAL.switch_service(false);
    VIRTUAL.reinstall();
    let rule = Rule {
        warning_minutes: 1,
        daily_minutes: Some(1),
        ..Rule::default()
    };
    VIRTUAL.put_data(&[LOCKED], rule, None);
    VIRTUAL.switch_service(true);
    VIRTUAL.open(LOCKED);
    // Its window is there a moment before Android has given it its place.
    VIRTUAL.within(20, "no countdown", || {
        countdown().is_some_and(|[left, _, right, _]| right > left)
    });
    let [left, top, right, bottom] = countdown().unwrap();
    let density = VIRTUAL.shell("wm density");
    let dots: i32 = density.rsplit(' ').next().unwrap().parse().unwrap();
    // The same width whatever it says: the screen's, less 16 dp a side.
    let screen = VIRTUAL.shell("wm size");
    let screen: i32 = screen
        .rsplit(' ')
        .next()
        .and_then(|size| size.split('x').next()?.parse().ok())
        .unwrap();
    let wide = (screen - 32 * dots / 160).min(400 * dots / 160);
    assert!((right - left - wide).abs() <= 2, "{left} to {right}");
    // Time for Android to draw it and send it touches.
    sleep(Duration::from_secs(3));
    // The cross, at the right end.
    VIRTUAL.shell(&format!(
        "input tap {} {}",
        right - 28 * dots / 160,
        (top + bottom) / 2
    ));
    VIRTUAL.within(5, "the countdown did not close", || countdown().is_none());
    sleep(Duration::from_secs(3));
    assert!(countdown().is_none(), "shown again at once");
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn t_and_042_a_countdown_comes_before_a_scheduled_lock() {
    set_up();
    VIRTUAL.switch_service(false);
    VIRTUAL.reinstall();
    let at = |ahead: u32| VIRTUAL.shell(&format!("date -d @$(($(date +%s) + {ahead})) +%H:%M"));
    // Two whole minutes or more ahead: the app is open before the warning starts.
    let (from, to) = (at(180), at(3600));
    VIRTUAL.put_profile(&[LOCKED], Rule::default(), None, Some((&from, &to)));
    VIRTUAL.switch_service(true);
    VIRTUAL.open(LOCKED);
    sleep(Duration::from_secs(5));
    assert!(countdown().is_none(), "warned too soon");
    VIRTUAL.within(180, "no countdown before the scheduled lock", || {
        countdown().is_some()
    });
    assert!(
        VIRTUAL.front().contains(LOCKED),
        "left before the warning ended"
    );
    VIRTUAL.within(90, "the locked app was not left", || {
        VIRTUAL.front().contains(APP)
    });
}

/// Whether the block screen shows: it tints the page, where every other screen has the
/// colour of the status bar in its margin.
fn block_screen() -> bool {
    // Raw: a header, then four bytes a pixel.
    let raw = VIRTUAL.bytes("screencap");
    let word = |at: usize| u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()) as usize;
    let (width, height) = (word(0), word(4));
    let pixels = &raw[raw.len() - width * height * 4..];
    let at = |x: usize, y: usize| &pixels[(y * width + x) * 4..][..4];
    at(5, height / 2) != at(5, 5)
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn t_and_030_a_countdown_grows_rather_than_cut_the_name() {
    set_up();
    VIRTUAL.switch_service(false);
    VIRTUAL.reinstall();
    let rule = Rule {
        warning_minutes: 1,
        daily_minutes: Some(1),
        ..Rule::default()
    };
    VIRTUAL.put_data(&[LOCKED], rule, None);
    // About 339 dp wide, with very large text.
    VIRTUAL.shell("wm density 510; settings put system font_scale 1.6");
    VIRTUAL.switch_service(true);
    VIRTUAL.open(LOCKED);
    let came = VIRTUAL.reaches(20, || {
        countdown().is_some_and(|[left, _, right, _]| right > left)
    });
    sleep(Duration::from_secs(1));
    let shown = countdown();
    VIRTUAL.shell("wm density reset; settings put system font_scale 1.0");
    assert!(came, "no countdown");
    let [_, top, _, bottom] = shown.unwrap();
    assert!(bottom - top > 60 * 510 / 160, "{top} to {bottom}");
}

/// Stands for the computer: the same service, reached over the network.
fn computer(folder: &Path) -> Arc<Mutex<Service<Phone>>> {
    let mut system = Phone::new(Vec::new(), [].into());
    system.name = "Test computer".into();
    let mut service = Service::open(folder, system, VIRTUAL.now());
    let seen = Seen {
        front: None,
        screen_off: false,
        seeing: true,
        windowed: Vec::new(),
    };
    look(&mut service, seen, VIRTUAL.now());
    Arc::new(Mutex::new(service))
}

fn ask(service: &Mutex<Service<Phone>>, request: Request) -> Option<State> {
    match service.lock().unwrap().handle(request).unwrap() {
        Response::State(state) => Some(*state),
        Response::Done(_) => None,
    }
}

#[test]
#[ignore = "needs the virtual phone and the internet: `just android-e2e`"]
fn t_and_031_a_lock_made_on_a_paired_computer_holds_on_the_phone() {
    VIRTUAL.shell("input keyevent KEYCODE_HOME");
    VIRTUAL.switch_service(false);
    VIRTUAL.reinstall();
    VIRTUAL.shell(&format!("pm clear {APP}"));
    let folder = std::env::temp_dir().join(format!("afe-lock-computer-{}", new_id()));
    let computer = computer(&folder);
    let _node = Node::start(computer.clone(), Reach::Internet).unwrap();
    let state = || ask(&computer, Request::State).unwrap();
    VIRTUAL.within(30, "the computer has no address", || {
        let asked = computer.lock().unwrap().handle(Request::Pair);
        asked.is_ok() && state().code.is_some()
    });
    // What the camera would read, left where only the app can find it.
    let code = state().code.unwrap().replace('\'', "");
    VIRTUAL.shell(&format!(
        "run-as {APP} sh -c 'mkdir -p files/data && echo '\\''{code}'\\'' > files/data/join'"
    ));
    VIRTUAL.switch_service(true);
    VIRTUAL.open(APP);
    VIRTUAL.within(60, "not paired", || state().devices.len() == 1);

    ask(
        &computer,
        Request::SaveGroup(Group {
            id: "fun".into(),
            name: "Fun".into(),
            apps: [App {
                platform: Platform::Phone,
                id: LOCKED.into(),
            }]
            .into(),
            ..Group::default()
        }),
    );
    let rule = Rule {
        warning_minutes: 0,
        ..Rule::default()
    };
    ask(
        &computer,
        Request::SaveProfile(Profile {
            id: "p".into(),
            name: "Work".into(),
            groups: [("fun".to_owned(), rule)].into(),
            ..Profile::default()
        }),
    );
    ask(
        &computer,
        Request::LockNow {
            profile: "p".into(),
            minutes: 10,
        },
    );
    VIRTUAL.shell("input keyevent KEYCODE_HOME");
    // Told within a few seconds, then the app is left.
    VIRTUAL.within(40, "the phone did not take the lock", || {
        VIRTUAL.open(LOCKED);
        VIRTUAL.reaches(3, || VIRTUAL.front().contains(APP))
    });
    VIRTUAL.within(40, "no icon of the locked app", || {
        let others = state().others;
        others
            .iter()
            .any(|app| app.id == LOCKED && app.icon.is_some())
    });
    let phone = state().devices.remove(0);
    assert_eq!(phone.version, env!("CARGO_PKG_VERSION"));
    assert!(!phone.model.is_empty() && !phone.brand.is_empty());
    let installed = VIRTUAL.shell(&format!("dumpsys package {APP}"));
    assert!(installed.contains(concat!("versionName=", env!("CARGO_PKG_VERSION"))));
    // Removed on the computer, nothing of the phone is listed.
    ask(&computer, Request::Unpair(phone.id));
    assert!(state().devices.is_empty() && state().others.is_empty());
    let _ = fs::remove_dir_all(&folder);
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn t_and_024_a_block_screen_left_with_home_does_not_come_back() {
    set_up();
    left();
    sleep(Duration::from_secs(3));
    assert!(block_screen(), "no block screen");
    VIRTUAL.shell("input keyevent KEYCODE_HOME");
    sleep(Duration::from_secs(3));
    VIRTUAL.open(APP);
    VIRTUAL.within(10, "the app's own screens did not show", || !block_screen());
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

fn pid() -> String {
    VIRTUAL.try_shell(&format!("pidof {APP}"))
}

fn foreground() -> bool {
    VIRTUAL
        .shell(&format!("dumpsys activity services {APP}"))
        .contains("isForeground=true")
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn test_t_and_038_a_killed_service_blocks_again_within_10_seconds() {
    set_up();
    // Android waits longer before each restart of its own: 1, 4, 16 then 64 seconds.
    for turn in 1..=4 {
        VIRTUAL.shell("input keyevent KEYCODE_HOME");
        sleep(Duration::from_secs(8));
        let before = pid();
        VIRTUAL.shell(&format!("run-as {APP} kill -9 {before}"));
        assert!(
            VIRTUAL.reaches(10, || {
                let now = pid();
                !now.is_empty() && now != before
            }),
            "kill {turn}: not running again after 10 s"
        );
        left();
    }
    assert!(foreground(), "not in the foreground during a lock");
    VIRTUAL.switch_service(false);
    VIRTUAL.reinstall();
    VIRTUAL.put_data(&[LOCKED], Rule::default(), None);
    VIRTUAL.switch_service(true);
    sleep(Duration::from_secs(3));
    assert!(!foreground(), "in the foreground with no lock");
}

/// The frames of the windows of the app of this package drawn over the others.
fn overlays() -> usize {
    VIRTUAL
        .shell("dumpsys window windows")
        .split("Window #")
        .filter(|window| window.contains(APP) && window.contains("ty=ACCESSIBILITY_OVERLAY"))
        .count()
}

/// Opens an app in a floating window and puts it at `place`: left, top, right, bottom.
fn float(package: &str, place: &str) {
    VIRTUAL.shell(&format!("am force-stop {package}"));
    let found = VIRTUAL.shell(&format!("cmd package resolve-activity --brief {package}"));
    let activity = found.lines().last().unwrap();
    VIRTUAL.shell(&format!("am start --windowingMode 5 -n {activity}"));
    sleep(Duration::from_secs(2));
    let stacks = VIRTUAL.shell("am stack list");
    let task = stacks
        .lines()
        .find_map(|line| {
            let (id, name) = line.trim().strip_prefix("taskId=")?.split_once(": ")?;
            name.starts_with(package).then_some(id)
        })
        .unwrap();
    VIRTUAL.shell(&format!("am task resize {task} {place}"));
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn test_t_and_040_a_locked_app_in_a_floating_window_is_covered() {
    VIRTUAL.shell("settings put global enable_freeform_support 1");
    VIRTUAL.shell("settings put global force_resizable_activities 1");
    set_up();
    // The locked window is beside the one in use, as in split view.
    VIRTUAL.switch_service(false);
    float(LOCKED, "40 200 640 1100");
    float(FREE, "300 1200 1040 2200");
    VIRTUAL.switch_service(true);
    VIRTUAL.within(10, "no cover over the floating window", || overlays() == 1);
    // Held there: a cover that hid its window from the service would come and go.
    for _ in 0..6 {
        sleep(Duration::from_millis(700));
        assert_eq!(overlays(), 1, "the cover went away");
    }
    let windows = VIRTUAL.shell("dumpsys window windows");
    let cover = windows
        .split("Window #")
        .find(|window| window.contains(APP) && window.contains("ty=ACCESSIBILITY_OVERLAY"))
        .unwrap();
    assert!(
        cover.contains("frame=[40,200][640,1100]"),
        "not over the locked window: {cover}"
    );
    VIRTUAL.shell("input tap 340 650");
    VIRTUAL.within(10, "no block screen", || {
        VIRTUAL.front().contains(APP) && overlays() == 0
    });
    // As found: other tests do not expect floating windows.
    VIRTUAL.shell("settings delete global enable_freeform_support");
    VIRTUAL.shell("settings delete global force_resizable_activities");
    VIRTUAL.shell(&format!("am force-stop {FREE}"));
}

#[test]
#[ignore = "needs the virtual phone: `just android-e2e`"]
fn test_t_and_041_a_deep_floating_window_is_closed_and_the_block_screen_shows() {
    VIRTUAL.shell("settings put global enable_freeform_support 1");
    VIRTUAL.shell("settings put global force_resizable_activities 1");
    set_up();
    // Clock's settings are not open to other apps: only root puts them on top of it.
    VIRTUAL.adb(&["root"]);
    VIRTUAL.adb(&["wait-for-device"]);
    VIRTUAL.switch_service(false);
    float(LOCKED, "40 200 640 1100");
    let inner = "com.android.deskclock.settings.SettingsActivity";
    VIRTUAL.shell(&format!("am start --windowingMode 5 -n {LOCKED}/{inner}"));
    // Back as found: what root writes, the other tests could not read.
    VIRTUAL.adb(&["unroot"]);
    VIRTUAL.adb(&["wait-for-device"]);
    VIRTUAL.within(5, "Clock is not two screens deep", || {
        VIRTUAL.front().contains(inner)
    });
    VIRTUAL.switch_service(true);
    // The virtual phone hides a floating window under the block screen, some phones do not:
    // what shows it was closed is that Back took its screens down.
    VIRTUAL.within(15, "the floating window was not closed", || {
        VIRTUAL.front().contains(APP)
            && overlays() == 0
            && !VIRTUAL.shell("dumpsys activity activities").contains(inner)
    });
    VIRTUAL.shell("settings delete global enable_freeform_support");
    VIRTUAL.shell("settings delete global force_resizable_activities");
}
