//! Which app a window, a menu entry or a group of processes belongs to.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use afe_lock_core::{AppKind, kind_of};

/// An app of the application menu, or an open window that has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// The window class the menu entry says its windows carry.
    pub wm_class: Option<String>,
    /// The icon file of the menu entry; `None` is shown with a plain icon.
    /// Straight from [`Entry::parse`] it is the `Icon=` line, not yet looked up.
    pub icon: Option<PathBuf>,
    /// What the system says it is mostly used for, when it says.
    pub kind: Option<AppKind>,
}

/// The kind of a well-known app, else the one the system gives it (S-UI-005 R13).
pub(crate) fn of_kind(entry: &Entry) -> Option<AppKind> {
    kind_of(&entry.id, &entry.name).or(entry.kind)
}

/// Where the menu entries and their icons live, the user's own first.
pub fn menu_folders() -> Vec<PathBuf> {
    let home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")));
    let shared = env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    home.into_iter().chain(env::split_paths(&shared)).collect()
}

/// The file behind an `Icon=` line: a path, or a name looked up in the shared icons.
/// shortcut: the `hicolor` theme and pixmaps only, where apps put their own icon.
fn icon_file(path: &Path, folders: &[PathBuf]) -> Option<PathBuf> {
    if path.is_absolute() {
        return path.is_file().then(|| path.to_owned());
    }
    let icon = path.to_str()?;
    // Sharpest first.
    let sizes = [
        "scalable", "512x512", "256x256", "128x128", "96x96", "64x64", "48x48", "32x32",
    ];
    let themed = sizes.iter().flat_map(|size| {
        let file = if *size == "scalable" { "svg" } else { "png" };
        folders
            .iter()
            .map(move |f| f.join(format!("icons/hicolor/{size}/apps/{icon}.{file}")))
    });
    let loose = ["svg", "png"].iter().flat_map(|file| {
        folders
            .iter()
            .map(move |f| f.join(format!("pixmaps/{icon}.{file}")))
    });
    themed.chain(loose).find(|p| p.is_file())
}

impl Entry {
    /// Every app of the menu, from the `.desktop` files of `folders`.
    pub fn read(folders: &[PathBuf]) -> Vec<Entry> {
        let mut seen = BTreeSet::new();
        let mut entries = Vec::new();
        for folder in folders {
            let files = fs::read_dir(folder.join("applications"));
            for file in files.into_iter().flatten().flatten() {
                let path = file.path();
                if path.extension().is_none_or(|e| e != "desktop") {
                    continue;
                }
                let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                // The first folder wins, also when it hides the entry.
                if seen.insert(id.to_owned())
                    && let Ok(text) = fs::read_to_string(&path)
                    && let Some(mut entry) = Entry::parse(id, &text)
                {
                    entry.icon = entry.icon.and_then(|icon| icon_file(&icon, folders));
                    entries.push(entry);
                }
            }
        }
        entries
    }

    /// Reads a `.desktop` file; `None` for what the menu does not show.
    pub fn parse(id: &str, text: &str) -> Option<Entry> {
        let (mut name, mut wm_class, mut application, mut game) = (None, None, false, None);
        let (mut icon, mut kind) = (None, None);
        let section = text
            .lines()
            .skip_while(|line| line.trim() != "[Desktop Entry]")
            .skip(1)
            .take_while(|line| !line.starts_with('['));
        for (key, value) in section.filter_map(|line| line.split_once('=')) {
            match (key.trim(), value.trim()) {
                ("Type", kind) => application = kind == "Application",
                ("Name", value) => name = Some(value.to_owned()),
                ("StartupWMClass", value) => wm_class = Some(value.to_owned()),
                ("Icon", value) => icon = Some(PathBuf::from(value)),
                ("Categories", value) if value.split(';').any(|c| c == "Game") => {
                    kind = Some(AppKind::Games);
                }
                ("NoDisplay" | "Hidden", "true") => return None,
                ("Exec", command) => {
                    game = command
                        .split_once("steam://rungameid/")
                        .map(|(_, id)| format!("{STEAM_GAME}{id}"));
                }
                _ => {}
            }
        }
        Some(Entry {
            id: id.to_owned(),
            name: name.filter(|_| application)?,
            // A Steam shortcut names no window class: its game is what carries this one.
            wm_class: wm_class.or(game),
            icon,
            kind,
        })
    }
}

/// Proton's window class for a Steam game, before the game's number.
const STEAM_GAME: &str = "steam_app_";

/// The `launcher` of a group that only carries its program's name.
pub const NAMED_AFTER_PROGRAM: &str = "run";

/// The group of processes the desktop started an app in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub launcher: Option<String>,
    pub app: String,
}

impl Scope {
    /// Reads a systemd unit name such as `app-gnome-name-123.scope`.
    pub fn parse(unit: &str) -> Option<Scope> {
        let name = unit
            .strip_suffix(".scope")
            .or_else(|| unit.strip_suffix(".service"))?;
        if let Some(snap) = name.strip_prefix("snap.") {
            let (snap, rest) = snap.split_once('.')?;
            let app = rest.split(['-', '.']).next()?;
            return Some(Scope {
                launcher: Some("snap".into()),
                app: format!("{snap}_{app}"),
            });
        }
        let rest = name.strip_prefix("app-")?;
        // A trailing instance: `@anything` or `-number`.
        let rest = match rest.split_once('@') {
            Some((rest, _)) => rest,
            None => rest
                .rsplit_once('-')
                .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                .map_or(rest, |(rest, _)| rest),
        };
        // Dashes inside a name are escaped, so this one separates the launcher.
        let (launcher, app) = match rest.split_once('-') {
            Some((launcher, app)) => (Some(unescape(launcher)), app),
            None => (None, rest),
        };
        Some(Scope {
            launcher,
            app: unescape(app),
        })
    }
}

/// Undoes systemd's `\x2d` escapes.
fn unescape(name: &str) -> String {
    let mut parts = name.split("\\x");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let byte = part
            .get(..2)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match byte {
            Some(byte) => {
                out.push(char::from(byte));
                out.push_str(part.get(2..).unwrap_or_default());
            }
            None => {
                out.push_str("\\x");
                out.push_str(part);
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub id: u32,
    pub pid: u32,
    pub class: String,
    pub focused: bool,
    /// The app group its process is in, if the desktop made one.
    pub scope: Option<Scope>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    pub scope: Option<Scope>,
}

/// Apps whose games and programs are locked with them.
const LAUNCHERS: [&str; 12] = [
    // Windows programs, by their file name.
    "steam.exe",
    "epicgameslauncher.exe",
    "heroic.exe",
    "galaxyclient.exe",
    "battle.net.exe",
    "steam",
    "com.valvesoftware.Steam",
    "heroic",
    "com.heroicgameslauncher.hgl",
    "lutris",
    "net.lutris.Lutris",
    "com.usebottles.bottles",
];

pub(crate) fn is_launcher(app: &str) -> bool {
    LAUNCHERS.contains(&app)
}

/// The launcher that started what runs in this group, or the launcher itself.
pub(crate) fn launcher_of(scope: &Scope) -> Option<&str> {
    [Some(scope.app.as_str()), scope.launcher.as_deref()]
        .into_iter()
        .flatten()
        .find(|name| is_launcher(name))
}

/// A process as Windows lists it.
pub struct Running {
    pub pid: u32,
    pub parent: u32,
    /// The file name of its program.
    pub program: String,
    /// When it started, or 0 when that cannot be asked.
    pub started: u64,
}

/// Each process with the app it belongs to: its program, and the launcher above it.
/// Windows gives the id of a process that ended to a new one, so a parent counts only
/// if it started before its child.
pub fn family(running: &[Running]) -> Vec<Process> {
    let by_pid: BTreeMap<u32, &Running> = running.iter().map(|p| (p.pid, p)).collect();
    let parent_of = |child: &Running| {
        by_pid
            .get(&child.parent)
            .copied()
            .filter(|parent| parent.started != 0 && parent.started <= child.started)
    };
    running
        .iter()
        .map(|process| {
            let launcher = std::iter::successors(parent_of(process), |p| parent_of(p))
                // Two processes started in the same instant could name each other.
                .take(running.len())
                .find(|above| is_launcher(&above.program));
            Process {
                pid: process.pid,
                parent: parent_of(process).map_or(0, |p| p.pid),
                scope: Some(Scope {
                    launcher: launcher.map(|above| above.program.clone()),
                    app: process.program.clone(),
                }),
            }
        })
        .collect()
}

/// The app a window belongs to; its class when the menu has nothing for it.
pub(crate) fn app_of<'a>(entries: &'a [Entry], window: &'a Window) -> &'a str {
    let class = window.class.as_str();
    let by = |matches: &dyn Fn(&Entry) -> bool| entries.iter().find(|e| matches(e));
    // Native Steam games keep their own class, but their group carries the game's number.
    let game = window
        .scope
        .as_ref()
        .and_then(|s| s.app.strip_prefix("app"));
    by(&|e| e.wm_class.as_deref() == Some(class))
        .or_else(|| {
            by(&|e| {
                let id = e
                    .wm_class
                    .as_deref()
                    .and_then(|c| c.strip_prefix(STEAM_GAME));
                id.is_some() && id == game
            })
        })
        .or_else(|| by(&|e| e.id.eq_ignore_ascii_case(class)))
        .or_else(|| {
            by(&|e| {
                e.id.rsplit('.')
                    .next()
                    .is_some_and(|last| last.eq_ignore_ascii_case(class))
            })
        })
        // A window of an app under another class. Not for launchers: their games stand alone.
        .or_else(|| {
            let scope = window.scope.as_ref().filter(|s| !is_launcher(&s.app))?;
            by(&|e| e.id == scope.app)
        })
        .map_or(class, |e| &e.id)
}
