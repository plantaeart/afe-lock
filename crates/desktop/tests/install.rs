//! Installing and uninstalling, in a home of the test's own (S-DESK-004).

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime};

use afe_lock_desktop::install_linux::{Home, install, uninstall};
use afe_lock_desktop::new_id;

struct Sim {
    root: PathBuf,
    home: Home,
}

impl Sim {
    /// A home of its own, with nothing installed. A space, as a home folder may have.
    fn root() -> PathBuf {
        let root = std::env::temp_dir().join(format!("afe-lock install {}", new_id()));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn installed() -> Sim {
        Sim::installed_in(Sim::root())
    }

    /// Installed from a program that only says how it was started.
    fn installed_in(root: PathBuf) -> Sim {
        let program = root.join("built");
        fs::write(&program, "#!/bin/sh\necho \"$1 $LD_LIBRARY_PATH\"\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let home = Home::under(&root);
        let env = [("LD_LIBRARY_PATH", "/lib/of it's own".to_owned())];
        install(&home, &program, &env).unwrap();
        Sim { root, home }
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }
}

impl Drop for Sim {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const UNIT: &str = ".config/systemd/user/afe-lock.service";
const ENTRY: &str = ".local/share/applications/afe-lock.desktop";

#[test]
fn test_t_desk_024_the_service_starts_with_the_desktop_session() {
    let sim = Sim::installed();
    let unit = sim.read(UNIT);
    assert!(unit.contains("WantedBy=graphical-session.target"));
    assert!(unit.contains("PartOf=graphical-session.target"));
    let started = sim.root.join(".local/bin/afe-lock");
    assert!(unit.contains(&format!("ExecStart=\"{}\" service", started.display())));
    // What the unit starts runs the program with what it was built to run with.
    let output = Command::new(started).arg("service").output().unwrap();
    assert_eq!(output.stdout, b"service /lib/of it's own\n");
}

#[test]
fn test_t_desk_069_the_app_restarts_as_the_installed_one() {
    let sim = Sim::installed();
    let command = sim.home.restart();
    let program = sim.root.join(".local/bin/afe-lock");
    assert_eq!(command.get_program(), program.as_os_str());
    let dropped: Vec<_> = command
        .get_envs()
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    assert_eq!(dropped, ["LD_LIBRARY_PATH", "VK_ADD_DRIVER_FILES"]);
}

#[test]
fn test_t_desk_025_the_service_is_restarted_however_it_ended() {
    let unit = Sim::installed().read(UNIT);
    for line in [
        "Restart=always",
        "RestartSec=2",
        "StartLimitIntervalSec=0",
        // A window it opened lives through a restart, an update's included.
        "KillMode=process",
    ] {
        assert!(unit.lines().any(|l| l == line), "{line}");
    }
}

#[test]
fn test_t_desk_051_an_icon_index_made_by_another_app_does_not_hide_the_logo() {
    let root = Sim::root();
    let icons = root.join(".local/share/icons/hicolor");
    fs::create_dir_all(icons.join("scalable/apps")).unwrap();
    fs::write(icons.join("icon-theme.cache"), "another app's").unwrap();
    let before = SystemTime::now() - Duration::from_secs(3600);
    for path in [icons.join("icon-theme.cache"), icons.clone()] {
        fs::File::open(path).unwrap().set_modified(before).unwrap();
    }

    let _sim = Sim::installed_in(root);

    // The desktop trusts the index until its folder is newer, to the second.
    let changed = |path: PathBuf| fs::metadata(path).unwrap().modified().unwrap();
    let index = changed(icons.join("icon-theme.cache"));
    assert!(changed(icons) >= index + Duration::from_secs(1));
}

#[test]
fn test_t_desk_073_the_block_screen_and_warning_have_the_apps_logo_in_the_dock() {
    let sim = Sim::installed();
    let windows = ["afe-lock-blocked", "afe-lock-warning"];
    let path = |window: &str| format!(".local/share/applications/{window}.desktop");
    for window in windows {
        let entry = sim.read(&path(window));
        for line in ["Icon=afe-lock", "NoDisplay=true"] {
            assert!(entry.lines().any(|l| l == line), "{window}: {line}");
        }
        assert!(entry.contains(&format!("StartupWMClass={window}\n")));
    }
    uninstall(&sim.home).unwrap();
    for window in windows {
        assert!(!sim.root.join(path(window)).exists(), "{window}");
    }
}

#[test]
fn test_t_desk_030_uninstalling_removes_what_was_added_and_keeps_the_data() {
    let sim = Sim::installed();
    let data = sim.root.join(".local/share/afe-lock/afe-lock.db");
    fs::create_dir_all(data.parent().unwrap()).unwrap();
    fs::write(&data, "kept").unwrap();
    let entry = sim.read(ENTRY);
    assert!(entry.contains("Name=AFE lock"));
    let added = [
        UNIT,
        ENTRY,
        ".local/bin/afe-lock",
        ".local/lib/afe-lock/afe-lock",
        ".local/share/icons/hicolor/scalable/apps/afe-lock.svg",
        // The top bar's.
        ".local/share/icons/hicolor/scalable/apps/afe-lock-tray.svg",
    ];
    for path in added {
        assert!(sim.root.join(path).exists(), "{path}");
    }

    uninstall(&sim.home).unwrap();
    for path in added {
        assert!(!sim.root.join(path).exists(), "{path}");
    }
    assert_eq!(fs::read_to_string(&data).unwrap(), "kept");
    // A second time changes nothing.
    uninstall(&sim.home).unwrap();
}

#[test]
fn test_t_desk_075_the_menu_entry_is_described_in_french_too() {
    let sim = Sim::installed();
    let entry = fs::read_to_string(sim.root.join(ENTRY)).unwrap();
    assert!(entry.contains("\nComment=Block distracting apps\n"));
    assert!(entry.contains("\nComment[fr]=Bloque les applis"));
}
