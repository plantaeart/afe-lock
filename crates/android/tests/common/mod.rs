//! A phone over adb, and the data the tests put on it.

// Each test file uses its part.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use afe_lock_android::*;
use afe_lock_core::*;
use afe_lock_desktop::*;

/// The debug build the tests install, beside the app in use.
pub const APP: &str = "io.github.plantaeart.afelock.test";
/// Where its classes are, in a debug build as in a release.
pub const CODE: &str = "io.github.plantaeart.afelock";

/// Which device adb speaks to.
pub struct Device(pub &'static [&'static str]);

/// The virtual phone only: its test reboots and wipes settings, never a real phone's.
pub const VIRTUAL: Device = Device(&["-e"]);
/// The one in `ANDROID_SERIAL`, or the only one there is.
pub const PLUGGED: Device = Device(&[]);

impl Device {
    fn output(&self, args: &[&str]) -> Output {
        if self.0.is_empty() {
            guest_only();
        }
        Command::new("adb")
            .args(self.0)
            .args(args)
            .output()
            .expect("adb runs")
    }

    /// The user the phone is on: the tests install and read for that one alone.
    pub fn user(&self) -> String {
        self.shell("am get-current-user")
    }

    /// `run-as` the app, as installed for that user.
    pub fn run_as(&self) -> String {
        format!("run-as {APP} --user {}", self.user())
    }

    pub fn adb(&self, args: &[&str]) -> String {
        let done = self.output(args);
        assert!(
            done.status.success(),
            "adb {args:?}: {}",
            String::from_utf8_lossy(&done.stderr)
        );
        String::from_utf8_lossy(&done.stdout).trim().to_owned()
    }

    pub fn shell(&self, command: &str) -> String {
        self.adb(&["shell", command])
    }

    /// What a command says, also when the phone refuses it: vendors forbid some.
    pub fn try_shell(&self, command: &str) -> String {
        let done = self.output(&["shell", command]);
        String::from_utf8_lossy(&done.stdout).trim().to_owned()
    }

    /// Bytes a command writes, a picture or an archive.
    pub fn bytes(&self, command: &str) -> Vec<u8> {
        self.output(&["exec-out", command]).stdout
    }

    /// The activity in front.
    pub fn front(&self) -> String {
        self.shell(
            "dumpsys activity activities | grep -m1 -E 'topResumedActivity|mResumedActivity' || true",
        )
    }

    /// Tries for a while: Android does things in its own time.
    pub fn reaches(&self, seconds: u64, mut done: impl FnMut() -> bool) -> bool {
        for _ in 0..seconds * 2 {
            if done() {
                return true;
            }
            sleep(Duration::from_millis(500));
        }
        false
    }

    pub fn within(&self, seconds: u64, what: &str, done: impl FnMut() -> bool) {
        assert!(
            self.reaches(seconds, done),
            "{what}; in front: {}",
            self.front()
        );
    }

    /// The package an intent opens, if the phone has one.
    pub fn resolve(&self, intent: &str) -> Option<String> {
        let found = self.try_shell(&format!("cmd package resolve-activity --brief {intent}"));
        let (package, _) = found.lines().last()?.split_once('/')?;
        // The chooser between several is not an app.
        (package != "android").then(|| package.to_owned())
    }

    /// As a tap on its icon.
    pub fn open(&self, package: &str) {
        let found = self.shell(&format!("cmd package resolve-activity --brief {package}"));
        let activity = found.lines().last().unwrap();
        self.shell(&format!(
            "am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n {activity}"
        ));
    }

    /// The phone's time, as the app will count it.
    pub fn now(&self) -> Tick {
        let uptime = self.shell("cat /proc/uptime");
        let seconds = uptime.split('.').next().unwrap().parse().unwrap();
        Tick {
            utc: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
                .cast_signed(),
            offset: 0,
            boot: self
                .shell("settings get global boot_count")
                .parse()
                .unwrap(),
            mono: seconds,
            synced: false,
        }
    }

    /// Installs over the app, which ends its process: what it holds in memory would
    /// otherwise be saved over data put in place.
    pub fn reinstall(&self) {
        self.adb(&[
            "install",
            "--user",
            &self.user(),
            "-r",
            apk().to_str().unwrap(),
        ]);
    }

    /// A group of `apps` under `rule`, locked for `minutes` when given, saved as the app
    /// saves it and put in place of the app's data. The app is not running.
    pub fn put_data(&self, apps: &[&str], rule: Rule, minutes: Option<u32>) {
        self.put_profile(apps, rule, minutes, None);
    }

    /// [`Device::put_data`], locked every day from `from` to `to`, as `21:45`, when given.
    pub fn put_profile(
        &self,
        apps: &[&str],
        rule: Rule,
        minutes: Option<u32>,
        hours: Option<(&str, &str)>,
    ) {
        let folder = std::env::temp_dir().join(format!("afe-lock-phone-{}", new_id()));
        let installed = apps.iter().map(|&id| Entry {
            id: id.into(),
            name: id.into(),
            wm_class: None,
            icon: None,
            kind: None,
        });
        let phone = Phone::new(installed.collect(), [].into());
        let mut service = Service::open(&folder, phone, self.now());
        let seen = Seen {
            front: None,
            screen_off: false,
            seeing: true,
            windowed: Vec::new(),
        };
        look(&mut service, seen, self.now());
        let apps = apps.iter().map(|&id| App {
            platform: Platform::Phone,
            id: id.into(),
        });
        let mut requests = vec![
            Request::SaveGroup(Group {
                id: "fun".into(),
                name: "Fun".into(),
                apps: apps.collect(),
                ..Group::default()
            }),
            Request::SaveProfile(Profile {
                daily_days: if rule.is_timed() {
                    afe_lock_core::EVERY_DAY.to_vec()
                } else {
                    Vec::new()
                },
                id: "p".into(),
                name: "Evenings without any distraction".into(),
                weekly: hours
                    .map(|(from, to)| Weekly {
                        days: afe_lock_core::EVERY_DAY.to_vec(),
                        from: from.parse().unwrap(),
                        to: to.parse().unwrap(),
                    })
                    .into_iter()
                    .collect(),
                groups: [("fun".into(), rule)].into(),
                ..Profile::default()
            }),
        ];
        requests.extend(minutes.map(|minutes| Request::LockNow {
            profile: "p".into(),
            minutes,
        }));
        for request in requests {
            service.handle(request).unwrap();
        }
        self.try_shell("rm -rf /data/local/tmp/afe-lock");
        self.adb(&["push", folder.to_str().unwrap(), "/data/local/tmp/afe-lock"]);
        std::fs::remove_dir_all(&folder).unwrap();
        // A debug app lets the shell write in its own folder.
        self.shell(&format!(
            "{} sh -c 'mkdir -p files && rm -rf files/data && cp -r /data/local/tmp/afe-lock files/data'",
            self.run_as()
        ));
        self.shell("rm -rf /data/local/tmp/afe-lock");
    }

    /// The accessibility services switched on, without ours.
    pub fn other_services(&self) -> String {
        let all = self.shell("settings get secure enabled_accessibility_services");
        all.split(':')
            .filter(|service| *service != "null" && !service.starts_with(&format!("{APP}/")))
            .collect::<Vec<_>>()
            .join(":")
    }

    /// Switched on or off; on, it is waited for.
    pub fn switch_service(&self, on: bool) {
        let runs = || {
            let state = self.shell("dumpsys accessibility");
            state.contains("label=AFE lock TEST,") && state.contains("Crashed services:{}")
        };
        self.set_service(on);
        // Android may leave it marked as crashed after the kill of an earlier install,
        // which off and on again clears. A real crash shows both times.
        if on && !self.reaches(10, runs) {
            self.set_service(false);
            self.set_service(true);
            self.within(10, "the service does not run", runs);
        }
    }

    /// Ours added to the others, or taken out: theirs stay as they were.
    fn set_service(&self, on: bool) {
        let mut services = self.other_services();
        if on {
            if !services.is_empty() {
                services.push(':');
            }
            services.push_str(&format!("{APP}/{CODE}.BlockService"));
        }
        if services.is_empty() {
            self.shell("settings delete secure enabled_accessibility_services");
        } else {
            self.shell(&format!(
                "settings put secure enabled_accessibility_services {services}"
            ));
        }
        if on {
            self.shell("settings put secure accessibility_enabled 1");
        } else {
            // Gone before the app is touched: a service whose app is killed while it is
            // bound stays marked as crashed.
            self.reaches(10, || {
                !self
                    .shell("dumpsys accessibility")
                    .contains("label=AFE lock TEST,")
            });
            sleep(Duration::from_secs(3));
        }
    }
}

/// A real phone is only tested in its Guest user (AGENTS.md): asked before every command.
fn guest_only() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/guest-only.sh");
    let allowed = Command::new("bash")
        .arg(script)
        .status()
        .expect("bash runs");
    assert!(allowed.success(), "the phone is not on its Guest user");
}

pub fn apk() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk")
}
