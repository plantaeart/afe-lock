//! GNOME on Wayland: windows through the Window Calls extension, apps through systemd groups.

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, process};

use afe_lock_core::Tick;
use rustix::process::{Pid, Signal, getuid, kill_process};
use rustix::time::{ClockId, clock_gettime};
use serde::{Deserialize, Serialize};
use zbus::blocking::Connection;
use zbus::zvariant::{DynamicType, OwnedValue};

use crate::apps::{Entry, NAMED_AFTER_PROGRAM, Process, Scope, Window, menu_folders};
use crate::desk::{Corner, System};

/// Space left beside and above a cornered window; the upper one clears a top bar.
const SIDE_GAP: i32 = 12;
const TOP_GAP: i32 = 40;

pub struct Linux {
    bus: Connection,
}

/// A window as the extension lists it.
#[derive(Deserialize)]
struct Listed {
    id: u32,
    #[serde(default)]
    pid: Option<i64>,
    #[serde(default)]
    wm_class: Option<String>,
    #[serde(default)]
    focus: bool,
}

/// Where a window is.
#[derive(Deserialize)]
struct Details {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// Mutter's `GetCurrentState`: each screen's modes, and where the screens sit.
type State = (u32, Vec<Monitor>, Vec<Placed>, Properties);
/// Connector, vendor, product, serial.
type Name = (String, String, String, String);
type Monitor = (Name, Vec<Mode>, Properties);
/// id, width, height, refresh, preferred scale, scales, properties.
type Mode = (String, i32, i32, f64, f64, Vec<f64>, Properties);
/// x, y, scale, rotation, primary, the monitors shown there, properties.
type Placed = (i32, i32, f64, u32, bool, Vec<Name>, Properties);
type Properties = HashMap<String, OwnedValue>;

/// The top right corner a window that places itself takes on the main screen.
fn main_corner(state: &State) -> Option<Corner> {
    let main = state.2.iter().find(|placed| placed.4)?;
    let (left, wide, top) = screen_at(state, main.0, main.1)?;
    let layout = state
        .2
        .iter()
        .filter_map(|p| screen_at(state, p.0, p.1))
        .map(|(left, wide, _)| left + wide)
        .max()?;
    Some(Corner {
        right: left + wide - SIDE_GAP,
        top: top + TOP_GAP,
        layout,
    })
}

/// Left, width and top of the screen holding a point.
fn screen_at((_, monitors, placed, layout): &State, x: i32, y: i32) -> Option<(i32, i32, i32)> {
    let flag = |p: &Properties, key: &str| p.get(key).and_then(|v| bool::try_from(v).ok());
    // In the "physical" layout, positions are in pixels of the screen, whatever its scale.
    let physical = layout
        .get("layout-mode")
        .and_then(|v| u32::try_from(v).ok())
        == Some(2);
    placed
        .iter()
        .find_map(|&(left, top, scale, rotation, _, ref names, _)| {
            let (_, modes, _) = monitors.iter().find(|m| names.first() == Some(&m.0))?;
            let mode = modes
                .iter()
                .find(|m| flag(&m.6, "is-current") == Some(true))?;
            // Odd rotations are the quarter turns.
            let (w, h) = if rotation % 2 == 1 {
                (mode.2, mode.1)
            } else {
                (mode.1, mode.2)
            };
            let scale = if physical { 1. } else { scale };
            let size = |pixels: i32| (f64::from(pixels) / scale).round() as i32;
            let holds = (left..left + size(w)).contains(&x) && (top..top + size(h)).contains(&y);
            holds.then_some((left, size(w), top))
        })
}

/// Whether the desktop asks for less movement: GNOME's "Animations" switch is off.
pub fn reduced_motion() -> bool {
    let animations = || -> zbus::Result<bool> {
        let reply = Connection::session()?.call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "ReadOne",
            &("org.gnome.desktop.interface", "enable-animations"),
        )?;
        let value: OwnedValue = reply.body().deserialize()?;
        Ok(bool::try_from(value)?)
    };
    // A desktop that does not say keeps its animations.
    matches!(animations(), Ok(false))
}

impl Linux {
    pub fn new() -> zbus::Result<Linux> {
        Ok(Linux {
            bus: Connection::session()?,
        })
    }

    /// The time as the core wants it.
    pub fn now() -> Tick {
        let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default();
        let digits: String = boot
            .chars()
            .filter(char::is_ascii_hexdigit)
            .take(16)
            .collect();
        Tick {
            utc: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs().cast_signed()),
            offset: chrono::Local::now().offset().local_minus_utc(),
            boot: u64::from_str_radix(&digits, 16).unwrap_or_default(),
            // Counts the time asleep too.
            mono: clock_gettime(ClockId::Boottime).tv_sec.unsigned_abs(),
            // shortcut: never trusted as network time, so a clock set by hand is ignored
            // until the next restart; ask timedated when that bothers someone.
            synced: false,
        }
    }

    fn call(&self, method: &str, body: &(impl Serialize + DynamicType)) {
        // A window that is already gone is not an error.
        let _ = self.bus.call_method(
            Some("org.gnome.Shell"),
            "/org/gnome/Shell/Extensions/Windows",
            Some("org.gnome.Shell.Extensions.Windows"),
            method,
            body,
        );
    }

    /// The screen holding a point. The window extension cannot say.
    fn screen_of(&self, x: i32, y: i32) -> Option<(i32, i32, i32)> {
        screen_at(&self.screens()?, x, y)
    }

    /// How the screens are laid out, as Mutter has them.
    fn screens(&self) -> Option<State> {
        let reply = self
            .bus
            .call_method(
                Some("org.gnome.Mutter.DisplayConfig"),
                "/org/gnome/Mutter/DisplayConfig",
                Some("org.gnome.Mutter.DisplayConfig"),
                "GetCurrentState",
                &(),
            )
            .ok()?;
        reply.body().deserialize().ok()
    }

    fn details(&self, window: u32) -> Option<Details> {
        let reply = self
            .bus
            .call_method(
                Some("org.gnome.Shell"),
                "/org/gnome/Shell/Extensions/Windows",
                Some("org.gnome.Shell.Extensions.Windows"),
                "Details",
                &(window,),
            )
            .ok()?;
        let json: String = reply.body().deserialize().ok()?;
        serde_json::from_str(&json).ok()
    }
}

/// The app group of a process, from its control group.
fn scope_of(pid: u32) -> Option<Scope> {
    let cgroup = fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    let mut units = cgroup.trim_end().rsplit('/');
    let unit = units.next()?;
    if unit.starts_with("run-") {
        return named_after(pid);
    }
    Scope::parse(unit).or_else(|| units.find_map(Scope::parse))
}

/// Scripts start some apps (Steam) in a group of no name: the program's name stands in.
fn named_after(pid: u32) -> Option<Scope> {
    let name = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    Some(Scope {
        launcher: Some(NAMED_AFTER_PROGRAM.into()),
        app: name.trim_end().to_owned(),
    })
}

fn groups_in(folder: &Path, found: &mut Vec<Scope>) {
    for unit in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = unit.file_name();
        let Some(name) = name.to_str() else { continue };
        let path = unit.path();
        if name.ends_with(".slice") {
            groups_in(&path, found);
        } else if name.starts_with("run-") {
            let procs = fs::read_to_string(path.join("cgroup.procs")).unwrap_or_default();
            found.extend(
                procs
                    .lines()
                    .filter_map(|pid| named_after(pid.parse().ok()?)),
            );
        } else if let Some(scope) = Scope::parse(name) {
            // An ended app can leave its group behind, empty.
            let events = fs::read_to_string(path.join("cgroup.events")).unwrap_or_default();
            if events.contains("populated 1") {
                found.push(scope);
            }
        }
    }
}

impl System for Linux {
    fn entries(&mut self) -> Vec<Entry> {
        Entry::read(&menu_folders())
    }

    fn windows(&mut self) -> Option<Vec<Window>> {
        let reply = self
            .bus
            .call_method(
                Some("org.gnome.Shell"),
                "/org/gnome/Shell/Extensions/Windows",
                Some("org.gnome.Shell.Extensions.Windows"),
                "List",
                &(),
            )
            .ok()?;
        let json: String = reply.body().deserialize().ok()?;
        let listed: Vec<Listed> = serde_json::from_str(&json).ok()?;
        Some(
            listed
                .into_iter()
                .filter_map(|w| {
                    let pid = w.pid.and_then(|p| u32::try_from(p).ok()).unwrap_or(0);
                    Some(Window {
                        id: w.id,
                        pid,
                        class: w.wm_class.filter(|c| !c.is_empty())?,
                        focused: w.focus,
                        scope: scope_of(pid),
                    })
                })
                .collect(),
        )
    }

    fn background(&mut self) -> Vec<Scope> {
        let uid = getuid().as_raw();
        let mut found = Vec::new();
        groups_in(
            Path::new(&format!(
                "/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/app.slice"
            )),
            &mut found,
        );
        found
    }

    fn name(&self) -> String {
        let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        let host = host.trim();
        if host.is_empty() {
            afe_lock_core::tr!("service.computer").into()
        } else {
            host.into()
        }
    }

    fn about(&self) -> (String, String) {
        let read = |name: &str| {
            let text = fs::read_to_string(format!("/sys/class/dmi/id/{name}"));
            // Some makers repeat the model after a `_`.
            let text = text.unwrap_or_default();
            text.split('_').next().unwrap_or_default().trim().to_owned()
        };
        (read("sys_vendor"), read("product_name"))
    }

    fn processes(&mut self) -> Vec<Process> {
        fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
                let stat = fs::read_to_string(entry.path().join("stat")).ok()?;
                // The name in brackets may hold anything: read after its end.
                let parent = stat.rsplit_once(')')?.1.split_whitespace().nth(1)?;
                Some(Process {
                    pid,
                    parent: parent.parse().ok()?,
                    scope: scope_of(pid),
                })
            })
            .collect()
    }

    fn screen_locked(&mut self) -> bool {
        self.bus
            .call_method(
                Some("org.gnome.ScreenSaver"),
                "/org/gnome/ScreenSaver",
                Some("org.gnome.ScreenSaver"),
                "GetActive",
                &(),
            )
            .and_then(|reply| reply.body().deserialize())
            .unwrap_or(false)
    }

    fn own_pid(&self) -> u32 {
        process::id()
    }

    fn close(&mut self, window: u32) {
        self.call("Close", &(window,));
    }

    fn minimise(&mut self, window: u32) {
        self.call("Minimize", &(window,));
    }

    fn corner(&mut self) -> Option<Corner> {
        main_corner(&self.screens()?)
    }

    fn pin_top_right(&mut self, window: u32) {
        self.call("MakeAbove", &(window,));
        let Some(at) = self.details(window) else {
            return;
        };
        let Some((left, width, top)) = self.screen_of(at.x + at.width / 2, at.y + at.height / 2)
        else {
            return;
        };
        let (x, y) = (left + width - at.width - SIDE_GAP, top + TOP_GAP);
        // Wayland lets no app place its own window: the extension does it.
        if (at.x, at.y) != (x, y) {
            self.call("Move", &(window, x, y));
        }
    }

    fn activate(&mut self, window: u32) {
        self.call("Activate", &(window,));
    }

    fn end(&mut self, pid: u32, force: bool) {
        let pid = i32::try_from(pid).ok().filter(|&p| p > 1);
        if let Some(pid) = pid.and_then(Pid::from_raw) {
            let signal = if force { Signal::KILL } else { Signal::TERM };
            // A process that already ended is what was wanted.
            let _ = kill_process(pid, signal);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use zbus::zvariant::Value;

    use super::*;

    fn monitor(name: &str, width: i32, height: i32) -> Monitor {
        let current = Value::from(true).try_to_owned().unwrap();
        let mode = Mode::from((
            "mode".into(),
            width,
            height,
            60.,
            1.,
            Vec::new(),
            Properties::from([("is-current".into(), current)]),
        ));
        (named(name), vec![mode], Properties::new())
    }

    fn named(name: &str) -> Name {
        (name.into(), String::new(), String::new(), String::new())
    }

    fn placed(name: &str, x: i32, y: i32, scale: f64) -> Placed {
        (x, y, scale, 0, false, vec![named(name)], Properties::new())
    }

    #[test]
    fn a_warning_that_places_itself_is_given_the_main_screen_and_the_width_of_all() {
        let mut main = placed("laptop", 0, 1080, 1.666_666_6);
        main.4 = true;
        let state: State = (
            1,
            vec![monitor("laptop", 2880, 1800), monitor("top", 1920, 1080)],
            vec![placed("top", 0, 0, 1.), main],
            Properties::new(),
        );
        let corner = Corner {
            right: 1728 - SIDE_GAP,
            top: 1080 + TOP_GAP,
            layout: 1920,
        };
        assert_eq!(main_corner(&state), Some(corner));
    }

    #[test]
    fn a_scaled_screen_among_others_is_measured_in_desktop_units() {
        let state: State = (
            1,
            vec![monitor("laptop", 2880, 1800), monitor("top", 1920, 1080)],
            vec![
                placed("top", 0, 0, 1.),
                placed("laptop", 0, 1080, 1.666_666_6),
            ],
            Properties::new(),
        );
        assert_eq!(screen_at(&state, 1600, 1100), Some((0, 1728, 1080)));
        assert_eq!(screen_at(&state, 1600, 100), Some((0, 1920, 0)));
        // Right of the scaled screen: its 2880 pixels are not 2880 wide.
        assert_eq!(screen_at(&state, 2000, 1100), None);
    }
}
