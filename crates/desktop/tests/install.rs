//! Installing and uninstalling, in a home of the test's own (S-DESK-004).

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::process::Command;

use afe_lock_desktop::install_linux::{Home, install, uninstall};
use afe_lock_desktop::new_id;

struct Sim {
    root: PathBuf,
    home: Home,
}

impl Sim {
    /// Installed from a program that only says how it was started.
    fn installed() -> Sim {
        // A space, as a home folder may have.
        let root = std::env::temp_dir().join(format!("afe-lock install {}", new_id()));
        fs::create_dir_all(&root).unwrap();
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
fn test_t_desk_025_the_service_is_restarted_however_it_ended() {
    let unit = Sim::installed().read(UNIT);
    for line in ["Restart=always", "RestartSec=2", "StartLimitIntervalSec=0"] {
        assert!(unit.lines().any(|l| l == line), "{line}");
    }
}

#[test]
fn test_t_desk_030_uninstalling_removes_what_was_added_and_keeps_the_data() {
    let sim = Sim::installed();
    let data = sim.root.join(".local/share/afe-lock/afe-lock.db");
    fs::create_dir_all(data.parent().unwrap()).unwrap();
    fs::write(&data, "kept").unwrap();
    let entry = sim.read(ENTRY);
    assert!(entry.contains("Name=afe-lock"));
    let added = [
        UNIT,
        ENTRY,
        ".local/bin/afe-lock",
        ".local/lib/afe-lock/afe-lock",
        ".local/share/icons/hicolor/scalable/apps/afe-lock.svg",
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
