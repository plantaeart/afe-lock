//! The same checks on any phone (`just phone-check`): what is blocked, what survives, and
//! what the app costs while it watches. The phone is left as it was found: other
//! accessibility services stay, the app's own data is put back, the lock lasts a few
//! minutes at most. No picture is taken, and on a real phone the only apps opened hold
//! nothing personal: the calculator, locked, and the clock, free. The others show the
//! owner's things, so the never-locked ones are checked on the virtual phone only.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

mod common;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use afe_lock_core::Rule;
use common::{APP, CODE, PLUGGED as PHONE};

/// Seconds each cost is measured over.
const MEASURED: u64 = 60;
/// Minutes the test lock lasts: the phone frees itself if the test dies.
const LOCK: u32 = 10;

fn pause(seconds: u64) {
    sleep(Duration::from_secs(seconds));
}

fn home() {
    PHONE.shell("input keyevent KEYCODE_HOME");
    pause(2);
}

fn pid() -> String {
    PHONE.try_shell(&format!("pidof {APP}"))
}

/// Opens `package` and says whether it was left for the block screen.
fn left(package: &str) -> bool {
    home();
    PHONE.open(package);
    PHONE.reaches(15, || PHONE.front().contains(APP))
}

/// Opens `package` and says whether it is still in front a moment later.
fn stays(package: &str) -> bool {
    home();
    PHONE.open(package);
    pause(5);
    PHONE.front().contains(package)
}

/// The CPU milliseconds and the bytes written by the app's process so far.
fn used() -> Option<(u64, u64)> {
    let pid = pid();
    let run_as = PHONE.run_as();
    let stat = PHONE.try_shell(&format!("{run_as} cat /proc/{pid}/stat"));
    // The name, in brackets, may hold spaces: count from what follows it.
    let fields: Vec<&str> = stat.rsplit_once(") ")?.1.split(' ').collect();
    let ticks: u64 = fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?;
    let io = PHONE.try_shell(&format!("{run_as} cat /proc/{pid}/io"));
    let written = io
        .lines()
        .find_map(|line| line.strip_prefix("write_bytes: "));
    // A tick of the kernel's clock is 10 ms on Android.
    Some((ticks * 10, written?.parse().ok()?))
}

/// What a minute costs, in words.
fn cost() -> String {
    let before = used();
    pause(MEASURED);
    match before.zip(used()) {
        Some(((cpu, written), (cpu_after, written_after))) => format!(
            "{} ms of CPU, {} KB written per minute",
            (cpu_after.saturating_sub(cpu)) * 60 / MEASURED,
            (written_after.saturating_sub(written)) / 1024 * 60 / MEASURED
        ),
        None => "not measured: the process changed".into(),
    }
}

/// When the screen last came on, to tell whether it did during a measurement.
fn last_wake() -> Option<String> {
    PHONE.shell("dumpsys power").lines().find_map(|line| {
        let time = line.trim().strip_prefix("mLastWakeTime=")?;
        time.split(' ').next().map(str::to_owned)
    })
}

fn overlay() -> bool {
    let windows = PHONE.shell("dumpsys window windows");
    windows
        .split("Window #")
        .any(|window| window.contains(APP) && window.contains("ACCESSIBILITY_OVERLAY"))
}

/// Takes the app out of the recent apps, which destroys its screen.
fn dismiss_screen() -> bool {
    let tasks = PHONE.shell("dumpsys activity activities");
    let id = tasks.lines().find_map(|line| {
        let task = line.trim().strip_prefix("* Task{")?;
        task.contains(&format!(":{APP} "))
            .then(|| task.split('#').nth(1)?.split(' ').next())?
    });
    let Some(id) = id else { return false };
    PHONE.try_shell(&format!("am stack remove {id}"));
    pause(5);
    true
}

/// Puts back what the run changes, also when it fails half way.
struct AsFound {
    installed: bool,
    data: Option<Vec<u8>>,
    stay_on: String,
    folder: PathBuf,
}

impl AsFound {
    fn note(folder: PathBuf) -> AsFound {
        let installed = PHONE
            .shell(&format!("pm list packages --user {} {APP}", PHONE.user()))
            .lines()
            .any(|line| line == format!("package:{APP}"));
        let data = installed.then(|| {
            let run_as = PHONE.run_as();
            assert!(
                PHONE.try_shell(&format!("{run_as} echo ok")) == "ok",
                "the installed afe-lock is not a debug build: its data cannot be kept. Uninstall it first."
            );
            PHONE.bytes(&format!("{run_as} sh -c 'tar -c files 2>/dev/null'"))
        });
        AsFound {
            installed,
            data,
            stay_on: PHONE.shell("settings get global stay_on_while_plugged_in"),
            folder,
        }
    }
}

impl Drop for AsFound {
    fn drop(&mut self) {
        PHONE.try_shell("input keyevent KEYCODE_WAKEUP");
        PHONE.switch_service(false);
        PHONE.reinstall();
        if !self.installed {
            PHONE.shell(&format!("pm uninstall --user {} {APP}", PHONE.user()));
        } else if let Some(data) = &self.data {
            let kept = self.folder.join("data.tar");
            std::fs::write(&kept, data).unwrap();
            PHONE.adb(&[
                "push",
                kept.to_str().unwrap(),
                "/data/local/tmp/afe-lock.tar",
            ]);
            PHONE.try_shell(&format!(
                "{} sh -c 'rm -rf files/data && tar -x -f /data/local/tmp/afe-lock.tar'",
                PHONE.run_as()
            ));
            PHONE.try_shell("rm /data/local/tmp/afe-lock.tar");
            std::fs::remove_file(kept).unwrap();
            PHONE.switch_service(true);
        }
        match self.stay_on.as_str() {
            "null" => PHONE.shell("settings delete global stay_on_while_plugged_in"),
            value => PHONE.shell(&format!(
                "settings put global stay_on_while_plugged_in {value}"
            )),
        };
    }
}

/// Android can replace the app's screen while it starts, as right after an update: this makes
/// it happen, again and again, with the installed app, which keeps its data.
#[test]
#[ignore = "needs a phone with the app installed: `just phone-check`"]
fn test_t_and_032_a_screen_replaced_at_start_is_still_drawn() {
    let screen = format!("{APP}/{CODE}.MainActivity");
    let copy = "/data/local/tmp/afe-lock-again.apk";
    let installed = PHONE.shell(&format!("pm path {APP} | grep base.apk"));
    PHONE.shell(&format!(
        "cp {} {copy}",
        installed.trim_start_matches("package:")
    ));
    // Seconds between the two openings.
    let gaps = ["0.03", "0.06", "0.1", "0.13", "0.16", "0.08"];
    let user = PHONE.user();
    for (turn, gap) in gaps.iter().cycle().take(12).enumerate() {
        // Out of the recent apps, so that Android does not bring it back by itself.
        PHONE.shell("input keyevent KEYCODE_HOME");
        PHONE.try_shell(&format!(
            "for t in $(dumpsys activity recents | grep -E 'Task\\{{.*{APP}' | grep -oE '#[0-9]+' \
             | tr -d '#' | sort -u); do am stack remove $t; done"
        ));
        PHONE.shell(&format!(
            "pm install --user {user} -r {copy} >/dev/null; am start -n {screen} >/dev/null 2>&1; sleep {gap}; \
             am start -n {screen} --activity-clear-task >/dev/null 2>&1"
        ));
        pause(6);
        let drawn = PHONE.try_shell(&format!(
            "dumpsys activity top | awk '$1==\"ACTIVITY\"{{on=($2==\"{screen}\")}} on' \
             | grep -c GpuiView"
        ));
        assert_eq!(drawn, "1", "try {turn}, {gap} s apart: blank or crashed");
    }
    PHONE.shell(&format!("rm {copy}"));
}

/// By name: vendors' calculators do not answer to the calculator category.
fn calculator() -> Option<String> {
    PHONE
        .shell("pm list packages calculator")
        .lines()
        .filter_map(|line| line.strip_prefix("package:"))
        .find(|package| PHONE.resolve(package).is_some())
        .map(str::to_owned)
}

/// The calculator locked with no warning on a phone put back as it was when dropped.
fn calculator_locked() -> (AsFound, String) {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/phone-check");
    std::fs::create_dir_all(&folder).unwrap();
    let locked = calculator().expect("the phone has a calculator");
    let found = AsFound::note(folder);
    home();
    PHONE.switch_service(false);
    PHONE.reinstall();
    let rule = Rule {
        warning_minutes: 0,
        ..Rule::default()
    };
    PHONE.put_data(&[&locked], rule, Some(LOCK));
    PHONE.switch_service(true);
    (found, locked)
}

#[test]
#[ignore = "needs a phone: `just phone-check`"]
fn test_t_and_033_back_on_a_block_screen_goes_home_not_to_the_app() {
    let (_found, locked) = calculator_locked();
    assert!(left(&locked), "covered; in front: {}", PHONE.front());
    pause(3);
    PHONE.shell("input keyevent KEYCODE_BACK");
    pause(3);
    let front = PHONE.front();
    assert!(!front.contains(APP) && !front.contains(&locked), "{front}");
}

#[test]
#[ignore = "needs a phone: `just phone-check`"]
fn test_t_and_034_a_locked_app_opened_again_is_covered_and_stays_so() {
    let (_found, locked) = calculator_locked();
    for turn in 1..=3 {
        assert!(left(&locked), "opening {turn}: {}", PHONE.front());
        pause(3);
        let front = PHONE.front();
        assert!(front.contains(APP), "opening {turn} did not stay: {front}");
    }
}

#[test]
#[ignore = "needs a phone: `just phone-check`"]
fn a_phone_blocks_keeps_blocking_and_stays_cheap() {
    let shell = |command: &str| PHONE.shell(command);
    assert!(
        !PHONE
            .shell("dumpsys window")
            .contains("isKeyguardShowing=true"),
        "unlock the phone first"
    );
    let model = shell("getprop ro.product.model");
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/phone-check")
        .join(model.replace(|c: char| !c.is_ascii_alphanumeric(), "-"));
    std::fs::create_dir_all(&folder).unwrap();

    let virtual_phone = shell("getprop ro.boot.qemu") == "1";
    // The virtual phone's image may have no calculator: its clock is locked instead.
    let locked = calculator()
        .or_else(|| virtual_phone.then(|| "com.google.android.deskclock".into()))
        .expect("the phone has a calculator");
    // Put in the locked group, and opened, on the virtual phone only.
    let never = if virtual_phone {
        vec![
            shell("telecom get-default-dialer"),
            PHONE
                .resolve("-a android.settings.SETTINGS")
                .unwrap_or_else(|| "com.android.settings".into()),
        ]
    } else {
        Vec::new()
    };

    let found = AsFound::note(folder.clone());
    home();
    PHONE.switch_service(false);
    PHONE.reinstall();
    PHONE.try_shell(&format!("dumpsys deviceidle whitelist +{APP}"));
    shell("svc power stayon usb");
    let rule = Rule {
        warning_minutes: 0,
        ..Rule::default()
    };
    let group: Vec<&str> = std::iter::once(&locked)
        .chain(&never)
        .map(String::as_str)
        .collect();
    PHONE.put_data(&group, rule.clone(), Some(LOCK));
    PHONE.switch_service(true);

    let mut checks = vec![("the locked app is left for the block screen", left(&locked))];
    let clock = PHONE
        .resolve("-a android.intent.action.SHOW_ALARMS")
        .filter(|clock| *clock != locked)
        .or_else(|| virtual_phone.then(|| "com.google.android.contacts".into()));
    if let Some(free) = clock {
        checks.push(("a free app stays", stays(&free)));
    }
    if let [dialer, settings] = &never[..] {
        checks.push(("the dialer in the locked group stays", stays(dialer)));
        checks.push(("Settings in the locked group stays", stays(settings)));
    }

    let before = pid();
    left(&locked);
    shell("input keyevent KEYCODE_BACK");
    pause(5);
    checks.push((
        "Back on the block screen keeps the app running",
        pid() == before,
    ));
    checks.push(("and still locks", left(&locked)));
    let before = pid();
    if dismiss_screen() {
        checks.push((
            "removing it from the recent apps keeps it running",
            pid() == before,
        ));
        checks.push(("and still locks after that", left(&locked)));
    }

    home();
    let with_lock = cost();

    // A daily time of a minute, with its warning: counted, warned, then left.
    PHONE.switch_service(false);
    PHONE.reinstall();
    let daily = Rule {
        warning_minutes: 1,
        daily_minutes: Some(1),
        ..rule
    };
    PHONE.put_data(&[&locked], daily, None);
    PHONE.switch_service(true);
    home();
    PHONE.open(&locked);
    checks.push((
        "a countdown shows above the app",
        PHONE.reaches(20, overlay),
    ));
    checks.push((
        "the app is left when its daily time is used up",
        PHONE.reaches(90, || PHONE.front().contains(APP)),
    ));

    // Last: a phone with a PIN stays locked afterwards, and nothing here can unlock it.
    home();
    shell("input keyevent KEYCODE_SLEEP");
    let woken = last_wake();
    pause(10);
    let mut asleep = cost();
    if last_wake() != woken {
        asleep = "not measured: the phone was woken".into();
    }
    drop(found);

    let mut report = format!(
        "# Phone check\n\n{model}, Android {}, {}\n\nLocked: `{locked}`.\n\n| Check | Result |\n| --- | --- |\n",
        shell("getprop ro.build.version.release"),
        shell("getprop ro.product.cpu.abi"),
    );
    for (check, passed) in &checks {
        let result = if *passed { "pass" } else { "FAIL" };
        writeln!(report, "| {check} | {result} |").unwrap();
    }
    write!(
        report,
        "\n| While | Cost |\n| --- | --- |\n| a lock holds, home screen | {with_lock} |\n| a lock holds, screen off (USB plugged) | {asleep} |\n"
    )
    .unwrap();
    std::fs::write(folder.join("report.md"), &report).unwrap();
    println!("{report}");
    assert!(
        checks.iter().all(|(_, passed)| *passed),
        "see the FAIL lines above"
    );
}
