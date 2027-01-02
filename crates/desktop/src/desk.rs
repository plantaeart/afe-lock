//! One look a second: what is open goes to the core, its orders are carried out.

use std::collections::BTreeSet;
use std::fmt;
use std::time::Duration;

use afe_lock_core::*;
use serde::Serialize;

use crate::apps::{
    Entry, NAMED_AFTER_PROGRAM, Process, Scope, Window, app_of, is_launcher, launcher_of,
};
use crate::name::class;

/// How often [`Desk::tick`] is to be called.
pub const LOOK_EVERY: Duration = Duration::from_secs(1);
/// Window class of afe-lock's warning, which is kept in the top right corner.
pub const WARNING_WINDOW: &str = "afe-lock-warning";
/// The class of the app's own window, which the service never touches.
pub const APP_WINDOW: &str = "afe-lock";
pub const BLOCK_WINDOW: &str = "afe-lock-blocked";
/// Menu entries are read again this often, to learn of new apps.
const ENTRIES_EVERY: u64 = 60;

/// The top right corner of the main screen, in the units of the desktop's layout, with the
/// width of the whole layout: whoever draws in other units scales by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub right: i32,
    pub top: i32,
    pub layout: i32,
}

/// What the desktop offers. Failures of single actions are silent: the next look retries.
pub trait System {
    fn entries(&mut self) -> Vec<Entry>;
    /// `None` when windows cannot be listed: the window extension is missing or off.
    fn windows(&mut self) -> Option<Vec<Window>>;
    /// The app groups that are running, with or without windows.
    fn background(&mut self) -> Vec<Scope>;
    fn processes(&mut self) -> Vec<Process>;
    fn screen_locked(&mut self) -> bool;
    fn own_pid(&self) -> u32;
    /// Asks a window to close.
    fn close(&mut self, window: u32);
    fn minimise(&mut self, window: u32);
    /// Puts a window above the others in the top right corner of its screen.
    fn pin_top_right(&mut self, window: u32);
    /// Where a window that places itself goes; `None` where that cannot be said.
    fn corner(&mut self) -> Option<Corner> {
        None
    }
    /// Gives a window the keyboard.
    fn activate(&mut self, window: u32);
    /// Asks a process to end, or with `force` ends it.
    fn end(&mut self, pid: u32, force: bool);
    /// What paired devices call this one.
    fn name(&self) -> String {
        afe_lock_core::tr!("service.computer").into()
    }
    /// Its maker and model, as paired devices show them.
    fn about(&self) -> (String, String) {
        (String::new(), String::new())
    }
    /// What the core is told about this device.
    fn config(&self) -> Config {
        config("desktop")
    }
    /// What to do when nothing can be seen, `windows` giving `None`.
    fn off_message(&self) -> String {
        DeskError::ExtensionOff.to_string()
    }
}

/// The settings of the core on a desktop: what may never be closed.
pub fn config(device: &str) -> Config {
    Config {
        device: device.into(),
        platform: Platform::Desktop,
        protected: [
            "org.gnome.Shell",
            "org.gnome.Settings",
            // Windows: the shell, Settings and what a session needs to run.
            "explorer.exe",
            "systemsettings.exe",
            "applicationframehost.exe",
            "shellexperiencehost.exe",
            "startmenuexperiencehost.exe",
            "searchhost.exe",
            "searchapp.exe",
            "textinputhost.exe",
            "lockapp.exe",
            "logonui.exe",
            "winlogon.exe",
            "csrss.exe",
            "dwm.exe",
            "sihost.exe",
            "ctfmon.exe",
            "afe-lock.exe",
            "afe-lock-test.exe",
            "afe-lock",
            class(WARNING_WINDOW),
            class(BLOCK_WINDOW),
        ]
        .map(String::from)
        .into(),
    }
}

/// A profile or focus session about to close or fold what is open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Countdown {
    pub name: String,
    pub seconds: u64,
}

/// A locked app that was just opened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Blocked {
    pub name: String,
    pub free_at: Option<i64>,
    pub messages: Vec<String>,
    /// The lock has a way out, which the window offers.
    pub unlockable: bool,
}

/// What the screens have to show after a look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub countdowns: Vec<Countdown>,
    pub blocked: Vec<Blocked>,
    pub extension_off: bool,
    /// Whether the warning window belongs on screen.
    pub show_warning: bool,
    /// What is left of the running warning, from 1 down to 0.
    pub warning_part: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeskError {
    ExtensionOff,
    Refused(Refusal),
}

impl fmt::Display for DeskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExtensionOff => f.write_str(afe_lock_core::tr!("error.extension_off")),
            Self::Refused(refusal) => refusal.fmt(f),
        }
    }
}

impl std::error::Error for DeskError {}

impl From<Refusal> for DeskError {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// The windows of one look, `None` when they cannot be listed.
struct Look {
    windows: Option<Vec<Window>>,
    screen: Screen,
}

pub struct Desk<S: System> {
    core: Core,
    system: S,
    entries: Vec<Entry>,
    entries_read: Option<u64>,
    open: BTreeSet<String>,
    /// The last window of another program that had the keyboard.
    typing_in: Option<u32>,
    warning: Warned,
    /// What was politely told to go at the last look: it is told once, not every second.
    told: BTreeSet<Told>,
}

/// A window asked to close, or a process asked to end.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Told {
    Window(u32),
    Process(u32),
}

/// The running warning: how long it was at its longest, and whether the user closed it.
#[derive(Default)]
struct Warned {
    span: u64,
    near_end: bool,
    /// Set once closed, with whether that was already near the end.
    closed: Option<bool>,
}

impl<S: System> Desk<S> {
    pub fn new(core: Core, mut system: S) -> Self {
        let entries = system.entries();
        Desk {
            core,
            system,
            entries,
            entries_read: None,
            open: BTreeSet::new(),
            typing_in: None,
            warning: Warned::default(),
            told: BTreeSet::new(),
        }
    }

    pub fn core(&self) -> &Core {
        &self.core
    }

    /// For edits that start no lock; the calls that do are on [`Desk`].
    pub fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    pub fn system(&self) -> &S {
        &self.system
    }

    pub fn system_mut(&mut self) -> &mut S {
        &mut self.system
    }

    /// What the block screen says about this app; `None` while no lock holds it.
    pub fn blocked(&self, app: &str) -> Option<Blocked> {
        self.core.block(app).map(|block| Blocked {
            name: self.name(app),
            free_at: block.free_at,
            messages: block.messages,
            unlockable: block.unlockable,
        })
    }

    fn require_windows(&mut self) -> Result<(), DeskError> {
        self.system
            .windows()
            .map(|_| ())
            .ok_or(DeskError::ExtensionOff)
    }

    pub fn save_profile(&mut self, profile: Profile) -> Result<Vec<Warning>, DeskError> {
        self.require_windows()?;
        Ok(self.core.save_profile(profile)?)
    }

    pub fn lock_now(
        &mut self,
        profile: &str,
        minutes: u32,
        confirmed: bool,
    ) -> Result<(), DeskError> {
        self.require_windows()?;
        Ok(self.core.lock_now(profile, minutes, confirmed)?)
    }

    pub fn start_session(&mut self, session: Session, confirmed: bool) -> Result<(), DeskError> {
        self.require_windows()?;
        Ok(self.core.start_session(session, confirmed)?)
    }

    /// The apps as last seen, each with whether it is open. Reads nothing: for a window
    /// that asks every second.
    pub fn listed(&self) -> impl Iterator<Item = (Entry, bool)> {
        let unlisted = self
            .open
            .iter()
            .filter(|id| !self.entries.iter().any(|e| &e.id == *id))
            .map(|id| Entry {
                id: id.clone(),
                name: id.clone(),
                wm_class: None,
                icon: None,
                kind: None,
            });
        self.entries
            .iter()
            .cloned()
            .chain(unlisted)
            // Its own warning and block screens are no apps to lock.
            .filter(|e| !e.id.starts_with("afe-lock"))
            .map(|e| {
                let open = self.open.contains(&e.id);
                (e, open)
            })
    }

    /// Everything that can be put in a group: the menu, and open windows it lacks.
    pub fn apps(&mut self) -> Vec<Entry> {
        self.entries = self.system.entries();
        let mut apps = self.entries.clone();
        for window in self.system.windows().unwrap_or_default() {
            let id = app_of(&self.entries, &window);
            if !id.is_empty() && !apps.iter().any(|a| a.id == id) {
                apps.push(Entry {
                    id: id.to_owned(),
                    name: id.to_owned(),
                    wm_class: None,
                    icon: None,
                    kind: None,
                });
            }
        }
        apps
    }

    /// What is open and in front now.
    pub fn observe(&mut self) -> Screen {
        self.look().screen
    }

    fn look(&mut self) -> Look {
        let windows = self.system.windows();
        let locked = self.system.screen_locked();
        let mut open = BTreeSet::new();
        let mut front = BTreeSet::new();
        for window in windows.iter().flatten() {
            let app = app_of(&self.entries, window);
            let launcher = window.scope.as_ref().and_then(launcher_of);
            for id in [Some(app), launcher].into_iter().flatten() {
                open.insert(id.to_owned());
                if window.focused {
                    front.insert(id.to_owned());
                }
            }
        }
        for scope in self.system.background() {
            // A browser's group may be a web app run apart: its window says what is open.
            if self.entries.iter().any(|e| e.id == scope.app)
                && !has_web_apps(&self.entries, &scope.app)
            {
                open.insert(scope.app.clone());
            }
            if let Some(launcher) = launcher_of(&scope) {
                open.insert(launcher.to_owned());
            }
        }
        // Without windows nothing says what is in front: all that runs counts.
        if windows.is_none() {
            front.clone_from(&open);
        }
        if locked {
            front.clear();
        }
        Look {
            windows,
            screen: Screen {
                open,
                front,
                locked,
            },
        }
    }

    pub fn tick(&mut self, tick: Tick) -> Report {
        if self
            .entries_read
            .is_none_or(|at| tick.mono.saturating_sub(at) >= ENTRIES_EVERY)
        {
            self.entries = self.system.entries();
            self.entries_read = Some(tick.mono);
        }
        let Look { windows, screen } = self.look();
        let orders = self.core.tick(tick, &screen);
        let told = std::mem::take(&mut self.told);
        let mut report = Report {
            extension_off: windows.is_none(),
            ..Report::default()
        };
        let blocked: BTreeSet<&str> = screen
            .open
            .iter()
            .map(String::as_str)
            .filter(|app| self.core.block(app).is_some())
            .collect();
        for order in &orders {
            let windows = windows.as_deref();
            match order.action {
                Action::Warn { closes_in } => {
                    for name in self.core.warned_by(&order.app, closes_in) {
                        match report.countdowns.iter_mut().find(|c| c.name == name) {
                            Some(c) => c.seconds = c.seconds.min(closes_in),
                            None => report.countdowns.push(Countdown {
                                name: name.into(),
                                seconds: closes_in,
                            }),
                        }
                    }
                }
                Action::Fold => match windows {
                    Some(windows) => {
                        for window in windows
                            .iter()
                            .filter(|w| belongs(&self.entries, w, &order.app))
                        {
                            self.system.minimise(window.id);
                        }
                    }
                    // Nothing can be minimised: quitting is what is left.
                    None => self.quit(&order.app, true, &[], &blocked, &told),
                },
                Action::AskClose => {
                    let windows = windows.unwrap_or_default();
                    self.quit(&order.app, false, windows, &blocked, &told);
                }
                Action::ForceClose => {
                    let windows = windows.unwrap_or_default();
                    self.quit(&order.app, true, windows, &blocked, &told);
                }
            }
        }
        self.place_warning(windows.as_deref().unwrap_or_default());
        report.blocked = blocked
            .iter()
            .filter(|&&app| !self.open.contains(app))
            .filter_map(|app| self.blocked(app))
            .collect();
        self.open.clone_from(&screen.open);
        self.follow_warning(&mut report);
        report
    }

    /// The user closed the warning: it stays away until the end is near.
    pub fn dismiss_warning(&mut self) {
        self.warning.closed = Some(self.warning.near_end);
    }

    fn follow_warning(&mut self, report: &mut Report) {
        let seconds = report.countdowns.iter().map(|c| c.seconds);
        let Some(soonest) = seconds.clone().min() else {
            self.warning = Warned::default();
            return;
        };
        let warning = &mut self.warning;
        warning.span = seconds.fold(warning.span, u64::max);
        warning.near_end = soonest <= if warning.span > 60 { 60 } else { 10 };
        report.show_warning = match warning.closed {
            None => true,
            Some(closed_near_end) => warning.near_end && !closed_near_end,
        };
        // Seconds of a warning are a few hundred at most: exact as f32.
        report.warning_part = soonest as f32 / warning.span.max(1) as f32;
    }

    /// Moves a warning window just opened to its corner without waiting for the next look;
    /// says whether it was there to move.
    pub fn corner_warning(&mut self) -> bool {
        let windows = self.system.windows().unwrap_or_default();
        self.place_warning(&windows)
    }

    /// The warning stays in its corner and never keeps the keyboard.
    fn place_warning(&mut self, windows: &[Window]) -> bool {
        let own = self.system.own_pid();
        let mut found = false;
        for window in windows {
            if window.class == class(WARNING_WINDOW) && window.pid == own {
                found = true;
                self.system.pin_top_right(window.id);
                if window.focused
                    && let Some(other) = self.typing_in
                    && windows.iter().any(|w| w.id == other)
                {
                    self.system.activate(other);
                }
            } else if window.focused {
                self.typing_in = Some(window.id);
            }
        }
        found
    }

    fn name(&self, app: &str) -> String {
        self.entries
            .iter()
            .find(|e| e.id == app)
            .map_or(app, |e| &e.name)
            .to_owned()
    }

    /// Closes an app: its windows when asking, its processes when forcing. Processes it
    /// shares with something that is not locked are never ended.
    fn quit(
        &mut self,
        app: &str,
        force: bool,
        windows: &[Window],
        blocked: &BTreeSet<&str>,
        told: &BTreeSet<Told>,
    ) {
        let mine: Vec<&Window> = windows
            .iter()
            .filter(|w| belongs(&self.entries, w, app))
            .collect();
        let processes = self.system.processes();
        let pids = processes_of(&self.entries, &processes, app, &mine);
        let other_group = !is_launcher(app)
            && mine.iter().any(|w| {
                w.scope.as_ref().is_some_and(|s| {
                    owns(s)
                        && s.app != app
                        && !blocked.contains(s.app.as_str())
                        && self.entries.iter().any(|e| e.id == s.app)
                })
            });
        let shared = other_group
            || pids.contains(&self.system.own_pid())
            || windows.iter().any(|w| {
                pids.contains(&w.pid) && !blocked.iter().any(|b| belongs(&self.entries, w, b))
            });
        if shared || pids.is_empty() {
            // Asked once: asked again, an app that wants to be sure asks the user again.
            // Meanwhile the window is put out of the way.
            for window in mine {
                if self.first_time(Told::Window(window.id), told) {
                    self.system.close(window.id);
                }
                self.system.minimise(window.id);
            }
        } else {
            // Ended without asking the windows, which may hold on with an "are you sure".
            for pid in pids {
                if self.first_time(Told::Process(pid), told) || force {
                    self.system.end(pid, force);
                }
            }
        }
    }

    /// Remembers that this is being told to go; says whether it was not at the last look.
    fn first_time(&mut self, what: Told, told: &BTreeSet<Told>) -> bool {
        self.told.insert(what);
        !told.contains(&what)
    }
}

/// Whether web apps are installed from this app: they run in groups of its name.
fn has_web_apps(entries: &[Entry], app: &str) -> bool {
    entries
        .iter()
        .any(|e| e.id.strip_prefix(app).is_some_and(|id| id.starts_with('.')))
}

/// Whether a group says its processes belong to the app it is named for.
fn owns(scope: &Scope) -> bool {
    scope.launcher.as_deref() != Some(NAMED_AFTER_PROGRAM)
}

fn belongs(entries: &[Entry], window: &Window, app: &str) -> bool {
    app_of(entries, window) == app || window.scope.as_ref().and_then(launcher_of) == Some(app)
}

/// The processes of an app: its group, the owners of its windows, and their children. A
/// browser with web apps has no group: one of them may run in it, apart.
fn processes_of(
    entries: &[Entry],
    processes: &[Process],
    app: &str,
    windows: &[&Window],
) -> BTreeSet<u32> {
    let launcher = is_launcher(app);
    let grouped = !has_web_apps(entries, app);
    let in_group = |scope: &Scope| grouped && (scope.app == app || launcher_of(scope) == Some(app));
    let mut pids: BTreeSet<u32> = processes
        .iter()
        .filter(|p| p.scope.as_ref().is_some_and(in_group))
        .map(|p| p.pid)
        .chain(windows.iter().map(|w| w.pid))
        .collect();
    loop {
        // A child in another menu app's group is that app, unless a launcher started it.
        let children: Vec<u32> = processes
            .iter()
            .filter(|p| pids.contains(&p.parent) && !pids.contains(&p.pid))
            .filter(|p| {
                launcher
                    || p.scope.as_ref().is_none_or(|s| {
                        !owns(s) || s.app == app || !entries.iter().any(|e| e.id == s.app)
                    })
            })
            .map(|p| p.pid)
            .collect();
        if children.is_empty() {
            break;
        }
        pids.extend(children);
    }
    // 0 and 1 are never an app: signalling them would reach the whole session.
    pids.retain(|&pid| pid > 1);
    pids
}
