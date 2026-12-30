//! The window on the real service, with a pretend desktop and a clock the test moves.

#![allow(dead_code)]

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use afe_lock_app::backend::Remote;
use afe_lock_core::*;
use afe_lock_desktop::*;
use afe_lock_ui::base;
use afe_lock_ui::design::Look;
use afe_lock_ui::screens::{Model, Screens, Section};
use gpui_kit::{
    AppContext as _, Entity, KeyUpEvent, Keystroke, Modifiers, PlatformInput, TestAppContext,
    VisualTestContext, px, size,
};

#[path = "../../../desktop/tests/common/system.rs"]
mod system;
pub use system::*;

pub fn tick(seconds: u64) -> Tick {
    Tick {
        utc: 1_800_000_000 + seconds as i64,
        offset: 0,
        boot: 1,
        mono: 100 + seconds,
        synced: false,
    }
}

pub fn desktop() -> Fake {
    let apps = [("game", "Space Game"), ("chat", "Chat"), ("video", "Video")];
    Fake {
        entries: apps
            .map(|(id, name)| Entry {
                name: name.into(),
                ..entry(id)
            })
            .into(),
        ..Fake::default()
    }
}

/// The service as the window's end of the bus sees it: requests and answers cross as text.
#[derive(Clone)]
pub struct Wire {
    pub service: Arc<Mutex<Service<Fake>>>,
    pub running: Rc<Cell<bool>>,
}

impl Link for Wire {
    fn call(&mut self, request: &Request) -> Option<Answer> {
        if !self.running.get() {
            return None;
        }
        let request = serde_json::from_str(&serde_json::to_string(request).unwrap()).unwrap();
        let answer = self.service.lock().unwrap().handle(request);
        Some(serde_json::from_str(&serde_json::to_string(&answer).unwrap()).unwrap())
    }
}

pub struct Folder(pub PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct Ui {
    pub screens: Entity<Screens<Remote<Wire>>>,
    pub cx: VisualTestContext,
    pub wire: Wire,
    pub seconds: u64,
    /// How many times the window asked for the service to be started.
    pub started: Rc<Cell<u32>>,
    pub folder: Folder,
}

impl Ui {
    pub fn new(set_up: &[Request]) -> Ui {
        let folder = Folder(std::env::temp_dir().join(format!("afe-lock-ui-{}", new_id())));
        Ui::on(folder, set_up, true, 4000.)
    }

    pub fn on(folder: Folder, set_up: &[Request], running: bool, height: f32) -> Ui {
        let mut service = Service::open(&folder.0, desktop(), tick(0));
        for request in set_up {
            service.handle(request.clone()).unwrap();
        }
        service.tick(tick(0));
        let wire = Wire {
            service: Arc::new(Mutex::new(service)),
            running: Rc::new(Cell::new(running)),
        };
        let started = Rc::new(Cell::new(0));
        let mut cx = TestAppContext::single();
        cx.update(|cx| {
            gpui_kit::init(cx);
            base::apply(Look::default(), false, false, cx);
            cx.set_reduce_motion(true);
        });
        let (link, asked, comes_up) = (wire.clone(), started.clone(), wire.running.clone());
        let mut screens = None;
        let window = cx.add_window(|window, cx| {
            let backend = Remote::new(link, move || {
                asked.set(asked.get() + 1);
                comes_up.set(true);
            });
            let view = cx.new(|cx| Screens::new(backend, window, cx));
            screens = Some(view.clone());
            gpui_kit::base::Root::new(view, window, cx)
        });
        let cx = VisualTestContext::from_window(window.into(), &cx);
        cx.simulate_resize(size(px(1200.), px(height)));
        Ui {
            screens: screens.unwrap(),
            cx,
            wire,
            seconds: 0,
            started,
            folder,
        }
    }

    pub fn go(&mut self, section: Section) {
        self.screens
            .update(&mut self.cx, |screens, cx| screens.go(section, cx));
        self.cx.run_until_parked();
    }

    pub fn click(&mut self, id: &'static str) {
        self.cx.run_until_parked();
        let bounds = self
            .cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("{id} is not on the screen"));
        self.cx.simulate_click(bounds.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    pub fn shows(&mut self, id: &'static str) -> bool {
        self.cx.run_until_parked();
        self.cx.debug_bounds(id).is_some()
    }

    /// A key pressed and let go: a focused control acts on the way up.
    pub fn press(&mut self, key: &str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.cx.update(|window, cx| {
            window.dispatch_keystroke(keystroke.clone(), cx);
            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
            window.refresh();
        });
        self.cx.run_until_parked();
    }

    pub fn typed(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    /// Time passes for the service, which looks once, then the window asks again.
    pub fn pass(&mut self, seconds: u64) -> Report {
        self.seconds += seconds;
        let report = self.wire.service.lock().unwrap().tick(tick(self.seconds));
        self.cx.executor().advance_clock(Duration::from_secs(1));
        self.cx.run_until_parked();
        report
    }

    pub fn model(&mut self) -> Model {
        self.screens
            .update(&mut self.cx, |screens, _| screens.model().clone())
    }

    pub fn at(&mut self) -> (Section, Option<usize>) {
        self.screens.update(&mut self.cx, |screens, _| screens.at())
    }

    pub fn error(&mut self) -> String {
        self.screens.update(&mut self.cx, |screens, _| {
            screens.error().unwrap_or_default().to_owned()
        })
    }
}

pub fn app(id: &str) -> App {
    App {
        platform: Platform::Desktop,
        id: id.into(),
    }
}

pub fn group(id: &str, name: &str, apps: &[&str]) -> Request {
    Request::SaveGroup(Group {
        id: id.into(),
        name: name.into(),
        apps: apps.iter().map(|a| app(a)).collect(),
        ..Group::default()
    })
}

/// Locks `group`, unlocks after a 5 minute wait, for 15 minutes.
pub fn a_profile(id: &str, name: &str, group: &str) -> Profile {
    Profile {
        id: id.into(),
        name: name.into(),
        groups: [(group.to_owned(), Rule::default())].into(),
        unlock: Unlock {
            emergency_wait: 60,
            emergency_open: 60,
            gate: Gate {
                methods: [Method::Wait].into(),
                wait_minutes: 5,
                confirm: Confirm::Within,
                confirm_minutes: 5,
            },
            emergency: false,
        },
        ..Profile::default()
    }
}

/// Group "Games" and the profile "Work" that locks it.
pub fn work() -> Vec<Request> {
    vec![
        group("games", "Games", &["game", "chat"]),
        Request::SaveProfile(a_profile("work", "Work", "games")),
    ]
}

pub fn locked(extra: impl FnOnce(&mut Profile)) -> Ui {
    let mut profile = a_profile("work", "Work", "games");
    extra(&mut profile);
    Ui::new(&[
        group("games", "Games", &["game", "chat"]),
        Request::SaveProfile(profile),
        Request::LockNow {
            profile: "work".into(),
            minutes: 120,
        },
    ])
}
