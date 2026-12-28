//! The window on the real service, with a pretend desktop and a clock the test moves
//! (S-UI-003 to S-UI-005, S-DESK-004).

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use afe_lock_app::backend::Remote;
use afe_lock_app::service::BlockView;
use afe_lock_core::*;
use afe_lock_desktop::*;
use afe_lock_ui::base;
use afe_lock_ui::design::Look;
use afe_lock_ui::screens::{Model, Screens, Section, Way};
use gpui_kit::{
    AppContext as _, Entity, KeyUpEvent, Keystroke, Modifiers, PlatformInput, TestAppContext,
    VisualTestContext, px, size,
};

#[path = "../../desktop/tests/common/system.rs"]
mod system;
use system::*;

fn tick(seconds: u64) -> Tick {
    Tick {
        utc: 1_800_000_000 + seconds as i64,
        offset: 0,
        boot: 1,
        mono: 100 + seconds,
        synced: false,
    }
}

fn desktop() -> Fake {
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
struct Wire {
    service: Arc<Mutex<Service<Fake>>>,
    running: Rc<Cell<bool>>,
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

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Ui {
    screens: Entity<Screens<Remote<Wire>>>,
    cx: VisualTestContext,
    wire: Wire,
    seconds: u64,
    /// How many times the window asked for the service to be started.
    started: Rc<Cell<u32>>,
    folder: Folder,
}

impl Ui {
    fn new(set_up: &[Request]) -> Ui {
        let folder = Folder(std::env::temp_dir().join(format!("afe-lock-ui-{}", new_id())));
        Ui::on(folder, set_up, true, 4000.)
    }

    fn on(folder: Folder, set_up: &[Request], running: bool, height: f32) -> Ui {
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

    fn go(&mut self, section: Section) {
        self.screens
            .update(&mut self.cx, |screens, cx| screens.go(section, cx));
        self.cx.run_until_parked();
    }

    fn click(&mut self, id: &'static str) {
        self.cx.run_until_parked();
        let bounds = self
            .cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("{id} is not on the screen"));
        self.cx.simulate_click(bounds.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn shows(&mut self, id: &'static str) -> bool {
        self.cx.run_until_parked();
        self.cx.debug_bounds(id).is_some()
    }

    /// A key pressed and let go: a focused control acts on the way up.
    fn press(&mut self, key: &str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.cx.update(|window, cx| {
            window.dispatch_keystroke(keystroke.clone(), cx);
            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
            window.refresh();
        });
        self.cx.run_until_parked();
    }

    fn typed(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    /// Time passes for the service, which looks once, then the window asks again.
    fn pass(&mut self, seconds: u64) -> Report {
        self.seconds += seconds;
        let report = self.wire.service.lock().unwrap().tick(tick(self.seconds));
        self.cx.executor().advance_clock(Duration::from_secs(1));
        self.cx.run_until_parked();
        report
    }

    fn model(&mut self) -> Model {
        self.screens
            .update(&mut self.cx, |screens, _| screens.model().clone())
    }

    fn at(&mut self) -> (Section, Option<usize>) {
        self.screens.update(&mut self.cx, |screens, _| screens.at())
    }

    fn error(&mut self) -> String {
        self.screens.update(&mut self.cx, |screens, _| {
            screens.error().unwrap_or_default().to_owned()
        })
    }
}

fn app(id: &str) -> App {
    App {
        platform: Platform::Desktop,
        id: id.into(),
    }
}

fn group(id: &str, name: &str, apps: &[&str]) -> Request {
    Request::SaveGroup(Group {
        id: id.into(),
        name: name.into(),
        apps: apps.iter().map(|a| app(a)).collect(),
        ..Group::default()
    })
}

/// Locks `group`, unlocks after a 5 minute wait, for 15 minutes.
fn a_profile(id: &str, name: &str, group: &str) -> Profile {
    Profile {
        id: id.into(),
        name: name.into(),
        groups: [(group.to_owned(), Rule::default())].into(),
        unlock: Unlock {
            gate: Gate {
                methods: [Method::Wait].into(),
                wait_minutes: 5,
                confirm: Confirm::WithinFiveMinutes,
            },
            minutes: 15,
            emergency: false,
            used_time_final: false,
        },
        ..Profile::default()
    }
}

/// Group "Games" and the profile "Work" that locks it.
fn work() -> Vec<Request> {
    vec![
        group("games", "Games", &["game", "chat"]),
        Request::SaveProfile(a_profile("work", "Work", "games")),
    ]
}

fn locked(extra: impl FnOnce(&mut Profile)) -> Ui {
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

#[test]
fn test_t_desk_028_a_group_saved_in_the_window_is_blocked_by_the_service() {
    let mut ui = Ui::new(&[]);
    ui.click("first-profile");
    ui.go(Section::Groups);
    ui.click("new-group");
    ui.click("next");
    // Apps are listed by name: Chat, Space Game, Video.
    ui.click("group-apps-1");
    ui.click("next");
    ui.click("create");
    let group = ui.model().groups[0].clone();
    assert_eq!(group.name, "Group 1");
    assert_eq!(group.apps, [app("game")].into());

    let mut service = ui.wire.service.lock().unwrap();
    service
        .handle(Request::SaveProfile(a_profile("work", "Work", &group.id)))
        .unwrap();
    service
        .handle(Request::LockNow {
            profile: "work".into(),
            minutes: 30,
        })
        .unwrap();
    run(service.system_mut(), "game", 10);
    let report = service.tick(tick(1));
    assert_eq!(report.blocked[0].name, "Space Game");
}

#[test]
fn test_t_desk_029_with_no_service_the_window_says_so_and_can_start_it() {
    let folder = Folder(std::env::temp_dir().join(format!("afe-lock-ui-{}", new_id())));
    let mut ui = Ui::on(folder, &work(), false, 700.);
    assert!(ui.model().offline);
    assert!(ui.shows("start-service"));
    assert!(!ui.shows("new-profile"), "nothing else can be done");

    ui.click("start-service");
    assert_eq!(ui.started.get(), 1);
    ui.pass(1);
    assert!(ui.shows("new-profile"));
    assert_eq!(ui.model().profiles.len(), 1);
}

#[test]
fn test_t_desk_033_a_lock_the_service_starts_shows_within_2_seconds() {
    let mut profile = a_profile("work", "Work", "games");
    // tick(0) is a Friday at 08:00 UTC: the interval starts a minute later.
    profile.weekly = vec![Weekly {
        days: vec![chrono::Weekday::Fri],
        from: chrono::NaiveTime::from_hms_opt(8, 1, 0).unwrap(),
        to: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
    }];
    let mut ui = Ui::new(&[
        group("games", "Games", &["game"]),
        Request::SaveProfile(profile),
    ]);
    assert!(ui.model().locks.is_empty());

    ui.pass(59);
    assert!(ui.model().locks.is_empty());
    ui.pass(1);
    assert_eq!(ui.model().locks[0].name, "Work");
    assert!(ui.shows("unlock-0"));
}

#[test]
fn test_t_gui_012_every_section_opens_by_mouse_and_keyboard() {
    let mut ui = Ui::new(&work());
    let all = [
        ("nav-side-1", Section::Groups),
        ("nav-side-2", Section::Profiles),
        ("nav-side-3", Section::Focus),
        ("nav-side-4", Section::Settings),
        ("nav-side-0", Section::Home),
    ];
    for (id, section) in all {
        ui.click(id);
        assert_eq!(ui.at().0, section);
    }
    // From the item just clicked, Tab goes on to the next one, Enter opens it.
    ui.press("tab");
    ui.press("enter");
    assert_eq!(ui.at().0, Section::Groups);
}

#[test]
fn test_t_gui_013_a_lock_comes_first_with_its_end_time_left_and_apps() {
    let mut ui = locked(|_| {});
    let lock = ui.model().locks[0].clone();
    assert_eq!(lock.name, "Work");
    assert_eq!(lock.left, "2 h left");
    assert_eq!(lock.until.len(), 5, "an hour: {}", lock.until);
    assert_eq!(lock.part, 1.);
    let apps: Vec<&str> = lock.apps.iter().map(|a| a.name.as_ref()).collect();
    assert_eq!(apps, ["Chat", "Space Game"]);
    let hero = ui.cx.debug_bounds("open-lock-0").unwrap();
    let cards = ui.cx.debug_bounds("lock-now-0").unwrap();
    assert!(hero.top() < cards.top());

    ui.pass(3600);
    let lock = ui.model().locks[0].clone();
    assert_eq!(lock.left, "1 h left");
    assert_eq!(lock.part, 0.5);
}

#[test]
fn test_t_gui_014_a_daily_time_shows_the_minutes_left() {
    let mut profile = a_profile("work", "Work", "games");
    profile.groups.get_mut("games").unwrap().daily_minutes = Some(30);
    let mut ui = Ui::new(&[
        group("games", "Games", &["game"]),
        Request::SaveProfile(profile),
    ]);
    {
        let mut service = ui.wire.service.lock().unwrap();
        run(service.system_mut(), "game", 10);
        service.system_mut().windows[0].focused = true;
    }
    ui.pass(1);
    ui.pass(600);
    let daily = ui.model().daily[0].clone();
    assert_eq!((daily.left, daily.limit), (20, 30));
    assert!(ui.shows("open-today-0"));
}

#[test]
fn test_t_gui_016_unlocking_waits_then_confirms_and_a_missed_one_is_asked_again() {
    let mut ui = locked(|_| {});
    ui.click("unlock-0");
    ui.pass(299);
    assert!(matches!(
        ui.model().locks[0].way,
        Way::Waiting { left: 1, .. }
    ));
    assert!(!ui.shows("some-0"));
    ui.pass(1);
    assert!(ui.shows("some-0") && ui.shows("next-0"));

    ui.pass(301);
    assert!(matches!(ui.model().locks[0].way, Way::Ask { .. }));
    ui.click("unlock-0");
    ui.pass(300);
    ui.click("some-0");
    assert!(ui.model().open[0].until.is_some());
    assert!(!ui.shows("unlock-0"), "no longer a running lock");
}

#[test]
fn test_t_gui_017_an_emergency_waits_an_hour_then_says_when_it_returns() {
    let mut ui = locked(|p| p.unlock.emergency = true);
    ui.click("urgent-0");
    assert!(matches!(
        ui.model().locks[0].way,
        Way::Waiting {
            left: 3600,
            emergency: true,
            ..
        }
    ));
    ui.pass(3600);
    ui.click("some-0");
    ui.pass(15 * 60);
    let Way::Ask { emergency, .. } = ui.model().locks[0].way.clone() else {
        panic!("locked again");
    };
    assert!(
        emergency.unwrap().is_some(),
        "used: it says when it returns"
    );
    ui.click("urgent-0");
    assert!(
        matches!(ui.model().locks[0].way, Way::Ask { .. }),
        "disabled"
    );
}

#[test]
fn test_t_gui_018_a_lock_with_no_way_out_offers_none_and_says_its_end() {
    let mut ui = locked(|p| p.unlock.gate.methods.clear());
    let lock = ui.model().locks[0].clone();
    assert!(matches!(lock.way, Way::None));
    assert!(!lock.until.is_empty());
    assert!(!ui.shows("unlock-0") && !ui.shows("urgent-0"));
}

#[test]
fn test_t_gui_020_each_group_is_a_row_with_its_apps_and_profiles() {
    let mut requests = work();
    requests.push(group("videos", "Videos", &["video"]));
    let mut ui = Ui::new(&requests);
    ui.go(Section::Groups);
    let model = ui.model();
    let rows: Vec<&str> = model.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(rows, ["Games", "Videos"]);
    assert!(model.apps.iter().any(|a| a.name == "Video"));
    for id in [
        "open-group-0",
        "open-group-1",
        "edit-group-1",
        "delete-group-1",
    ] {
        assert!(ui.shows(id), "{id}");
    }
}

#[test]
fn test_t_gui_021_searching_lists_matches_and_keeps_what_was_picked() {
    let mut ui = Ui::new(&[group("games", "Games", &["chat"])]);
    ui.go(Section::Groups);
    ui.click("edit-group-0");
    ui.click("step-1");
    assert!(ui.shows("group-apps-2"), "all three");
    ui.click("Search apps");
    ui.typed("vid");
    assert!(ui.shows("group-apps-0"));
    assert!(!ui.shows("group-apps-1"), "only Video");
    ui.click("group-apps-0");
    ui.click("save");
    let group = ui.model().groups[0].clone();
    assert_eq!(group.apps, [app("chat"), app("video")].into());
}

#[test]
fn test_t_gui_022_cards_tell_locked_profiles_and_phone_apps_apart() {
    let phone = Group {
        id: "phone".into(),
        name: "Phone".into(),
        apps: [App {
            platform: Platform::Phone,
            id: "game".into(),
        }]
        .into(),
        ..Group::default()
    };
    let mut ui = Ui::new(&[
        group("games", "Games", &["game"]),
        Request::SaveGroup(phone),
        Request::SaveProfile(a_profile("a", "Work", "games")),
        Request::SaveProfile(a_profile("b", "Sleep", "phone")),
        Request::LockNow {
            profile: "a".into(),
            minutes: 60,
        },
    ]);
    ui.go(Section::Profiles);
    let model = ui.model();
    assert_eq!(model.locks.len(), 1);
    assert_eq!(model.locks[0].profile, "a");
    assert!(ui.shows("phone-Sleep") && !ui.shows("phone-Work"));
}

#[test]
fn test_t_gui_024_a_group_in_use_stays_and_the_profile_is_named() {
    let mut ui = Ui::new(&work());
    ui.go(Section::Groups);
    ui.click("delete-group-0");
    ui.click("question-1");
    assert_eq!(ui.error(), "Used by the profile Work");
    assert_eq!(ui.model().groups.len(), 1);
}

#[test]
fn test_t_gui_025_a_locked_profile_keeps_its_apps_and_takes_more() {
    let mut ui = locked(|_| {});
    ui.go(Section::Groups);
    ui.click("edit-group-0");
    ui.click("step-1");
    assert!(ui.shows("held-note"), "the reason is shown");
    // Chat is in the group and stays; Video joins it.
    ui.click("group-apps-0");
    ui.click("group-apps-2");
    ui.click("save");
    let group = ui.model().groups[0].clone();
    assert_eq!(group.apps, [app("chat"), app("game"), app("video")].into());
}

#[test]
fn test_t_gui_026_a_refused_group_keeps_what_was_typed_and_says_why() {
    let mut ui = Ui::new(&[group("games", "Games", &["game"])]);
    ui.go(Section::Groups);
    ui.click("edit-group-0");
    ui.click("step-1");
    // Its only app, listed after Chat, is taken out.
    ui.click("group-apps-1");
    ui.click("save");
    assert_eq!(ui.error(), "Choose at least one app");
    assert_eq!(ui.at(), (Section::Groups, Some(1)));
    assert_eq!(ui.model().groups[0].apps, [app("game")].into());
}

#[test]
fn test_t_gui_028_stopping_a_guarded_focus_waits_first() {
    let session = Session {
        id: "deep".into(),
        name: "Deep work".into(),
        icon: ICONS[0].into(),
        mode: Mode::Timer { minutes: 45 },
        groups: ["games".to_owned()].into(),
        stop: Some(Gate {
            methods: [Method::Wait].into(),
            wait_minutes: 5,
            confirm: Confirm::WithinFiveMinutes,
        }),
        devices: Devices::This,
        on_open: OnOpen::Close,
    };
    let mut ui = Ui::new(&[group("games", "Games", &["game"]), Request::Start(session)]);
    ui.go(Section::Focus);
    assert_eq!(ui.model().running.unwrap().time, "45:00");
    ui.click("unlock-100");
    assert!(matches!(
        ui.model().running.unwrap().way,
        Way::Waiting { left: 300, .. }
    ));
    assert!(!ui.shows("some-100"));
    ui.pass(300);
    assert_eq!(ui.model().running.unwrap().time, "40:00");
    ui.click("some-100");
    assert!(ui.model().running.is_none());
}

#[test]
fn test_t_gui_030_chosen_colours_are_kept_for_every_window() {
    let mut ui = Ui::new(&[]);
    ui.go(Section::Settings);
    let second = afe_lock_ui::design::PALETTES[1].key;
    ui.click(second);
    ui.click("mode-2");
    let chosen = ui.model().look;
    assert_eq!(chosen.palette, second);

    // Started again: the service and the window read it from disk. The warnings and block
    // screens take it from the service's settings.
    let folder = Folder(ui.folder.0.clone());
    std::mem::forget(ui.folder);
    let mut again = Ui::on(folder, &[], true, 700.);
    assert_eq!(again.model().look, chosen);
    let settings = again.wire.service.lock().unwrap().settings().clone();
    assert_eq!(afe_lock_app::view::look(&settings), chosen);
}

#[test]
fn test_t_gui_031_a_backup_is_not_imported_during_a_lock() {
    let mut ui = Ui::new(&work());
    let file = ui.folder.0.join("backup.json");
    ui.go(Section::Settings);
    ui.click("export");
    let chosen = file.clone();
    ui.cx.simulate_new_path_selection(move |_| Some(chosen));
    ui.cx.run_until_parked();
    assert!(fs::read_to_string(&file).unwrap().contains("Games"));

    ui.wire
        .service
        .lock()
        .unwrap()
        .handle(Request::LockNow {
            profile: "work".into(),
            minutes: 30,
        })
        .unwrap();
    ui.click("import");
    ui.cx
        .simulate_path_prompt_response(move |_| Some(vec![file]));
    ui.cx.run_until_parked();
    assert_eq!(ui.error(), "This cannot be made looser while a lock runs");
}

#[test]
fn test_t_gui_034_each_locked_app_is_shown_with_its_icon() {
    let mut ui = locked(|_| {});
    assert_eq!(ui.model().locks[0].apps.len(), 2);
    assert!(ui.shows("hero-app-Chat") && ui.shows("hero-app-Space Game"));
}

#[test]
fn test_t_gui_035_with_no_profile_home_offers_the_setup() {
    let mut ui = Ui::new(&[]);
    assert!(ui.shows("first-profile"));
    ui.click("first-profile");
    assert_eq!(ui.at(), (Section::Profiles, Some(0)));
}

#[test]
fn test_t_gui_036_a_new_group_keeps_its_icon_and_the_view_chosen() {
    let mut ui = Ui::new(&[]);
    ui.go(Section::Groups);
    ui.click("new-group");
    ui.click("group-icon-3");
    ui.click("next");
    ui.click("group-apps-100001");
    ui.click("group-apps-0");
    ui.click("next");
    ui.click("create");
    let model = ui.model();
    assert_eq!(model.groups[0].icon, ICONS[3]);
    assert_eq!(model.view, afe_lock_ui::complex::AppView::Grid);
}

#[test]
fn test_t_gui_037_the_narrowest_window_keeps_icons_and_apps_inside_their_cards() {
    let mut ui = Ui::new(&[group("games", "Games", &["game"])]);
    ui.cx.simulate_resize(size(px(480.), px(2000.)));
    ui.go(Section::Groups);
    ui.click("edit-group-0");
    for icon in ["group-icon-0", "group-icon-19"] {
        let bounds = ui.cx.debug_bounds(icon).unwrap();
        assert!(
            bounds.left() >= px(0.) && bounds.right() <= px(480.),
            "{icon}"
        );
    }
    ui.click("step-1");
    ui.click("group-apps-100001");
    for app in ["group-apps-0", "group-apps-2"] {
        let bounds = ui.cx.debug_bounds(app).unwrap();
        assert!(
            bounds.left() >= px(0.) && bounds.right() <= px(480.),
            "{app}"
        );
    }
}

#[test]
fn what_is_wrong_on_the_computer_is_said_on_home() {
    let mut ui = Ui::new(&work());
    ui.wire.service.lock().unwrap().system_mut().extension_off = true;
    ui.pass(1);
    assert!(ui.model().notices[0].contains("Window Calls"));
    assert!(ui.shows("notice-0"));
}

#[test]
fn test_t_gui_019_unlock_on_a_block_screen_opens_the_window() {
    let opened = Rc::new(Cell::new(0));
    for (unlockable, expected) in [(true, 1), (false, 1)] {
        let mut cx = TestAppContext::single();
        cx.update(|cx| {
            gpui_kit::init(cx);
            base::apply(Look::default(), false, false, cx);
        });
        let count = opened.clone();
        let window = cx.add_window(|window, cx| {
            let blocked = Blocked {
                name: "Space Game".into(),
                free_at: None,
                messages: Vec::new(),
                unlockable,
            };
            let unlock = move || count.set(count.get() + 1);
            let view = cx.new(|_| BlockView::new(blocked, unlock));
            gpui_kit::base::Root::new(view, window, cx)
        });
        let mut cx = VisualTestContext::from_window(window.into(), &cx);
        cx.simulate_resize(size(px(340.), px(520.)));
        cx.run_until_parked();
        let button = cx.debug_bounds("blocked-1");
        assert_eq!(button.is_some(), unlockable, "offered only with a way out");
        if let Some(button) = button {
            cx.simulate_click(button.center(), Modifiers::none());
            cx.run_until_parked();
        }
        assert_eq!(opened.get(), expected);
    }
}
