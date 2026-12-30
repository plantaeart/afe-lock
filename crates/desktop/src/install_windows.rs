//! Adds afe-lock to a Windows user: the program, its start at login and its Start menu
//! entry (S-DESK-005 R7). The data is left alone. No administrator rights are needed.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use winsafe::prelude::*;
use winsafe::{self as w, co};

use crate::name::{slug, title};

/// The value of the registry `Run` key that starts afe-lock at login.
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// The folders of a user that an installation writes to.
pub struct Places {
    program: PathBuf,
    menu: PathBuf,
    data: PathBuf,
}

impl Places {
    /// The usual folders under these two of a user.
    pub fn under(roaming: &Path, local: &Path) -> Places {
        Places {
            program: local.join("Programs").join(slug()),
            menu: roaming.join(r"Microsoft\Windows\Start Menu\Programs"),
            data: local.join(slug()),
        }
    }

    /// The user's own folders.
    pub fn of_user() -> io::Result<Places> {
        let folder = |name: &str| {
            env::var_os(name)
                .map(PathBuf::from)
                .ok_or_else(|| io::Error::other(format!("{name} is not set")))
        };
        Ok(Places::under(&folder("APPDATA")?, &folder("LOCALAPPDATA")?))
    }

    /// Where afe-lock keeps what is set up and locked.
    pub fn data_folder(&self) -> PathBuf {
        self.data.clone()
    }

    /// The installed program.
    pub fn program(&self) -> PathBuf {
        self.program.join(format!("{}.exe", slug()))
    }

    /// The program of the last version, which may still have been running.
    fn old(&self) -> PathBuf {
        self.program.join(format!("{}.old.exe", slug()))
    }

    pub fn shortcut(&self) -> PathBuf {
        self.menu.join(format!("{}.lnk", title()))
    }
}

fn link(shortcut: &Path, program: &Path) -> w::HrResult<()> {
    let _com = w::CoInitializeEx(co::COINIT::APARTMENTTHREADED)?;
    let link = w::CoCreateInstance::<w::IShellLink>(
        &co::CLSID::ShellLink,
        None::<&w::IUnknown>,
        co::CLSCTX::INPROC_SERVER,
    )?;
    link.SetPath(&program.to_string_lossy())?;
    link.QueryInterface::<w::IPersistFile>()?
        .Save(Some(&shortcut.to_string_lossy()), true)
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Copies the program and adds its Start menu entry.
pub fn install(places: &Places, program: &Path) -> io::Result<()> {
    fs::create_dir_all(&places.program)?;
    fs::create_dir_all(&places.menu)?;
    let installed = places.program();
    if installed.exists() {
        // A running program can be renamed but not written over.
        remove(&places.old())?;
        fs::rename(&installed, places.old())?;
    }
    fs::copy(program, &installed)?;
    link(&places.shortcut(), &installed).map_err(|error| {
        io::Error::other(format!("the Start menu entry could not be made: {error}"))
    })
}

/// Removes what [`install`] added. The data folder stays.
pub fn uninstall(places: &Places) -> io::Result<()> {
    remove(&places.shortcut())?;
    remove(&places.old())?;
    remove(&places.program())?;
    // Only when nothing else was put there.
    let _ = fs::remove_dir(&places.program);
    Ok(())
}

fn run_tool(program: &str, args: &[&str]) -> Result<(), String> {
    let done = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("{program} could not be run: {error}"))?;
    done.status.success().then_some(()).ok_or_else(|| {
        let said = String::from_utf8_lossy(&done.stderr);
        format!("{program} failed: {}", said.trim())
    })
}

/// Has the installed program started at every login.
pub fn register(places: &Places) -> Result<(), String> {
    let start = format!("\"{}\" supervise", places.program().display());
    run_tool(
        "reg",
        &[
            "add",
            RUN_KEY,
            "/v",
            slug(),
            "/t",
            "REG_SZ",
            "/d",
            &start,
            "/f",
        ],
    )
}

pub fn unregister() {
    // It may not be there.
    let _ = run_tool("reg", &["delete", RUN_KEY, "/v", slug(), "/f"]);
}

/// Stops every running afe-lock but this one.
pub fn stop_running() {
    let others = format!("PID ne {}", std::process::id());
    // None running is as wanted.
    let image = format!("{}.exe", slug());
    let _ = run_tool("taskkill", &["/F", "/IM", &image, "/FI", &others]);
}
