//! Adds afe-lock to the user's computer: the program, its background service and its menu
//! entry (S-DESK-004 R7). The data is left alone.

use std::env;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use crate::desk::{APP_WINDOW, BLOCK_WINDOW, WARNING_WINDOW};
use crate::name::{class, slug, title};

/// The service's name for `systemctl`.
pub fn unit_name() -> String {
    format!("{}.service", slug())
}

const ICON: &[u8] = include_bytes!("../../../assets/logo/afe-lock.svg");

/// The name of the top bar's icon: the logo drawn to read small.
pub fn tray_icon_name() -> String {
    format!("{}-tray", slug())
}

const TRAY: &[u8] = include_bytes!("../../../assets/logo/afe-lock-small.svg");

/// The folders of a user that an installation writes to.
pub struct Home {
    bin: PathBuf,
    lib: PathBuf,
    config: PathBuf,
    data: PathBuf,
}

impl Home {
    /// The usual folders under `home`.
    pub fn under(home: &Path) -> Home {
        Home {
            bin: home.join(".local/bin"),
            lib: home.join(".local/lib").join(slug()),
            config: home.join(".config"),
            data: home.join(".local/share"),
        }
    }

    /// The user's own folders.
    pub fn of_user() -> io::Result<Home> {
        let home = env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?;
        let mut folders = Home::under(Path::new(&home));
        if let Some(config) = env::var_os("XDG_CONFIG_HOME") {
            folders.config = config.into();
        }
        if let Some(data) = env::var_os("XDG_DATA_HOME") {
            folders.data = data.into();
        }
        Ok(folders)
    }

    /// Starts the installed program again, as after an update.
    pub fn restart(&self) -> Command {
        let mut command = Command::new(self.command());
        // A build from this project's own shell runs with its libraries; a release must not.
        command
            .env_remove("LD_LIBRARY_PATH")
            .env_remove("VK_ADD_DRIVER_FILES")
            .process_group(0);
        command
    }

    /// Where afe-lock keeps what is set up and locked.
    pub fn data_folder(&self) -> PathBuf {
        self.data.join(slug())
    }

    fn program(&self) -> PathBuf {
        self.lib.join("afe-lock")
    }

    fn command(&self) -> PathBuf {
        self.bin.join(slug())
    }

    fn unit(&self) -> PathBuf {
        self.config.join("systemd/user").join(unit_name())
    }

    fn entry(&self) -> PathBuf {
        self.data
            .join("applications")
            .join(format!("{}.desktop", slug()))
    }

    /// Not in the menu: the desktop finds the app's logo for the block screen and the
    /// warning through them, by their class.
    fn window_entries(&self) -> [(&'static str, PathBuf); 2] {
        [BLOCK_WINDOW, WARNING_WINDOW].map(|window| {
            let class = class(window);
            let file = format!("applications/{class}.desktop");
            (class, self.data.join(file))
        })
    }

    fn icon(&self) -> PathBuf {
        self.data
            .join("icons/hicolor/scalable/apps")
            .join(format!("{}.svg", slug()))
    }

    fn tray_icon(&self) -> PathBuf {
        self.icon()
            .with_file_name(format!("{}.svg", tray_icon_name()))
    }
}

/// Text in single quotes, as a shell reads it back.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, contents)
}

fn executable(path: &Path) -> io::Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

/// `env` is what `program` needs set to run, kept in the command that starts it.
pub fn install(home: &Home, program: &Path, env: &[(&str, String)]) -> io::Result<()> {
    // Renamed into place: the installed program may be running.
    let installed = home.program();
    let new = installed.with_extension("new");
    fs::create_dir_all(&home.lib)?;
    fs::copy(program, &new)?;
    executable(&new)?;
    fs::rename(&new, &installed)?;

    let mut script = String::from("#!/bin/sh\n");
    for (name, value) in env {
        script.push_str(&format!("export {name}={}\n", quoted(value)));
    }
    let target = installed.display().to_string();
    script.push_str(&format!("exec {} \"$@\"\n", quoted(&target)));
    let command = home.command();
    write(&command, script.as_bytes())?;
    executable(&command)?;

    let command = command.display();
    let (title, slug, class) = (title(), slug(), class(APP_WINDOW));
    let unit = format!(
        "[Unit]
Description={title} blocks apps
PartOf=graphical-session.target
After=graphical-session.target
StartLimitIntervalSec=0

[Service]
ExecStart=\"{command}\" service
Restart=always
RestartSec=2
KillMode=process

[Install]
WantedBy=graphical-session.target
"
    );
    write(&home.unit(), unit.as_bytes())?;
    let entry = format!(
        "[Desktop Entry]
Type=Application
Name={title}
Comment=Block distracting apps
Comment[fr]=Bloque les applis qui distraient
Exec=\"{command}\"
Icon={slug}
Terminal=false
Categories=Utility;
StartupWMClass={class}
"
    );
    write(&home.entry(), entry.as_bytes())?;
    for (class, path) in home.window_entries() {
        let entry = format!(
            "[Desktop Entry]
Type=Application
Name={title}
Exec=\"{command}\"
Icon={slug}
NoDisplay=true
StartupWMClass={class}
"
        );
        write(&path, entry.as_bytes())?;
    }
    write(&home.icon(), ICON)?;
    write(&home.tray_icon(), TRAY)?;
    // Another app may have indexed this folder; the desktop reads only that index until the
    // folder is newer than it.
    fs::File::open(home.data.join("icons/hicolor"))?.set_modified(SystemTime::now())
}

/// Removes what [`install`] added. The data folder stays.
pub fn uninstall(home: &Home) -> io::Result<()> {
    let added = [
        home.unit(),
        home.entry(),
        home.icon(),
        home.tray_icon(),
        home.command(),
        home.program(),
    ];
    let windows = home.window_entries().map(|(_, path)| path);
    for path in added.into_iter().chain(windows) {
        match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    // Only when nothing else was put there.
    let _ = fs::remove_dir(&home.lib);
    Ok(())
}
