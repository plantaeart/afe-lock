//! The phone as the desk sees it (S-AND-001, S-AND-002): the app in front is its only
//! window, and closing it means leaving it.

use std::collections::BTreeSet;
use std::mem;

use afe_lock_core::{Config, Platform, Tick};
use afe_lock_desktop::{
    Blocked, Countdown, Entry, Process, Scope, Service, System, Window, config,
};
use serde::{Deserialize, Serialize};

/// What Android reports.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Seen {
    /// The package of the screen in front.
    pub front: Option<String>,
    pub screen_off: bool,
    /// The accessibility permission is on.
    pub seeing: bool,
}

/// What Android has to do.
#[derive(Debug, Default, Serialize)]
pub struct Orders {
    /// The package to leave.
    pub leave: Option<String>,
    /// What the block screen says about it.
    pub blocked: Option<Blocked>,
    /// The warning to draw over the app in front.
    pub countdown: Option<Countdown>,
}

#[derive(Default)]
pub struct Phone {
    apps: Vec<Entry>,
    /// The dialer, home screen, Settings, keyboards and afe-lock: never seen, so never
    /// touched.
    protected: BTreeSet<String>,
    seen: Seen,
    leave: bool,
}

impl Phone {
    /// `apps` are those with an icon in the launcher.
    pub fn new(apps: Vec<Entry>, protected: BTreeSet<String>) -> Phone {
        Phone {
            apps,
            protected,
            ..Phone::default()
        }
    }

    /// Apps were installed or removed, or a default app changed.
    pub fn set_apps(&mut self, apps: Vec<Entry>, protected: BTreeSet<String>) {
        self.apps = apps;
        self.protected = protected;
    }
}

impl System for Phone {
    fn entries(&mut self) -> Vec<Entry> {
        self.apps.clone()
    }

    fn windows(&mut self) -> Option<Vec<Window>> {
        let front = self.seen.front.iter().filter(|front| {
            !self.protected.contains(*front) && self.apps.iter().any(|a| &a.id == *front)
        });
        let windows = front.map(|front| Window {
            id: 1,
            // No process to end: Android lets no app end another.
            pid: 0,
            class: front.clone(),
            focused: true,
            scope: None,
        });
        self.seen.seeing.then(|| windows.collect())
    }

    fn background(&mut self) -> Vec<Scope> {
        Vec::new()
    }

    fn processes(&mut self) -> Vec<Process> {
        Vec::new()
    }

    fn screen_locked(&mut self) -> bool {
        self.seen.screen_off
    }

    fn own_pid(&self) -> u32 {
        0
    }

    fn close(&mut self, _: u32) {
        self.leave = true;
    }

    /// Android lets no app fold another away: it is left too.
    fn minimise(&mut self, _: u32) {
        self.leave = true;
    }

    fn pin_top_right(&mut self, _: u32) {}

    fn activate(&mut self, _: u32) {}

    fn end(&mut self, _: u32, _: bool) {}

    fn config(&self) -> Config {
        let mut config = config("phone");
        config.platform = Platform::Phone;
        config.protected.extend(self.protected.iter().cloned());
        config
    }

    fn off_message(&self) -> String {
        "turn on afe-lock's accessibility permission first \
         (Settings, Accessibility, Installed apps, afe-lock)"
            .into()
    }
}

/// One look: once a second, and each time another screen comes to the front.
pub fn look(service: &mut Service<Phone>, seen: Seen, tick: Tick) -> Orders {
    service.system_mut().seen = seen;
    let report = service.tick(tick);
    let phone = service.system_mut();
    let leave = mem::take(&mut phone.leave)
        .then(|| phone.seen.front.clone())
        .flatten();
    Orders {
        blocked: leave.as_deref().and_then(|app| service.blocked(app)),
        leave,
        countdown: report.countdowns.into_iter().next(),
    }
}
