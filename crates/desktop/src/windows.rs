//! Windows 10 and 11: windows and processes through Win32, apps through the Start menu
//! (S-DESK-005).
//!
//! Written without a Windows computer: it builds and starts under Wine, and nothing here
//! is proven until `docs/windows-checklist.md` has been run on a real one.

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io::Write as _;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use afe_lock_core::Tick;
use winsafe::prelude::*;
use winsafe::{self as w, co, msg};

use crate::apps::{Entry, Process, Running, Scope, Window, family};
use crate::desk::{BLOCK_WINDOW, System, WARNING_WINDOW};

/// Space left beside and above the warning.
const GAP: i32 = 16;
/// Keeps a helper program from flashing a console.
const NO_CONSOLE: u32 = 0x0800_0000;
/// Draws each program's own icon into the file named after it; one pair a line.
const ICONS: &str = "Add-Type -AssemblyName System.Drawing
foreach ($line in $input) {
  $from, $to = $line -split '\\|'
  try {
    $icon = [System.Drawing.Icon]::ExtractAssociatedIcon($from)
    $icon.ToBitmap().Save($to, [System.Drawing.Imaging.ImageFormat]::Png)
  } catch {}
}";

/// The time as the core wants it.
pub fn now() -> Tick {
    // Goes up by one at every start of the computer, and not on waking it.
    let boot = w::HKEY::LOCAL_MACHINE.RegGetValue(
        Some(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PrefetchParameters"),
        Some("BootId"),
        co::RRF::RT_REG_DWORD,
    );
    Tick {
        utc: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs().cast_signed()),
        offset: chrono::Local::now().offset().local_minus_utc(),
        boot: match boot {
            Ok(w::RegistryValue::Dword(number)) => u64::from(number),
            _ => 0,
        },
        // Counts the time asleep too.
        mono: w::GetTickCount64() / 1000,
        // shortcut: never trusted as network time, as on Linux.
        synced: false,
    }
}

pub struct Windows {
    /// The folders of the Start menu.
    menu: Vec<PathBuf>,
    /// The windows of the last look, by the id given for each.
    handles: HashMap<u32, w::HWND>,
    /// Of those, the frame of each Store app, by the app's process: another process owns it.
    frames: HashMap<u32, u32>,
    /// Programs whose icon was already asked for.
    drawn: HashSet<PathBuf>,
}

/// When a process started, or 0 when it cannot be asked.
fn started(pid: u32) -> u64 {
    w::HPROCESS::OpenProcess(co::PROCESS::QUERY_LIMITED_INFORMATION, false, pid)
        .and_then(|process| process.GetProcessTimes())
        .map_or(0, |(creation, ..)| {
            u64::from(creation.dwHighDateTime) << 32 | u64::from(creation.dwLowDateTime)
        })
}

/// Every process with the app it belongs to.
fn snapshot() -> Vec<Process> {
    let Ok(mut list) = w::HPROCESSLIST::CreateToolhelp32Snapshot(co::TH32CS::SNAPPROCESS, None)
    else {
        return Vec::new();
    };
    let running: Vec<Running> = list
        .iter_processes()
        .filter_map(Result::ok)
        .map(|entry| Running {
            pid: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
            program: entry.szExeFile().to_lowercase(),
            started: started(entry.th32ProcessID),
        })
        .collect();
    family(&running)
}

fn program(scopes: &HashMap<u32, Scope>, pid: u32) -> &str {
    scopes.get(&pid).map_or("", |scope| scope.app.as_str())
}

/// Whether a window is kept from being drawn by its own program, not only by being on
/// another virtual desktop.
fn hidden(window: &w::HWND) -> bool {
    match window.DwmGetWindowAttribute(co::DWMWA::CLOAKED) {
        Ok(w::DwmAttr::Cloaked(why)) => why.raw() != 0 && why != co::DWM_CLOAKED::SHELL,
        _ => false,
    }
}

/// The process that draws a Store app: its window belongs to a host shared by all.
fn hosted(window: &w::HWND, host: u32) -> Option<u32> {
    let mut found = None;
    window.EnumChildWindows(|child| {
        let (_, pid) = child.GetWindowThreadProcessId();
        if pid != host {
            found = Some(pid);
        }
        found.is_none()
    });
    found
}

/// A window a user would call one: on screen, with a title, and not a tool palette.
fn listed(window: &w::HWND) -> Option<String> {
    let style = window.GetWindowLongPtr(co::GWLP::EXSTYLE) as u32;
    if !window.IsWindowVisible() || style & co::WS_EX::TOOLWINDOW.raw() != 0 {
        return None;
    }
    window
        .GetWindowText()
        .ok()
        .filter(|title| !title.is_empty())
}

/// The folders of the Start menu, the user's own first.
fn menu() -> Vec<PathBuf> {
    ["APPDATA", "ProgramData"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|base| Path::new(&base).join(r"Microsoft\Windows\Start Menu\Programs"))
        .collect()
}

fn shortcuts(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            shortcuts(&path, found);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            found.push(path);
        }
    }
}

/// The program a shortcut starts and what it starts it with.
fn target(shortcut: &Path) -> w::HrResult<(PathBuf, String)> {
    let link = w::CoCreateInstance::<w::IShellLink>(
        &co::CLSID::ShellLink,
        None::<&w::IUnknown>,
        co::CLSCTX::INPROC_SERVER,
    )?;
    link.QueryInterface::<w::IPersistFile>()?
        .Load(&shortcut.to_string_lossy(), co::STGM::READ)?;
    let program = link.GetPath(None, co::SLGP::RAWPATH)?;
    Ok((program.into(), link.GetArguments()?))
}

/// Where the icons of programs are kept, drawn once each.
fn icon_folder() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map_or_else(env::temp_dir, PathBuf::from)
        .join(crate::name::slug())
        .join("icons")
}

/// Draws the icons asked for in the background: they show at the next reading.
fn draw(pairs: Vec<(PathBuf, PathBuf)>) {
    let started = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ICONS])
        .creation_flags(NO_CONSOLE)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    // Without PowerShell apps keep the plain icon.
    let Ok(mut drawing) = started else { return };
    std::thread::spawn(move || {
        if let Some(mut input) = drawing.stdin.take() {
            for (from, to) in pairs {
                if writeln!(input, "{}|{}", from.display(), to.display()).is_err() {
                    break;
                }
            }
        }
        drawing.wait()
    });
}

impl Windows {
    pub fn new() -> Windows {
        Windows::reading(menu())
    }

    /// Reads the Start menu from these folders.
    pub fn reading(menu: Vec<PathBuf>) -> Windows {
        Windows {
            menu,
            handles: HashMap::new(),
            frames: HashMap::new(),
            drawn: HashSet::new(),
        }
    }

    fn close_window(window: &w::HWND) {
        // SAFETY: WM_CLOSE carries no pointer, so nothing has to outlive the call.
        #[allow(unsafe_code)]
        let _ = unsafe { window.PostMessage(msg::WmClose {}) };
    }
}

impl Default for Windows {
    fn default() -> Windows {
        Windows::new()
    }
}

impl System for Windows {
    fn name(&self) -> String {
        std::env::var("COMPUTERNAME")
            .unwrap_or_else(|_| afe_lock_core::tr!("service.computer").into())
    }
    fn about(&self) -> (String, String) {
        let read = |name: &str| {
            let value = w::HKEY::LOCAL_MACHINE.RegGetValue(
                Some(r"HARDWARE\DESCRIPTION\System\BIOS"),
                Some(name),
                co::RRF::RT_REG_SZ,
            );
            match value {
                Ok(w::RegistryValue::Sz(text)) => text.trim().to_owned(),
                _ => String::new(),
            }
        };
        (read("SystemManufacturer"), read("SystemProductName"))
    }
    fn entries(&mut self) -> Vec<Entry> {
        // Shortcuts are read through COM, which each thread starts for itself.
        let _com = w::CoInitializeEx(co::COINIT::APARTMENTTHREADED);
        let mut links = Vec::new();
        for folder in &self.menu {
            shortcuts(folder, &mut links);
        }
        let icons = icon_folder();
        let _ = fs::create_dir_all(&icons);
        let mut entries: Vec<Entry> = Vec::new();
        let mut missing = Vec::new();
        for link in links {
            let Ok((program, arguments)) = target(&link) else {
                continue;
            };
            let Some(id) = program
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
            else {
                continue;
            };
            let name = link.file_stem().unwrap_or_default().to_string_lossy();
            // A web app is its browser to the rest of afe-lock: listing it would name an
            // app that is never seen.
            let web_app = arguments.contains("--app-id=");
            if !id.ends_with(".exe")
                || web_app
                || name.to_lowercase().contains("uninstall")
                || entries.iter().any(|e| e.id == id)
            {
                continue;
            }
            let icon = icons.join(format!("{id}.png"));
            let drawn = icon.is_file();
            if !drawn && program.is_file() && self.drawn.insert(program.clone()) {
                missing.push((program, icon.clone()));
            }
            entries.push(Entry {
                id,
                name: name.into_owned(),
                wm_class: None,
                icon: drawn.then_some(icon),
                kind: None,
            });
        }
        if !missing.is_empty() {
            draw(missing);
        }
        entries
    }

    fn windows(&mut self) -> Option<Vec<Window>> {
        let scopes: HashMap<u32, Scope> = snapshot()
            .into_iter()
            .filter_map(|p| Some((p.pid, p.scope?)))
            .collect();
        let focused = w::HWND::GetForegroundWindow().map(|window| window.ptr() as usize);
        let own = std::process::id();
        let mut handles = HashMap::new();
        let mut frames = HashMap::new();
        let mut windows = Vec::new();
        let listing = w::EnumWindows(|window| {
            let Some(title) = listed(&window) else {
                return true;
            };
            let (_, mut pid) = window.GetWindowThreadProcessId();
            let framed = program(&scopes, pid) == "applicationframehost.exe";
            if framed {
                let Some(app) = hosted(&window, pid) else {
                    return true;
                };
                pid = app;
            } else if hidden(&window) {
                return true;
            }
            // Its own warning and block screens go by their title.
            let own_screen = [WARNING_WINDOW, BLOCK_WINDOW].map(crate::name::class);
            let class = if pid == own && own_screen.contains(&title.as_str()) {
                title
            } else {
                program(&scopes, pid).to_owned()
            };
            if class.is_empty() {
                return true;
            }
            let handle = window.ptr() as usize;
            // Window handles fit in 32 bits, on 64 bit Windows too.
            let id = handle as u32;
            windows.push(Window {
                id,
                pid,
                class,
                focused: focused == Some(handle),
                scope: scopes.get(&pid).cloned(),
            });
            handles.insert(id, window);
            if framed {
                frames.insert(pid, id);
            }
            true
        });
        self.handles = handles;
        self.frames = frames;
        listing.ok().map(|()| windows)
    }

    fn background(&mut self) -> Vec<Scope> {
        snapshot().into_iter().filter_map(|p| p.scope).collect()
    }

    fn processes(&mut self) -> Vec<Process> {
        snapshot()
    }

    fn screen_locked(&mut self) -> bool {
        let Some(front) = w::HWND::GetForegroundWindow() else {
            return false;
        };
        let (_, pid) = front.GetWindowThreadProcessId();
        snapshot().iter().any(|p| {
            p.pid == pid
                && p.scope
                    .as_ref()
                    .is_some_and(|s| s.app == "lockapp.exe" || s.app == "logonui.exe")
        })
    }

    fn own_pid(&self) -> u32 {
        std::process::id()
    }

    fn close(&mut self, window: u32) {
        if let Some(window) = self.handles.get(&window) {
            Windows::close_window(window);
        }
    }

    fn minimise(&mut self, window: u32) {
        if let Some(window) = self.handles.get(&window) {
            let _ = window.ShowWindowAsync(co::SW::MINIMIZE);
        }
    }

    fn pin_top_right(&mut self, window: u32) {
        let Some(window) = self.handles.get(&window) else {
            return;
        };
        let monitor = window.MonitorFromWindow(co::MONITOR::DEFAULTTONEAREST);
        let (Ok(screen), Ok(at)) = (monitor.GetMonitorInfo(), window.GetWindowRect()) else {
            return;
        };
        let x = screen.rcWork.right - (at.right - at.left) - GAP;
        let _ = window.SetWindowPos(
            w::HwndPlace::Place(co::HWND_PLACE::TOPMOST),
            w::POINT::with(x, screen.rcWork.top + GAP),
            w::SIZE::default(),
            co::SWP::NOSIZE | co::SWP::NOACTIVATE,
        );
    }

    fn activate(&mut self, window: u32) {
        if let Some(window) = self.handles.get(&window) {
            window.SetForegroundWindow();
        }
    }

    fn end(&mut self, pid: u32, force: bool) {
        if force {
            // Refused for programs run as administrator; one already gone is as wanted.
            let _ = w::HPROCESS::OpenProcess(co::PROCESS::TERMINATE, false, pid)
                .and_then(|process| process.TerminateProcess(1));
            return;
        }
        // There is no polite signal: its windows are asked to close, hidden ones too.
        if let Some(frame) = self.frames.get(&pid).and_then(|id| self.handles.get(id)) {
            Windows::close_window(frame);
        }
        let _ = w::EnumWindows(|window| {
            if window.GetWindowThreadProcessId().1 == pid {
                Windows::close_window(&window);
            }
            true
        });
    }
}
