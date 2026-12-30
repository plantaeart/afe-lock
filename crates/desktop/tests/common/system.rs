//! A pretend desktop that records what was done to it.

#![allow(dead_code)]

use afe_lock_desktop::*;

pub const OWN: u32 = 999;

/// A pretend desktop that records what was done to it.
#[derive(Default)]
pub struct Fake {
    pub entries: Vec<Entry>,
    pub windows: Vec<Window>,
    pub processes: Vec<Process>,
    pub extension_off: bool,
    pub locked: bool,
    /// Stands for a phone.
    pub phone: bool,
    pub closed: Vec<u32>,
    pub minimised: Vec<u32>,
    pub cornered: Vec<u32>,
    pub activated: Vec<u32>,
    pub ended: Vec<(u32, bool)>,
}

impl System for Fake {
    fn entries(&mut self) -> Vec<Entry> {
        self.entries.clone()
    }
    fn windows(&mut self) -> Option<Vec<Window>> {
        (!self.extension_off).then(|| self.windows.clone())
    }
    fn background(&mut self) -> Vec<Scope> {
        self.processes
            .iter()
            .filter_map(|p| p.scope.clone())
            .collect()
    }
    fn processes(&mut self) -> Vec<Process> {
        self.processes.clone()
    }
    fn screen_locked(&mut self) -> bool {
        self.locked
    }
    fn own_pid(&self) -> u32 {
        OWN
    }
    fn name(&self) -> String {
        if self.phone { "Phone" } else { "Laptop" }.into()
    }
    fn about(&self) -> (String, String) {
        ("Maker".into(), "Model".into())
    }
    fn config(&self) -> afe_lock_core::Config {
        let mut config = afe_lock_desktop::config("desktop");
        if self.phone {
            config.device = "phone".into();
            config.platform = afe_lock_core::Platform::Phone;
        }
        config
    }
    fn close(&mut self, window: u32) {
        self.closed.push(window);
    }
    fn minimise(&mut self, window: u32) {
        self.minimised.push(window);
    }
    fn pin_top_right(&mut self, window: u32) {
        self.cornered.push(window);
    }
    fn activate(&mut self, window: u32) {
        self.activated.push(window);
    }
    fn end(&mut self, pid: u32, force: bool) {
        self.ended.push((pid, force));
    }
}

pub fn entry(id: &str) -> Entry {
    Entry {
        id: id.into(),
        name: format!("{id} name"),
        wm_class: None,
        icon: None,
        kind: None,
    }
}

pub fn scope(app: &str) -> Scope {
    Scope {
        launcher: None,
        app: app.into(),
    }
}

/// A window of the process `pid`, started as the app `started_as`.
pub fn window(id: u32, pid: u32, class: &str, started_as: &str) -> Window {
    Window {
        id,
        pid,
        class: class.into(),
        focused: false,
        scope: (!started_as.is_empty()).then(|| scope(started_as)),
    }
}

pub fn process(pid: u32, parent: u32, started_as: &str) -> Process {
    Process {
        pid,
        parent,
        scope: (!started_as.is_empty()).then(|| scope(started_as)),
    }
}

/// An app with one window and one process.
pub fn run(fake: &mut Fake, app: &str, pid: u32) {
    fake.windows.push(window(pid, pid, app, app));
    fake.processes.push(process(pid, 1, app));
}
