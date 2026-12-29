//! The same checks on any phone (`just phone-check`): what is blocked, what survives, and
//! what the app costs while it watches. The phone is left as it was found: other
//! accessibility services stay, the app's own data is put back, only the calculator is
//! locked and for a few minutes at most.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

mod common;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use afe_lock_core::Rule;
use common::{APP, PLUGGED as PHONE};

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
    let stat = PHONE.try_shell(&format!("run-as {APP} cat /proc/{pid}/stat"));
    // The name, in brackets, may hold spaces: count from what follows it.
    let fields: Vec<&str> = stat.rsplit_once(") ")?.1.split(' ').collect();
    let ticks: u64 = fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?;
    let io = PHONE.try_shell(&format!("run-as {APP} cat /proc/{pid}/io"));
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
            .shell(&format!("pm list packages {APP}"))
            .lines()
            .any(|line| line == format!("package:{APP}"));
        let data = installed.then(|| {
            assert!(
                PHONE.try_shell(&format!("run-as {APP} echo ok")) == "ok",
                "the installed afe-lock is not a debug build: its data cannot be kept. Uninstall it first."
            );
            PHONE.bytes(&format!("run-as {APP} sh -c 'tar -c files 2>/dev/null'"))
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
            PHONE.adb(&["uninstall", APP]);
        } else if let Some(data) = &self.data {
            let kept = self.folder.join("data.tar");
            std::fs::write(&kept, data).unwrap();
            PHONE.adb(&[
                "push",
                kept.to_str().unwrap(),
                "/data/local/tmp/afe-lock.tar",
            ]);
            PHONE.try_shell(&format!(
                "run-as {APP} sh -c 'rm -rf files/data && tar -x -f /data/local/tmp/afe-lock.tar'"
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

    let calculator = "-a android.intent.action.MAIN -c android.intent.category.APP_CALCULATOR";
    let locked = PHONE
        .resolve(calculator)
        .unwrap_or_else(|| "com.google.android.deskclock".into());
    let free = PHONE
        .resolve("-a android.intent.action.SHOW_ALARMS")
        .filter(|clock| *clock != locked)
        .unwrap_or_else(|| "com.google.android.contacts".into());
    let dialer = shell("telecom get-default-dialer");
    let settings = PHONE
        .resolve("-a android.settings.SETTINGS")
        .unwrap_or_else(|| "com.android.settings".into());

    let found = AsFound::note(folder.clone());
    home();
    PHONE.switch_service(false);
    PHONE.reinstall();
    PHONE.try_shell(&format!(
        "pm grant {APP} android.permission.POST_NOTIFICATIONS"
    ));
    PHONE.try_shell(&format!("dumpsys deviceidle whitelist +{APP}"));
    shell("svc power stayon usb");
    let rule = Rule {
        warning_minutes: 0,
        ..Rule::default()
    };
    PHONE.put_data(&[&locked, &dialer, &settings], rule.clone(), Some(LOCK));
    PHONE.switch_service(true);

    let mut checks = vec![
        ("a free app stays", stays(&free)),
        ("the locked app is left for the block screen", left(&locked)),
        ("the dialer in the locked group stays", stays(&dialer)),
        ("Settings in the locked group stays", stays(&settings)),
    ];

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
    PHONE.open(&free);
    let with_lock = cost();
    shell("input keyevent KEYCODE_SLEEP");
    pause(10);
    let asleep = cost();
    shell("input keyevent KEYCODE_WAKEUP");
    shell("wm dismiss-keyguard");
    pause(3);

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
    if !PHONE
        .shell("dumpsys window")
        .contains("isKeyguardShowing=true")
    {
        home();
        PHONE.open(&locked);
        let warned = PHONE.reaches(20, overlay);
        checks.push(("a countdown shows above the app", warned));
        if warned && PHONE.front().contains(&locked) {
            std::fs::write(folder.join("countdown.png"), PHONE.bytes("screencap -p")).unwrap();
        }
        checks.push((
            "the app is left when its daily time is used up",
            PHONE.reaches(90, || PHONE.front().contains(APP)),
        ));
    }
    drop(found);

    let mut report = format!(
        "# Phone check\n\n{model}, Android {}, {}\n\nLocked: `{locked}`. Free: `{free}`.\n\n| Check | Result |\n| --- | --- |\n",
        shell("getprop ro.build.version.release"),
        shell("getprop ro.product.cpu.abi"),
    );
    for (check, passed) in &checks {
        let result = if *passed { "pass" } else { "FAIL" };
        writeln!(report, "| {check} | {result} |").unwrap();
    }
    write!(
        report,
        "\n| While | Cost |\n| --- | --- |\n| a lock holds, another app in front | {with_lock} |\n| a lock holds, screen off (USB plugged: the phone stays awake) | {asleep} |\n"
    )
    .unwrap();
    std::fs::write(folder.join("report.md"), &report).unwrap();
    println!("{report}");
    assert!(
        checks.iter().all(|(_, passed)| *passed),
        "see the FAIL lines above"
    );
}
