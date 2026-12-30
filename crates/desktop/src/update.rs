//! Looking for a newer release and installing it, with the computer's own `curl` and `tar`
//! (S-UI-005 R14, R15).

use std::env;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::Path;
use std::process::Command;

use afe_lock_core::RELEASES;

use crate::store::new_id;

/// What `command` printed, when it did what was asked.
fn run(command: &mut Command) -> io::Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let done = command.output()?;
    if done.status.success() {
        return Ok(String::from_utf8_lossy(&done.stdout).into_owned());
    }
    let why = String::from_utf8_lossy(&done.stderr);
    Err(io::Error::other(format!("{name}: {}", why.trim())))
}

fn curl() -> Command {
    let mut command = Command::new("curl");
    command.args(["--fail", "--silent", "--show-error", "--location"]);
    command
}

/// The address of the newest release's page.
pub fn latest() -> io::Result<String> {
    run(curl()
        .args(["--max-time", "15", "--output", "/dev/null"])
        .args(["--write-out", "%{url_effective}"])
        .arg(format!("{RELEASES}/latest")))
}

/// Downloads the program of `version` from `releases` and lets it install itself.
pub fn install(releases: &str, version: &str) -> io::Result<()> {
    let folder = env::temp_dir().join(format!("afe-lock-update-{}", new_id()));
    // For this user alone, and new: nobody else can put a program in it.
    DirBuilder::new().mode(0o700).create(&folder)?;
    let installed = fetch(releases, version, &folder);
    let _ = fs::remove_dir_all(&folder);
    installed
}

fn fetch(releases: &str, version: &str, folder: &Path) -> io::Result<()> {
    let archive = folder.join("release.tar.gz");
    run(curl()
        .args(["--max-time", "600", "--output"])
        .arg(&archive)
        .arg(format!(
            "{releases}/download/v{version}/afe-lock-{version}-linux-x86_64.tar.gz"
        )))?;
    run(Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(folder)
        .arg("./afe-lock"))?;
    // A build from this project's own shell runs with its libraries; a release must not.
    run(Command::new(folder.join("afe-lock"))
        .arg("install")
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("VK_ADD_DRIVER_FILES"))?;
    Ok(())
}
