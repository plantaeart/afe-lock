//! Installing a downloaded release, from a folder that stands for GitHub (S-UI-005).

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::process::Command;

use afe_lock_desktop::{new_id, update};

#[test]
fn test_t_desk_067_a_downloaded_release_installs_itself() {
    let root = std::env::temp_dir().join(format!("afe-lock-release-{}", new_id()));
    let release = root.join("download/v9.9.9");
    fs::create_dir_all(&release).unwrap();
    // The released program only says how it was started, and with which libraries.
    let said = root.join("said");
    let program = root.join("afe-lock");
    let script = format!(
        "#!/bin/sh\necho \"$1 $LD_LIBRARY_PATH\" > '{}'\n",
        said.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(release.join("afe-lock-9.9.9-linux-x86_64.tar.gz"))
        .arg("-C")
        .arg(&root)
        .arg("./afe-lock")
        .status()
        .unwrap();
    assert!(packed.success());
    let releases = format!("file://{}", root.display());

    update::install(&releases, "9.9.9").unwrap();
    assert_eq!(fs::read_to_string(&said).unwrap(), "install \n");

    let missing = update::install(&releases, "9.9.8").unwrap_err();
    assert!(missing.to_string().starts_with("curl"), "{missing}");
    let _ = fs::remove_dir_all(&root);
}
