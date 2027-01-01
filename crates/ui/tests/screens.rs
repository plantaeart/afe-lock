//! What clicking through the screens does (S-UI-001, S-UI-003 to S-UI-005).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use afe_lock_core::{App, Devices, Mode, Platform, Session};
use afe_lock_ui::base;
use afe_lock_ui::design::{Look, PALETTES, Tone};
use afe_lock_ui::screens::fake::{Fake, Scenario};
use afe_lock_ui::screens::{
    Action, AppItem, Backend as _, Brand, Model, Notice, Opening, Permission, Screens, Section,
    Syncing, Update, network_steps,
};
use chrono::Timelike as _;
use gpui_kit::{
    AppContext as _, Entity, Modifiers, ScrollDelta, ScrollWheelEvent, TestAppContext,
    VisualTestContext, point, px, size,
};

/// The screens with made-up data, and the pointer of a user.
struct Ui {
    screens: Entity<Screens<Fake>>,
    cx: VisualTestContext,
}

impl Ui {
    /// In a window `height` high, by default tall enough to show a whole page.
    fn sized(height: f32) -> Ui {
        Ui::on(Fake::new(Scenario::Free, Look::default()), height)
    }

    fn with(backend: Fake) -> Ui {
        Ui::on(backend, 4000.)
    }

    fn on(backend: Fake, height: f32) -> Ui {
        let mut cx = TestAppContext::single();
        cx.update(|cx| {
            gpui_kit::init(cx);
            base::apply(Look::default(), false, false, cx);
            cx.set_reduce_motion(true);
        });
        let mut screens = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| Screens::new(backend, window, cx));
            screens = Some(view.clone());
            gpui_kit::base::Root::new(view, window, cx)
        });
        let mut cx = VisualTestContext::from_window(window.into(), &cx);
        cx.simulate_resize(size(px(1200.), px(height)));
        // As an app that is open: a test window starts behind.
        cx.update(|window, _| window.activate_window());
        Ui {
            screens: screens.unwrap(),
            cx,
        }
    }

    /// As on a phone: 360 wide, tall enough to show a whole page.
    fn phone() -> Ui {
        let ui = Ui::with(Fake::new(Scenario::Free, Look::default()).phone(&[]));
        ui.cx.simulate_resize(size(px(360.), px(4000.)));
        ui
    }

    fn open(section: Section) -> Ui {
        let mut ui = Ui::sized(4000.);
        ui.go(section);
        ui
    }

    /// As a click in the side bar.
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

    /// Lets the screens' own seconds pass.
    fn wait(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.cx.executor().advance_clock(Duration::from_secs(1));
            self.cx.run_until_parked();
        }
    }

    /// Rolls a wheel by whole words with the arrow keys, after a click on it.
    fn turn(&mut self, wheel: &'static str, words: i32) {
        self.click(wheel);
        let key = if words < 0 { "up" } else { "down" };
        for _ in 0..words.abs() {
            self.cx.simulate_keystrokes(key);
        }
        self.cx.run_until_parked();
    }

    fn typed(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn shows(&mut self, id: &'static str) -> bool {
        self.cx.run_until_parked();
        self.cx.debug_bounds(id).is_some()
    }

    /// Opens a profile's review from its row of Profiles.
    fn review(&mut self, index: usize) {
        const IDS: [(&str, &str); 3] = [
            ("open-profile-0", "edit-profile-0"),
            ("open-profile-1", "edit-profile-1"),
            ("open-profile-2", "edit-profile-2"),
        ];
        let (row, edit) = IDS[index];
        // A row stays open while its editor is visited.
        if !self.shows(edit) {
            self.click(row);
        }
        self.click(edit);
    }

    /// The section, and the step of what is being edited.
    fn at(&mut self) -> (Section, Option<usize>) {
        self.screens.update(&mut self.cx, |screens, _| screens.at())
    }

    fn model(&mut self) -> Model {
        self.screens
            .update(&mut self.cx, |screens, _| screens.backend_mut().model())
    }
}

#[test]
fn test_t_gui_124_settings_offers_a_newer_release() {
    let mut ui = Ui::open(Section::Settings);
    assert!(!ui.shows("update"));

    let fake = Fake::new(Scenario::Free, Look::default()).newer("9.9.9");
    let mut ui = Ui::with(fake);
    ui.go(Section::Settings);
    assert_eq!(ui.model().update, Some(Update::Out("9.9.9".into())));
    ui.click("update");
    assert_eq!(ui.model().update, Some(Update::Busy("9.9.9".into())));
}

#[test]
fn test_t_gui_125_it_checks_by_itself_when_opened_and_every_6_hours() {
    // A phone out of sight: nothing is asked every second, so hours pass at once.
    let fake = Fake::new(Scenario::Free, Look::default()).phone(&[]);
    let mut ui = Ui::with(fake);
    assert_eq!(ui.model().update, Some(Update::Latest));
    ui.cx.deactivate_window();

    // A release comes out while the app is open.
    ui.screens.update(&mut ui.cx, |screens, _| {
        screens.backend_mut().release("9.9.9");
    });
    ui.wait(5);
    assert_eq!(ui.model().update, Some(Update::Latest), "not asked yet");
    ui.cx
        .executor()
        .advance_clock(Duration::from_secs(6 * 3600));
    ui.cx.run_until_parked();
    assert_eq!(ui.model().update, Some(Update::Out("9.9.9".into())));
}

#[test]
fn test_t_gui_126_a_newer_release_marks_settings_and_shows_the_card() {
    let mut ui = Ui::sized(700.);
    assert!(!ui.shows("badge"));

    let fake = Fake::new(Scenario::Free, Look::default()).newer("9.9.9");
    let mut ui = Ui::on(fake, 700.);
    assert!(ui.shows("badge"), "in the side bar");
    ui.go(Section::Settings);
    // At the version card, at the end of the page.
    let button = ui.cx.debug_bounds("update").unwrap();
    assert!(button.bottom() <= px(700.), "{button:?}");
    ui.cx.simulate_resize(size(px(360.), px(700.)));
    assert!(ui.shows("badge"), "in the bottom bar");
}

#[test]
fn test_t_gui_127_the_version_card_says_each_state_and_offers_its_button() {
    let fake = Fake::new(Scenario::Free, Look::default());
    let mut ui = Ui::with(fake);
    ui.go(Section::Settings);
    let states = [
        (Update::Checking, "update-check"),
        (Update::Latest, "update-check"),
        (Update::Out("9.9.9".into()), "update"),
        (Update::Busy("9.9.9".into()), "update-busy"),
        (Update::Done("9.9.9".into()), "update-restart"),
        (Update::Failed("no network".into()), "update-check"),
    ];
    for (state, button) in states {
        ui.screens.update(&mut ui.cx, |screens, _| {
            screens.backend_mut().set_update(state.clone());
        });
        ui.wait(1);
        assert!(ui.shows(button), "{state:?}");
    }
    ui.click("update-check");
    assert_eq!(ui.model().update, Some(Update::Latest), "asked again");
}

#[test]
fn test_t_gui_015_lock_asks_how_long_and_confirms_over_a_day() {
    let mut ui = Ui::open(Section::Home);
    ui.click("lock-now-0");
    // "Other": the hours wheel from 1 to 25.
    ui.click("lock-for-3");
    ui.turn("lock-hours", 24);
    ui.click("lock-1");
    assert!(ui.model().locks.is_empty(), "not before the confirmation");
    ui.click("question-0");
    assert!(ui.model().locks.is_empty());

    ui.click("lock-now-0");
    ui.click("lock-for-1");
    ui.click("lock-1");
    assert_eq!(ui.model().locks[0].profile, "work");
}

#[test]
fn test_t_gui_023_an_existing_profile_opens_with_every_step() {
    let mut ui = Ui::open(Section::Profiles);
    ui.click("new-profile");
    assert_eq!(ui.at(), (Section::Profiles, Some(0)));
    ui.go(Section::Profiles);
    ui.review(0);
    for (step, at) in [("step-4", 4), ("step-2", 2), ("step-5", 5)] {
        ui.click(step);
        assert_eq!(ui.at(), (Section::Profiles, Some(at)));
    }
}

#[test]
fn test_t_gui_027_a_focus_needs_a_group_then_starts() {
    let mut ui = Ui::open(Section::Focus);
    ui.click("new-focus");
    ui.click("next");
    ui.click("next");
    assert_eq!(ui.at(), (Section::Focus, Some(1)), "no group chosen");
    ui.click("focus-groups-0");
    ui.click("next");
    // Pomodoro.
    ui.click("focus-mode-1");
    ui.click("next");
    ui.click("next");
    ui.click("start-now");
    let running = ui.model().running.unwrap();
    let pomodoro = Mode::Pomodoro {
        work: 25,
        short_break: 5,
        long_break: 15,
        rounds: 4,
    };
    assert_eq!(running.session.mode, pomodoro);
}

#[test]
fn test_t_gui_029_a_saved_focus_starts_with_its_choices() {
    let mut ui = Ui::open(Section::Focus);
    let saved = ui.model().saved[0].clone();
    ui.click("start-focus-0");
    assert_eq!(ui.model().running.unwrap().session, saved);
}

#[test]
fn test_t_gui_038_advanced_gives_one_app_its_own_time() {
    let mut ui = Ui::open(Section::Profiles);
    let video = |ui: &mut Ui| {
        let profiles = ui.model().profiles;
        let limits = profiles.into_iter().find(|p| p.id == "limits").unwrap();
        limits.groups["video"].clone()
    };
    assert!(video(&mut ui).app_minutes.is_empty());

    ui.review(2);
    ui.click("step-3");
    ui.click("advanced-1");
    // The third choice of the first app: 30 minutes.
    ui.click("app-time-1-0-2");
    ui.click("save");
    let rule = video(&mut ui);
    assert_eq!(rule.app_minutes.values().collect::<Vec<_>>(), [&30]);
    assert_eq!(rule.daily_minutes, Some(30), "the group's time stays");

    // A time of one's own, on the wheels: from 30 minutes to 2 hours 45.
    ui.review(2);
    ui.click("step-3");
    ui.click("app-time-1-0-5");
    ui.turn("app-time-1-0-hours", 2);
    ui.turn("app-time-1-0-minutes", 15);
    ui.click("save");
    let rule = video(&mut ui);
    assert_eq!(rule.app_minutes.values().collect::<Vec<_>>(), [&165]);
}

#[test]
fn test_t_gui_043_the_title_and_the_actions_stay_while_a_page_scrolls() {
    let mut ui = Ui::sized(600.);
    ui.go(Section::Profiles);
    ui.review(0);
    // The blocking step is longer than the window.
    ui.click("step-3");
    let title = ui.cx.debug_bounds("page-title").unwrap();
    let actions = ui.cx.debug_bounds("action-box").unwrap();
    let end = ui.cx.debug_bounds("page-end").unwrap();
    assert!(end.top() > px(600.), "the page is longer than the window");

    ui.cx.simulate_event(ScrollWheelEvent {
        position: point(px(600.), px(300.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-10_000.))),
        ..ScrollWheelEvent::default()
    });
    ui.cx.run_until_parked();
    assert_eq!(ui.cx.debug_bounds("page-title"), Some(title));
    assert_eq!(ui.cx.debug_bounds("action-box"), Some(actions));
    let end = ui.cx.debug_bounds("page-end").unwrap();
    assert!(end.top() <= actions.top(), "the last line is above the box");
}

#[test]
fn test_t_gui_045_a_new_item_only_offers_the_steps_reached() {
    let mut ui = Ui::open(Section::Profiles);
    ui.click("new-profile");
    ui.click("next");
    ui.click("step-4");
    assert_eq!(ui.at(), (Section::Profiles, Some(1)));
    ui.click("step-0");
    assert_eq!(ui.at(), (Section::Profiles, Some(0)));
}

#[test]
fn test_t_gui_046_a_profile_card_on_home_opens_its_review() {
    let mut ui = Ui::open(Section::Home);
    ui.click("open-quick-1");
    assert_eq!(ui.at(), (Section::Profiles, Some(5)));
    assert!(ui.model().locks.is_empty());
}

#[test]
fn test_t_gui_047_a_card_opens_on_the_review_and_edit_on_the_first_step() {
    let mut ui = Ui::open(Section::Profiles);
    assert!(!ui.shows("edit-profile-0"));
    ui.click("open-profile-0");
    assert_eq!(ui.at(), (Section::Profiles, None), "the row opens in place");
    ui.click("edit-profile-0");
    assert_eq!(ui.at(), (Section::Profiles, Some(5)));
    ui.click("way-back");
    ui.go(Section::Groups);
    ui.click("edit-group-0");
    assert_eq!(ui.at(), (Section::Groups, Some(0)));
}

#[test]
fn test_t_gui_048_the_review_tags_only_what_changed() {
    let mut ui = Ui::open(Section::Profiles);
    ui.review(0);
    assert!(!ui.shows("changed-blocking"));
    ui.click("step-3");
    // Saturday too.
    ui.click("when-0-5");
    ui.click("step-5");
    assert!(ui.shows("changed-blocking"));
    for other in ["changed-name", "changed-groups", "changed-unlock"] {
        assert!(!ui.shows(other), "{other}");
    }
}

#[test]
fn test_t_gui_049_unsaved_changes_are_not_discarded_without_asking() {
    let mut ui = Ui::open(Section::Groups);
    ui.click("edit-group-0");
    ui.go(Section::Home);
    assert_eq!(ui.at(), (Section::Home, None), "nothing changed");

    ui.go(Section::Groups);
    ui.click("edit-group-0");
    ui.click("group-icon-3");
    ui.go(Section::Home);
    assert_eq!(ui.at(), (Section::Groups, Some(0)), "asked first");
    ui.click("question-1");
    assert_eq!(ui.at(), (Section::Home, None));
    assert_eq!(ui.model().groups[0].icon, "gamepad-2");
}

#[test]
fn test_t_gui_050_create_saves_a_focus_and_start_now_does_not() {
    let to_the_end = |ui: &mut Ui| {
        ui.click("new-focus");
        ui.click("next");
        ui.click("focus-groups-0");
        ui.click("next");
        ui.click("next");
        ui.click("next");
    };
    let mut ui = Ui::open(Section::Focus);
    let saved = ui.model().saved.len();
    to_the_end(&mut ui);
    ui.click("create");
    let model = ui.model();
    assert_eq!(model.saved.len(), saved + 1);
    assert_eq!(model.saved.last().unwrap().name, "Focus 1");
    assert!(model.running.is_none());

    to_the_end(&mut ui);
    ui.click("start-now");
    let model = ui.model();
    assert_eq!(model.saved.len(), saved + 1);
    assert!(model.running.is_some());
}

#[test]
fn test_t_gui_051_an_edited_focus_keeps_its_place() {
    let mut ui = Ui::open(Section::Focus);
    let before: Vec<Session> = ui.model().saved;
    ui.click("edit-focus-0");
    assert_eq!(ui.at(), (Section::Focus, Some(0)));
    ui.click("step-2");
    // Stopwatch.
    ui.click("focus-mode-2");
    ui.click("save");
    let after = ui.model().saved;
    assert_eq!(after.len(), before.len());
    assert_eq!(after[0].id, before[0].id);
    assert_eq!(after[0].mode, Mode::Stopwatch);
}

#[test]
fn test_t_gui_052_home_offers_a_new_profile_in_its_header() {
    let mut ui = Ui::open(Section::Home);
    ui.click("new-profile");
    assert_eq!(ui.at(), (Section::Profiles, Some(0)));
    assert!(
        !Ui::phone().shows("new-profile"),
        "a phone has it on Profiles"
    );
}

#[test]
fn test_t_gui_053_home_says_a_profile_is_unlocked_and_until_when() {
    let mut ui = Ui::open(Section::Home);
    ui.click("lock-now-0");
    ui.click("lock-1");
    ui.click("unlock-0");
    // The preview's wait is ten seconds.
    ui.wait(11);
    ui.click("confirm-0");
    assert!(ui.shows("unlockable-note"), "confirmed, it is still locked");
    ui.click("open-15-0");
    let model = ui.model();
    assert!(model.locks.iter().all(|l| l.paused));
    assert_eq!(model.open[0].profile, "work");
    assert!(matches!(model.open[0].state, Opening::Until { .. }));
    assert!(ui.shows("open-0"));
    ui.click("relock-0");
    assert!(ui.shows("unlock-0"), "locked again, the next unlock waits");
}

#[test]
fn test_t_gui_063_a_phones_home_shows_the_time_as_a_ring_over_the_daily_times() {
    let mut ui = Ui::phone();
    ui.click("lock-now-0");
    ui.click("lock-1");
    ui.cx.simulate_resize(size(px(360.), px(800.)));
    ui.cx.run_until_parked();
    let ring = ui.cx.debug_bounds("home-ring").unwrap();
    let daily = ui.cx.debug_bounds("open-today-0").unwrap();
    assert!(ring.bottom() < daily.top(), "the lock comes first");
    // Above the section bar, without scrolling.
    assert!(daily.top() < px(700.), "the daily time is at {daily:?}");
}

#[test]
fn test_t_gui_061_a_phone_shows_the_block_screen_and_no_fold_choice() {
    let notice = Notice {
        name: "Chat".into(),
        free: "free at 17:00".into(),
        message: Some("Back to work".into()),
        unlockable: true,
    };
    let mut ui = Ui::with(
        Fake::new(Scenario::Free, Look::default())
            .phone(&[])
            .blocked(notice),
    );
    ui.click("blocked-1");
    assert_eq!(ui.at().0, Section::Home);
    assert!(ui.model().blocked.is_none());
    ui.go(Section::Profiles);
    ui.review(0);
    ui.click("step-3");
    assert!(ui.shows("rule-warning-0-0"), "the Blocking step");
    assert!(!ui.shows("rule-open-0-0"), "no fold on a phone");
}

#[test]
fn test_t_gui_131_back_on_a_block_screen_leaves_it_not_the_page_under_it() {
    let notice = Notice {
        name: "Chat".into(),
        free: "free at 17:00".into(),
        message: None,
        unlockable: false,
    };
    let fake = Fake::new(Scenario::Free, Look::default()).phone(&[]);
    let mut ui = Ui::with(fake.blocked(notice));
    let handled = ui.cx.update(|window, cx| {
        ui.screens
            .update(cx, |screens, cx| screens.back(window, cx))
    });
    ui.cx.run_until_parked();
    assert!(handled, "the screens say what to do with it");
    assert!(ui.model().blocked.is_none(), "the block screen is left");
}

#[test]
fn test_t_gui_070_a_phones_block_screen_shows_when_it_is_free_over_the_way_back() {
    let block = |free: &str| {
        let notice = Notice {
            name: "Chat".into(),
            free: free.into(),
            message: None,
            unlockable: true,
        };
        let fake = Fake::new(Scenario::Locked, Look::default())
            .phone(&[])
            .blocked(notice);
        let ui = Ui::with(fake);
        ui.cx.simulate_resize(size(px(360.), px(800.)));
        ui
    };
    let mut ui = block("free at 17:00");
    ui.cx.run_until_parked();
    let ring = ui.cx.debug_bounds("block-ring").unwrap();
    let back = ui.cx.debug_bounds("blocked-0").unwrap();
    assert!(
        ring.bottom() < back.top() && back.top() > px(600.),
        "{back:?}"
    );
    assert!(!block("until the session is stopped").shows("block-ring"));
}

#[test]
fn test_t_gui_062_a_phones_back_goes_back_and_asks_before_losing_changes() {
    let mut ui = Ui::with(Fake::new(Scenario::Free, Look::default()).phone(&[]));
    let back = |ui: &mut Ui| {
        let stayed = ui.cx.update(|window, cx| {
            ui.screens
                .update(cx, |screens, cx| screens.back(window, cx))
        });
        ui.cx.run_until_parked();
        stayed
    };
    ui.go(Section::Groups);
    ui.click("new-group");
    ui.click("Group name");
    ui.typed("Games");
    assert!(back(&mut ui));
    assert!(ui.shows("question-0"), "it asks before the name is lost");
    assert!(back(&mut ui), "back answers no");
    assert!(!ui.shows("question-0"));
    assert_eq!(ui.at(), (Section::Groups, Some(0)));
    assert!(back(&mut ui));
    ui.click("question-1");
    assert_eq!(ui.at(), (Section::Groups, None));
    assert!(back(&mut ui));
    assert_eq!(ui.at().0, Section::Home);
    assert!(!back(&mut ui), "on Home there is only the app to leave");
}

#[test]
fn test_t_gui_064_a_phones_guide_names_the_step_with_no_section_bar() {
    let mut ui = Ui::phone();
    ui.cx.simulate_resize(size(px(360.), px(800.)));
    ui.go(Section::Profiles);
    assert!(ui.shows("nav-bottom-0"), "the section bar");
    ui.click("new-profile");
    assert!(ui.shows("step-name"));
    assert!(!ui.shows("nav-bottom-0"), "no section bar in an editor");
    // The buttons are a bar under the page, edge to edge.
    let bar = ui.cx.debug_bounds("action-box").unwrap();
    let page_low = bar.bottom() >= px(799.) && bar.size.width >= px(360.);
    assert!(page_low, "{bar:?}");
    // A step reached can still be gone back to.
    ui.click("next");
    ui.click("step-0");
    assert_eq!(ui.at(), (Section::Profiles, Some(0)));
}

#[test]
fn test_t_gui_065_the_field_typed_in_stays_above_the_keyboard() {
    let mut ui = Ui::phone();
    ui.go(Section::Profiles);
    ui.review(2);
    ui.click("step-3");
    ui.click("Block message");
    // The keyboard comes: Android leaves the app what is above it.
    ui.cx.simulate_resize(size(px(360.), px(420.)));
    ui.cx.run_until_parked();
    let field = ui.cx.debug_bounds("Block message").unwrap();
    let buttons = ui.cx.debug_bounds("action-box").unwrap();
    assert!(
        field.top() >= px(0.) && field.bottom() <= buttons.top(),
        "the field is at {field:?}, the buttons at {buttons:?}"
    );
}

#[test]
fn test_t_gui_066_a_phones_controls_are_big_enough_to_touch() {
    let mut ui = Ui::phone();
    let tall = |ui: &mut Ui, ids: &[&'static str]| {
        ui.cx.run_until_parked();
        for &id in ids {
            let bounds = ui.cx.debug_bounds(id);
            let bounds = bounds.unwrap_or_else(|| panic!("{id} is not on the screen"));
            let high = bounds.size.height;
            assert!(high >= px(44.), "{id} is {high:?} high");
        }
    };
    tall(&mut ui, &["lock-now-0"]);
    ui.go(Section::Profiles);
    tall(&mut ui, &["new-profile", "open-profile-0"]);
    ui.click("open-profile-0");
    tall(
        &mut ui,
        &["card-lock-0", "edit-profile-0", "delete-profile-0"],
    );
    ui.review(0);
    ui.click("step-3");
    tall(&mut ui, &["step-3", "rule-warning-0-0"]);
    ui.go(Section::Settings);
    tall(&mut ui, &["mode-0", "export"]);
}

#[test]
fn test_t_gui_067_a_phone_card_has_no_edit_and_keeps_delete_in_a_menu() {
    let mut ui = Ui::phone();
    let cards = [
        (
            Section::Groups,
            "edit-group-0",
            "more-group-0",
            "delete-group-0",
        ),
        (
            Section::Focus,
            "edit-focus-0",
            "more-focus-0",
            "delete-focus-0",
        ),
    ];
    for (section, edit, more, delete) in cards {
        ui.go(section);
        assert!(!ui.shows(edit) && !ui.shows(delete), "{edit}, {delete}");
        ui.click(more);
        ui.click(delete);
        assert!(ui.shows("question-0"), "{delete} asks first");
        ui.click("question-0");
        assert_eq!(
            ui.at(),
            (section, None),
            "the card did not open under its menu"
        );
        assert!(!ui.shows(delete), "the menu has closed");
    }
    ui.go(Section::Profiles);
    ui.click("open-profile-0");
    ui.click("delete-profile-0");
    assert!(ui.shows("question-0"), "a profile asks first too");
}

#[test]
fn test_t_gui_069_nothing_runs_past_a_narrow_phone() {
    let mut ui = Ui::phone();
    let bounds = |ui: &mut Ui, id: &'static str| {
        ui.cx.run_until_parked();
        let bounds = ui.cx.debug_bounds(id);
        bounds.unwrap_or_else(|| panic!("{id} is not on the screen"))
    };
    ui.go(Section::Groups);
    let (card, more) = (
        bounds(&mut ui, "open-group-0"),
        bounds(&mut ui, "more-group-0"),
    );
    assert!(more.top() - card.top() < px(30.), "⋮ is under the name");
    ui.go(Section::Profiles);
    ui.review(0);
    ui.click("step-4");
    let label = bounds(&mut ui, "urgent-label");
    assert!(
        label.right() <= px(360.),
        "the label ends at {:?}",
        label.right()
    );
    ui.go(Section::Focus);
    ui.click("start-focus-0");
    let clock = bounds(&mut ui, "focus-run-clock");
    assert!(
        clock.left() >= px(0.) && clock.right() <= px(360.),
        "{clock:?}"
    );
}

#[test]
fn test_t_gui_071_a_phones_grids_are_centred() {
    let mut ui = Ui::phone();
    // The first and last of a full row: level, and as far from one edge as from the other.
    let centred = |ui: &mut Ui, first: &'static str, last: &'static str| {
        ui.cx.run_until_parked();
        let [a, b] = [first, last].map(|id| {
            let bounds = ui.cx.debug_bounds(id);
            bounds.unwrap_or_else(|| panic!("{id} is not on the screen"))
        });
        assert_eq!(a.top(), b.top(), "{first} and {last} are not on a row");
        let (left, right) = (a.left(), px(360.) - b.right());
        assert!(
            (left - right).abs() <= px(1.),
            "{first}..{last}: {left:?} on the left, {right:?} on the right"
        );
    };
    ui.go(Section::Profiles);
    ui.review(0);
    ui.click("step-2");
    centred(&mut ui, "profile-groups-0", "profile-groups-2");
    ui.go(Section::Groups);
    ui.click("open-group-0");
    ui.click("step-0");
    centred(&mut ui, "group-icon-0", "group-icon-5");
    ui.click("step-1");
    ui.click("group-apps-100001");
    centred(&mut ui, "group-apps-0", "group-apps-2");
    ui.click("group-apps-100002");
    centred(&mut ui, "group-apps-0", "group-apps-4");
}

#[test]
fn test_t_gui_072_a_title_stands_over_the_names_of_the_parts() {
    let mut ui = Ui::phone();
    let height = |ui: &mut Ui, id: &'static str| {
        ui.cx.run_until_parked();
        let bounds = ui.cx.debug_bounds(id);
        bounds
            .unwrap_or_else(|| panic!("{id} is not on the screen"))
            .size
            .height
    };
    ui.go(Section::Settings);
    let title = height(&mut ui, "title:Unlock objects");
    ui.go(Section::Profiles);
    ui.review(0);
    ui.click("step-4");
    let part = height(&mut ui, "part:Wait");
    assert!(title > part, "title {title:?}, part {part:?}");
}

#[test]
fn test_t_gui_073_the_buttons_under_a_phone_editor_are_as_wide_as_their_words() {
    let mut ui = Ui::phone();
    ui.go(Section::Groups);
    ui.click("new-group");
    ui.click("next");
    let [cancel, back, next] = ["cancel", "back", "next"].map(|id| {
        ui.cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("{id} is not on the screen"))
    });
    // The page's margin is 1 rem, the same on both sides.
    let margin = cancel.left();
    assert!(
        margin >= px(14.) && margin <= px(16.),
        "Cancel at {margin:?}"
    );
    assert_eq!(next.right(), px(360.) - margin, "Next");
    assert!(next.size.width < px(120.), "Next is {:?}", next.size.width);
    assert!(back.left() > px(180.), "Back stays beside Next: {back:?}");
}

#[test]
fn test_t_gui_074_a_card_menu_opens_under_its_button() {
    let mut ui = Ui::phone();
    ui.go(Section::Groups);
    ui.click("more-group-0");
    let button = ui.cx.debug_bounds("more-group-0").unwrap();
    let delete = ui.cx.debug_bounds("delete-group-0").unwrap();
    assert!(
        delete.top() >= button.bottom(),
        "{delete:?} covers {button:?}"
    );
    let out = button.right() - delete.right();
    assert!(out >= px(0.) && out <= px(8.), "{delete:?} and {button:?}");
}

#[test]
fn test_t_gui_075_a_group_tile_shows_its_first_apps() {
    let mut fake = Fake::new(Scenario::Free, Look::default()).phone(&[]);
    let mut games = fake.model().groups.first().cloned().unwrap();
    for id in ["mail", "shop"] {
        let mut app = games.apps.first().cloned().unwrap();
        app.id = id.into();
        games.apps.insert(app);
    }
    fake.run(Action::SaveGroup(games)).unwrap();
    let mut ui = Ui::with(fake);
    ui.cx.simulate_resize(size(px(360.), px(4000.)));
    ui.go(Section::Profiles);
    ui.click("new-profile");
    ui.click("next");
    ui.click("next");
    for shown in [
        "tile-app-Space Game",
        "tile-app-Music",
        "tile-app-Mail",
        "tile-app-more",
    ] {
        assert!(ui.shows(shown), "{shown}");
    }
    assert!(!ui.shows("tile-app-Shop"), "the fourth is only counted");
}

#[test]
fn test_t_gui_076_a_daily_time_profile_asks_for_days_and_times() {
    let mut ui = Ui::open(Section::Profiles);
    ui.click("new-profile");
    ui.click("type-1");
    ui.click("next");
    assert!(!ui.shows("start-0"), "the starting points are hours");
    ui.click("next");
    ui.click("profile-groups-0");
    ui.click("next");
    assert!(!ui.shows("add-time"), "no hours");
    assert!(ui.shows("rule-daily-0-0"));
    ui.click("next");
    assert!(ui.shows("used-up-note"));
    ui.click("next");
    ui.click("create");
    let made = ui.model().profiles.pop().unwrap();
    assert_eq!(made.daily_days.len(), 7);
    assert!(made.weekly.is_empty());
    let times: Vec<_> = made.groups.values().map(|r| r.daily_minutes).collect();
    assert_eq!(times, [Some(60)]);
}

#[test]
fn test_t_gui_078_a_locked_profile_keeps_its_type() {
    let mut ui = Ui::with(Fake::new(Scenario::Locked, Look::default()));
    ui.go(Section::Profiles);
    ui.review(0);
    ui.click("step-0");
    ui.click("type-1");
    ui.click("step-3");
    assert!(ui.shows("add-time"), "still hours");
}

#[test]
fn test_t_gui_080_a_dialog_and_a_message_stay_on_a_narrow_phone() {
    // A Galaxy S22 set to show things larger is about 339 wide.
    let mut ui = Ui::phone();
    ui.cx.simulate_resize(size(px(339.), px(4000.)));
    let inside = |ui: &mut Ui, id: &'static str| {
        let at = ui
            .cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("{id} is not on the screen"));
        assert!(
            at.left() >= px(12.) && at.right() <= px(327.),
            "{id}: {at:?}"
        );
    };
    ui.go(Section::Profiles);
    ui.click("open-profile-0");
    ui.click("card-lock-0");
    inside(&mut ui, "dialog");
    ui.click("lock-1");
    ui.go(Section::Home);
    ui.click("unlock-0");
    ui.wait(11);
    ui.click("confirm-0");
    ui.click("relock-lock-0");
    inside(&mut ui, "toast");
    let bar = ui.cx.debug_bounds("nav-bottom-0").expect("the section bar");
    let toast = ui.cx.debug_bounds("toast").expect("the message");
    assert!(toast.bottom() <= bar.top(), "{toast:?} over {bar:?}");
}

#[test]
fn test_t_gui_081_a_phones_screens_ask_nothing_while_left() {
    let mut ui = Ui::phone();
    ui.go(Section::Home);
    ui.click("lock-now-0");
    ui.click("lock-1");
    ui.click("unlock-0");
    ui.cx.deactivate_window();
    // The preview's wait is ten seconds, which pass only when asked.
    ui.wait(11);
    assert!(!ui.shows("confirm-0"));
    ui.cx.update(|window, _| window.activate_window());
    ui.wait(11);
    assert!(ui.shows("confirm-0"));
}

#[test]
fn test_t_gui_082_settings_pairs_and_removes_devices() {
    let mut ui = Ui::open(Section::Settings);
    assert!(!ui.shows("pairing-code"));
    ui.click("pair-phone");
    assert!(ui.shows("pairing-code"));
    ui.click("cancel-pair");
    assert!(!ui.shows("pairing-code"));

    let mut ui = Ui::with(Fake::new(Scenario::Free, Look::default()).paired());
    ui.go(Section::Settings);
    ui.click("unpair-0");
    assert_eq!(ui.model().devices.len(), 1, "asked first");
    ui.click("question-1");
    assert!(ui.model().devices.is_empty());

    let mut ui = Ui::phone();
    ui.go(Section::Settings);
    ui.click("pair-computer");
    assert_eq!(ui.model().devices.len(), 1);
    assert!(ui.shows("unpair-0"));
}

#[test]
fn test_t_gui_083_a_group_can_hold_the_apps_of_a_paired_phone() {
    let mut ui = Ui::with(Fake::new(Scenario::Free, Look::default()).paired());
    ui.go(Section::Groups);
    let before = ui.model().groups[0].apps.clone();
    ui.click("edit-group-0");
    ui.click("step-1");
    // After the computer's own 8 apps: the phone's, by name.
    ui.click("group-apps-8");
    ui.click("save");
    let apps = ui.model().groups[0].apps.clone();
    let theirs = App {
        platform: Platform::Phone,
        id: "calc".into(),
    };
    assert!(apps.contains(&theirs) && apps.is_superset(&before));
}

#[test]
fn test_t_gui_084_a_focus_says_which_devices_it_blocks() {
    let to_the_rules = |ui: &mut Ui| {
        ui.go(Section::Focus);
        ui.click("new-focus");
        ui.click("next");
        ui.click("focus-groups-0");
        ui.click("next");
        ui.click("next");
    };
    let mut ui = Ui::open(Section::Focus);
    to_the_rules(&mut ui);
    assert!(!ui.shows("focus-where-0"), "nothing is paired");

    let paired = || Ui::with(Fake::new(Scenario::Free, Look::default()).paired());
    let made = |ui: &mut Ui| {
        ui.click("next");
        ui.click("create");
        ui.model().saved.last().unwrap().devices
    };
    let mut ui = paired();
    to_the_rules(&mut ui);
    assert_eq!(made(&mut ui), Devices::Both, "both at first");
    let mut ui = paired();
    to_the_rules(&mut ui);
    ui.click("focus-where-1");
    assert_eq!(made(&mut ui), Devices::Other);
}

fn paired_settings() -> Ui {
    let mut ui = Ui::with(Fake::new(Scenario::Free, Look::default()).paired());
    ui.go(Section::Settings);
    ui
}

/// The apps step of the first group, on a computer with a phone paired.
fn paired_apps() -> Ui {
    let mut ui = Ui::with(Fake::new(Scenario::Free, Look::default()).paired());
    ui.go(Section::Groups);
    ui.click("edit-group-0");
    ui.click("step-1");
    ui
}

fn back(ui: &mut Ui) {
    ui.cx.update(|window, cx| {
        ui.screens
            .update(cx, |screens, cx| screens.back(window, cx));
    });
    ui.cx.run_until_parked();
}

#[test]
fn test_t_gui_085_the_pairing_code_keeps_its_size_in_the_middle_of_a_card() {
    let mut ui = Ui::open(Section::Settings);
    ui.click("pair-phone");
    let code = ui.cx.debug_bounds("pairing-code").unwrap();
    let card = ui.cx.debug_bounds("pairing-card").unwrap();
    assert_eq!(code.size, size(px(280.), px(280.)));
    assert!((code.center().x - card.center().x).abs() <= px(1.));
}

#[test]
fn test_t_gui_086_a_paired_device_has_a_card_and_can_be_renamed() {
    let mut ui = paired_settings();
    assert!(ui.shows("device-0") && !ui.shows("pair-phone"), "one only");
    ui.click("rename-0");
    ui.typed("Pocket");
    ui.click("rename-save");
    assert_eq!(ui.model().devices[0].name, "Pocket");
}

#[test]
fn test_t_gui_087_removing_a_device_says_what_goes_with_it() {
    let mut ui = paired_settings();
    ui.click("unpair-0");
    let asked = ui
        .screens
        .update(&mut ui.cx, |screens, _| screens.asked().map(str::to_owned));
    assert!(asked.unwrap().contains("Break apps"));
}

#[test]
fn test_t_gui_088_pairing_is_said_to_have_worked() {
    let mut ui = Ui::phone();
    ui.go(Section::Settings);
    assert!(!ui.shows("paired-1"));
    ui.click("pair-computer");
    ui.click("paired-1");
    assert!(!ui.shows("paired-1"));
}

#[test]
fn test_t_gui_089_apps_and_groups_say_whose_they_are_once_paired() {
    let mut ui = paired_apps();
    assert!(ui.shows("group-apps-mark-0") && ui.shows("group-apps-mark-8"));
    let mut ui = Ui::open(Section::Groups);
    ui.click("edit-group-0");
    ui.click("step-1");
    assert!(!ui.shows("group-apps-mark-0"));
}

#[test]
fn test_t_gui_090_a_filter_shows_the_phones_or_the_computers() {
    let mut ui = paired_apps();
    ui.click("kind-filter-1");
    assert!(ui.shows("group-apps-1") && !ui.shows("group-apps-2"));
    ui.click("cancel");
    ui.go(Section::Groups);
    assert!(
        !ui.shows("open-group-0"),
        "the computer's group is left out"
    );
    ui.click("kind-filter-2");
    assert!(ui.shows("open-group-0"));
    assert!(!Ui::open(Section::Groups).shows("kind-filter-0"));
}

#[test]
fn test_t_gui_091_every_page_shows_the_guard_at_its_top() {
    for section in Section::ALL {
        assert!(!Ui::open(section).shows("header-guard"), "{section:?}");
    }
    // On a phone it stays beside the title, also when the page's button wraps.
    let mut ui = Ui::phone();
    assert!(ui.shows("header-guard"));
    for tab in ["nav-bottom-1", "nav-bottom-2"] {
        ui.click(tab);
        let title = ui.cx.debug_bounds("page-title").unwrap();
        let guard = ui.cx.debug_bounds("header-guard").unwrap();
        assert!(guard.top() < title.bottom(), "{tab}");
    }
}

#[test]
fn test_t_gui_092_a_new_item_does_not_take_the_keyboard() {
    for (section, new) in [
        (Section::Groups, "new-group"),
        (Section::Focus, "new-focus"),
    ] {
        let mut ui = Ui::open(section);
        ui.click(new);
        ui.typed("zzz");
        // Nothing was typed anywhere: leaving asks nothing.
        back(&mut ui);
        assert_eq!(ui.at(), (section, None));
    }
}

#[test]
fn test_t_gui_093_a_confirmed_unlock_offers_how_long() {
    let mut ui = Ui::open(Section::Home);
    ui.click("lock-now-0");
    ui.click("lock-1");
    ui.click("unlock-0");
    ui.wait(11);
    ui.click("confirm-0");
    for id in ["open-5-0", "open-15-0", "open-30-0", "relock-lock-0"] {
        assert!(ui.shows(id), "{id}");
    }
    ui.click("open-off-0");
    assert!(matches!(ui.model().open[0].state, Opening::Off));
    ui.click("relock-0");
    assert!(ui.model().open.is_empty() && ui.shows("unlock-0"));
}

#[test]
fn test_t_gui_094_the_unlock_step_explains_itself_and_takes_a_time_of_ones_own() {
    let mut ui = Ui::open(Section::Profiles);
    ui.review(0);
    ui.click("step-4");
    assert!(ui.shows("wait-note") && ui.shows("confirm-note"));
    assert!(!ui.shows("unlock-minutes-0"), "picked at the unlock now");
    ui.click("confirm-2");
    // From 5 minutes to 20.
    ui.turn("confirm-minutes", 15);
    ui.click("save");
    let gate = ui.model().profiles[0].unlock.gate.clone();
    assert_eq!(gate.confirm_minutes, 20);
}

#[test]
fn test_t_gui_095_hours_are_read_on_the_chosen_clock() {
    let mut ui = Ui::open(Section::Settings);
    ui.click("hours-1");
    assert!(ui.model().twelve);
    ui.go(Section::Home);
    ui.click("lock-now-0");
    ui.click("lock-1");
    let until = ui.model().locks[0].until.clone();
    assert!(until.ends_with('M'), "{until}");
}

#[test]
fn test_t_gui_096_a_phone_rolls_the_hour_on_wheels() {
    let mut ui = Ui::phone();
    ui.go(Section::Profiles);
    ui.review(0);
    ui.click("edit-blocking");
    ui.click("when-0-10");
    let wheel = ui.cx.debug_bounds("wheel-hours").expect("the hours");
    ui.cx.simulate_event(ScrollWheelEvent {
        position: wheel.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });
    ui.wait(1);
    ui.click("hour-pick-1");
    ui.click("save");
    let from = ui.model().profiles[0].weekly[0].from;
    assert_eq!(from.to_string(), "10:00:00");
}

#[test]
fn test_t_gui_097_settings_says_the_version() {
    assert!(Ui::open(Section::Settings).shows("version"));
}

#[test]
fn test_t_gui_098_only_the_apps_in_view_are_built() {
    let apps = (0..300)
        .map(|n| AppItem {
            platform: Platform::Desktop,
            id: format!("app{n}"),
            name: format!("App {n:03}"),
            open: false,
            icon: None,
            device: None,
            away: false,
            coming: false,
            kind: None,
        })
        .collect();
    let mut ui = Ui::on(Fake::with_apps(Scenario::Free, Look::default(), apps), 800.);
    ui.go(Section::Groups);
    ui.click("new-group");
    ui.click("next");
    assert!(ui.shows("group-apps-0") && !ui.shows("group-apps-299"));
    ui.cx.simulate_event(ScrollWheelEvent {
        position: point(px(600.), px(400.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-100_000.))),
        ..Default::default()
    });
    ui.cx.run_until_parked();
    assert!(ui.shows("group-apps-299") && !ui.shows("group-apps-0"));
}

#[test]
fn test_t_gui_099_new_group_is_a_button_in_the_middle() {
    let mut ui = Ui::open(Section::Profiles);
    ui.review(0);
    ui.click("step-2");
    let button = ui.cx.debug_bounds("guide-group").unwrap();
    let title = ui.cx.debug_bounds("page-end").unwrap();
    assert!((button.center().x - title.center().x).abs() <= px(1.));
}

#[test]
fn test_t_gui_068_a_phone_shows_all_the_colours_at_once() {
    let mut ui = Ui::phone();
    ui.go(Section::Settings);
    let swatches: Vec<_> = PALETTES
        .iter()
        .map(|p| ui.cx.debug_bounds(p.key).unwrap())
        .collect();
    for (palette, swatch) in PALETTES.iter().zip(&swatches) {
        let size = swatch.size;
        assert!(
            size.width >= px(44.) && size.height >= px(44.),
            "{}: {size:?}",
            palette.key
        );
        assert!(swatch.right() <= px(360.), "{} is cut", palette.key);
    }
    let top = swatches
        .iter()
        .map(|s| s.top())
        .fold(px(4000.), |a, b| a.min(b));
    let bottom = swatches
        .iter()
        .map(|s| s.bottom())
        .fold(px(0.), |a, b| a.max(b));
    assert!(
        bottom - top <= px(300.),
        "{:?} from first to last",
        bottom - top
    );
}

#[test]
fn test_t_gui_100_one_running_profile_is_a_ring_and_several_are_cards() {
    let mut ui = Ui::open(Section::Home);
    ui.click("lock-now-0");
    ui.click("lock-1");
    assert!(ui.shows("home-ring") && !ui.shows("card-Work"));
    ui.click("lock-now-1");
    ui.click("lock-1");
    assert!(!ui.shows("home-ring"), "no main one among several");
    assert!(ui.shows("card-Work") && ui.shows("card-Sleep"));
}

#[test]
fn test_t_gui_101_what_is_not_running_is_listed_apart_with_lock() {
    let mut ui = Ui::open(Section::Home);
    assert!(ui.shows("nothing-locked"));
    assert!(ui.shows("lock-now-0") && ui.shows("lock-now-1") && ui.shows("lock-now-2"));
    ui.click("lock-now-0");
    ui.click("lock-1");
    assert!(!ui.shows("nothing-locked") && !ui.shows("lock-now-0"));
    assert!(ui.shows("lock-now-1") && ui.shows("lock-now-2"));
}

#[test]
fn test_t_gui_102_a_wait_is_a_filling_button_and_no_second_ring() {
    let mut ui = Ui::open(Section::Home);
    ui.click("lock-now-0");
    ui.click("lock-1");
    ui.click("unlock-0");
    assert!(ui.shows("waiting-0") && ui.shows("fill-waiting-0"));
    assert!(!ui.shows("confirm-0"));
    ui.wait(11);
    assert!(ui.shows("confirm-0") && !ui.shows("waiting-0"));
}

#[test]
fn test_t_gui_104_profiles_lists_the_running_ones_first() {
    let mut ui = Ui::open(Section::Home);
    ui.click("lock-now-1");
    ui.click("lock-1");
    ui.go(Section::Profiles);
    let [work, sleep] = ["open-profile-0", "open-profile-1"].map(|id| {
        ui.cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("{id} is not on the screen"))
    });
    assert!(sleep.top() < work.top(), "the running one is first");
    ui.click("open-profile-1");
    assert!(ui.shows("edit-profile-1") && !ui.shows("card-lock-1"));
    ui.click("open-profile-1");
    assert!(!ui.shows("edit-profile-1"), "and shuts again");
}

#[test]
fn test_t_gui_105_a_card_folds_away_where_it_was() {
    let mut ui = Ui::open(Section::Home);
    ui.cx.update(|_, cx| cx.set_reduce_motion(false));
    ui.wait(1);
    ui.click("lock-now-0");
    ui.click("lock-1");
    assert!(ui.shows("leaving-row-work"), "its row is closing");
    std::thread::sleep(std::time::Duration::from_millis(400));
    ui.wait(1);
    assert!(!ui.shows("leaving-row-work"));
}

#[test]
fn test_t_gui_107_the_pages_button_is_left_of_the_guard() {
    for (phone, section, new) in [
        (false, Section::Groups, "new-group"),
        (true, Section::Groups, "new-group"),
        (true, Section::Profiles, "new-profile"),
        (true, Section::Focus, "new-focus"),
    ] {
        let mut ui = if phone {
            Ui::phone()
        } else {
            Ui::open(section)
        };
        ui.go(section);
        let button = ui.cx.debug_bounds(new).unwrap();
        let title = ui.cx.debug_bounds("page-title").unwrap();
        assert!(button.top() < title.bottom(), "{section:?} {phone}");
        if phone {
            let guard = ui.cx.debug_bounds("header-guard").unwrap();
            assert!(button.right() <= guard.left(), "{section:?}");
            assert!(guard.top() < title.bottom(), "the guard stays at the top");
        } else {
            let page = ui.cx.debug_bounds("page-end").unwrap();
            assert_eq!(button.right(), page.right(), "{section:?}");
        }
        // A phone's button is its "+" alone.
        assert_eq!(button.size.width <= px(44.), phone, "{section:?}");
    }
}

#[test]
fn test_t_gui_108_a_phones_step_bar_is_easy_to_hit() {
    let mut ui = Ui::phone();
    ui.go(Section::Profiles);
    ui.review(0);
    let step = ui.cx.debug_bounds("step-3").unwrap();
    assert!(step.size.height >= px(56.), "{step:?}");
}

#[test]
fn test_t_gui_109_a_profiles_actions_are_icons_on_one_line() {
    let mut ui = Ui::phone();
    ui.go(Section::Profiles);
    ui.click("open-profile-0");
    let ids = ["edit-profile-0", "card-lock-0", "delete-profile-0"];
    let buttons = ids.map(|id| ui.cx.debug_bounds(id).unwrap());
    for button in buttons {
        assert_eq!(button.top(), buttons[0].top(), "one line");
        assert_eq!(button.size.width, button.size.height, "an icon alone");
    }
}

#[test]
fn test_t_gui_110_a_phone_exports_without_a_dialog_of_its_own() {
    let mut ui = Ui::phone();
    ui.go(Section::Settings);
    ui.click("export");
    assert!(ui.shows("toast"), "what came of it is said");
}

#[test]
fn test_t_gui_113_an_app_no_device_has_wears_a_cross() {
    assert!(!Ui::open(Section::Groups).shows("away"));
    let discord = AppItem {
        platform: Platform::Desktop,
        id: "com.example.discord".into(),
        name: "discord".into(),
        open: false,
        icon: None,
        device: None,
        away: true,
        coming: false,
        kind: None,
    };
    let fake = Fake::with_apps(Scenario::Free, Look::default(), vec![discord]);
    let mut ui = Ui::with(fake);
    ui.go(Section::Groups);
    assert!(ui.shows("away"));
}

fn on_its_way(waiting: bool) -> Syncing {
    Syncing {
        device: "Laptop".into(),
        got: 1,
        total: 2,
        waiting,
    }
}

#[test]
fn test_t_gui_114_icons_on_their_way_spin_under_a_bar_that_counts_them() {
    let app = AppItem {
        platform: Platform::Desktop,
        id: "com.example.discord".into(),
        name: "Discord".into(),
        open: false,
        icon: None,
        device: Some("Laptop".into()),
        away: false,
        coming: true,
        kind: None,
    };
    let fake = Fake::with_apps(Scenario::Free, Look::default(), vec![app]);
    let mut ui = Ui::with(fake.syncing(on_its_way(false)));
    assert!(ui.shows("syncing") && !ui.shows("waiting"));
    ui.go(Section::Groups);
    assert!(ui.shows("syncing"), "on every page");
    assert!(ui.shows("coming"));

    let fake = Fake::new(Scenario::Free, Look::default());
    let mut ui = Ui::with(fake.syncing(on_its_way(true)));
    assert!(ui.shows("waiting") && !ui.shows("coming"));
}

#[test]
fn test_t_gui_115_a_phone_without_its_network_offers_to_allow_it() {
    let fake = Fake::new(Scenario::Free, Look::default());
    let mut ui = Ui::with(fake.phone(&[]).local_off());
    ui.cx.simulate_resize(size(px(360.), px(4000.)));
    ui.go(Section::Settings);
    assert!(!ui.shows("allow-local"), "nothing to reach yet");
    ui.click("pair-computer");
    ui.click("paired-1");
    // The sentence wraps inside the phone's screen.
    let said = ui.cx.debug_bounds("slow-sharing").unwrap();
    assert!(said.right() <= px(360.), "{said:?}");
    ui.click("allow-local");
    assert!(!ui.shows("allow-local"));
}

#[test]
fn test_t_gui_117_a_long_device_name_never_hides_the_count() {
    let sync = Syncing {
        device: "A phone with a very long name indeed, the second one".into(),
        got: 34,
        total: 137,
        waiting: false,
    };
    let fake = Fake::new(Scenario::Free, Look::default());
    let mut ui = Ui::with(fake.phone(&[]).syncing(sync));
    ui.cx.simulate_resize(size(px(360.), px(4000.)));
    ui.cx.run_until_parked();
    let bar = ui.cx.debug_bounds("syncing").unwrap();
    let count = ui.cx.debug_bounds("sync-count").unwrap();
    assert!(count.size.width > px(20.), "{count:?}");
    assert!(count.right() <= bar.right(), "{count:?} {bar:?}");
}

#[test]
fn test_t_gui_118_settings_marks_each_need_beside_its_button() {
    let fake = Fake::new(Scenario::Free, Look::default())
        .phone(&[Permission::Battery])
        .brand(Brand::OnePlus, &[Permission::Startup]);
    let mut ui = Ui::with(fake);
    ui.cx.simulate_resize(size(px(360.), px(4000.)));
    // The list opens by itself at first use.
    ui.click("later");
    ui.go(Section::Settings);
    let button = ui.cx.debug_bounds("what-is-needed").unwrap();
    for mark in ["mark-0-on", "mark-1-off", "mark-2-check"] {
        let mark = ui.cx.debug_bounds(mark).unwrap();
        assert!(mark.left() >= button.right(), "{mark:?} {button:?}");
        assert!(mark.right() <= px(360.), "{mark:?}");
    }
}

#[test]
fn test_t_gui_119_a_finished_download_is_shown_green_then_leaves() {
    let sync = Syncing {
        device: "Laptop".into(),
        got: 2,
        total: 2,
        waiting: false,
    };
    let fake = Fake::new(Scenario::Free, Look::default());
    let mut ui = Ui::with(fake.syncing(sync));
    assert!(ui.shows("synced") && !ui.shows("syncing"));
    ui.wait(3);
    assert!(ui.shows("synced"), "long enough to be read");
    ui.wait(1);
    assert!(!ui.shows("synced"));
    ui.wait(2);
    assert!(!ui.shows("synced"), "not shown again");
}

#[test]
fn test_t_gui_120_the_sharing_status_stays_with_a_way_to_change_it() {
    let fake = Fake::new(Scenario::Free, Look::default());
    let mut ui = Ui::with(fake.phone(&[]).local_off());
    ui.cx.simulate_resize(size(px(360.), px(4000.)));
    ui.go(Section::Settings);
    ui.click("pair-computer");
    ui.click("paired-1");
    assert!(ui.shows("badge-off") && !ui.shows("badge-on"));
    let title = ui.cx.debug_bounds("status-title").unwrap();
    let under = ui.cx.debug_bounds("allow-local").unwrap();
    assert!(title.bottom() <= under.top(), "{title:?} {under:?}");
    let badge = ui.cx.debug_bounds("badge-off").unwrap();
    assert!(badge.left() >= title.right() && badge.top() < title.bottom());
    assert!(!ui.shows("status-help"));
    ui.click("wifi-help");
    let help = ui.cx.debug_bounds("status-help").unwrap();
    assert!(help.right() <= px(360.), "{help:?}");
    ui.click("wifi-help");
    assert!(!ui.shows("status-help"));
    let general = |brand| {
        let notes = network_steps(brand).into_iter().filter_map(|how| how.note);
        notes.collect::<String>().contains("may differ")
    };
    assert!(general(Brand::Other) && !general(Brand::OnePlus) && !general(Brand::Samsung));
    let how = network_steps(Brand::OnePlus);
    assert_eq!([how[0].title, how[1].title], ["Turn on", "Turn off"]);
    assert_eq!(how[1].steps.last(), Some(&("Choose", "Don't allow")));
    ui.click("allow-local");
    let said = ui.cx.debug_bounds("fast-sharing").unwrap();
    assert!(said.right() <= px(360.), "{said:?}");
    ui.click("stop-local");
    assert!(ui.shows("slow-sharing") && !ui.shows("fast-sharing"));

    // Before Android 17 there is nothing to allow.
    let mut ui = Ui::phone();
    ui.go(Section::Settings);
    ui.click("pair-computer");
    ui.click("paired-1");
    assert!(!ui.shows("slow-sharing") && !ui.shows("fast-sharing"));
}

#[test]
fn test_t_gui_121_an_emergency_unlock_is_chosen_and_shown_on_its_card() {
    let mut ui = Ui::open(Section::Profiles);
    ui.click("new-profile");
    ui.click("next");
    ui.click("next");
    ui.click("profile-groups-0");
    ui.click("next");
    ui.click("next");
    ui.click("urgent");
    ui.click("emergency-wait-0");
    ui.click("emergency-open-1");
    ui.click("next");
    ui.click("create");
    let unlock = ui.model().profiles.pop().unwrap().unlock;
    let times = (unlock.emergency_wait, unlock.emergency_open);
    assert_eq!((unlock.emergency, times), (true, (20, 30)));
    assert!(ui.shows("emergency-20-30"));
}

#[test]
fn test_t_gui_122_a_ready_made_focus_makes_its_groups_and_starts() {
    let mut ui = Ui::open(Section::Focus);
    let groups = ui.model().groups.len();
    ui.click("ready-1");
    assert!(ui.model().groups.len() > groups, "the groups it lacked");
    let running = ui.model().running.unwrap();
    assert_eq!(running.session.name, "Pomodoro Study");
    let saved = ui.model().saved;
    let study = saved.iter().find(|s| s.id == "ready-study").unwrap();
    assert!(!study.groups.is_empty());
    assert!(!ui.shows("ready-1"), "the page shows what runs");
}

#[test]
fn test_t_gui_116_icon_tiles_do_not_touch() {
    let mut ui = paired_apps();
    // The third view: icons only.
    ui.click("group-apps-100002");
    let first = ui.cx.debug_bounds("group-apps-0").unwrap();
    let next = ui.cx.debug_bounds("group-apps-1").unwrap();
    assert!(next.left() - first.right() >= px(3.), "{first:?} {next:?}");
}

/// The hours of a profile's blocking step, on a computer.
fn blocking(profile: usize) -> Ui {
    let mut ui = Ui::open(Section::Profiles);
    ui.review(profile);
    ui.click("step-3");
    ui
}

impl Ui {
    fn hours(&mut self) -> [String; 2] {
        self.cx.run_until_parked();
        self.screens
            .update(&mut self.cx, |screens, cx| screens.hours_typed(0, cx))
    }

    fn key(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    /// Types into an emptied field one character at a time, as a keyboard does.
    fn retype(&mut self, field: &'static str, text: &str) {
        self.click(field);
        self.key("ctrl-a backspace");
        for letter in text.chars() {
            self.typed(&letter.to_string());
        }
    }

    /// One click of a mouse wheel, downwards, over `id`.
    fn notch(&mut self, id: &'static str) {
        let position = self.cx.debug_bounds(id).expect(id).center();
        self.cx.simulate_event(ScrollWheelEvent {
            position,
            delta: ScrollDelta::Lines(point(0., -3.)),
            ..Default::default()
        });
        self.wait(1);
    }

    /// How far `id` is from the middle of the form.
    fn off_centre(&mut self, id: &'static str) -> f32 {
        let at = self.cx.debug_bounds(id).expect(id).center().x;
        let form = self.cx.debug_bounds("page-end").expect("form").center().x;
        f32::from(at - form).abs()
    }

    fn minutes_of_the_first_video_app(&mut self) -> Vec<u32> {
        let profiles = self.model().profiles;
        let limits = profiles.into_iter().find(|p| p.id == "limits").unwrap();
        limits.groups["video"]
            .app_minutes
            .values()
            .copied()
            .collect()
    }
}

#[test]
fn test_t_gui_133_a_typed_hour_takes_its_colon() {
    let mut ui = blocking(0);
    for (typed, read) in [("1945", "19:45"), ("730", "07:30"), ("27", "2")] {
        ui.retype("From", typed);
        assert_eq!(ui.hours()[0], read, "{typed}");
    }
    ui.retype("From", "2230");
    ui.key("backspace backspace backspace");
    assert_eq!(ui.hours()[0], "22", "deleting is not undone by the colon");
    // In the middle of a full hour: the second digit of 22:30 retyped.
    ui.retype("From", "2230");
    ui.key("left left left backspace");
    ui.typed("9");
    assert_eq!(ui.hours()[0], "2:30", "29 is no hour");
    ui.typed("1");
    assert_eq!(ui.hours()[0], "21:30");

    ui.screens.update(&mut ui.cx, |screens, _| {
        screens
            .backend_mut()
            .run(Action::SetHours { twelve: true })
            .unwrap();
    });
    ui.wait(1);
    ui.retype("From", "930p");
    assert_eq!(ui.hours()[0], "09:30");
    assert!(ui.pm()[0], "PM is chosen");
    ui.retype("From", "930a");
    assert!(!ui.pm()[0], "AM is chosen");
}

#[test]
fn test_t_gui_134_pick_time_unfolds_wheels_in_the_middle() {
    let mut ui = blocking(0);
    assert!(!ui.shows("from-hours"));
    ui.click("pick-time-0");
    assert!(ui.shows("from-hours") && ui.shows("to-hours"));
    assert!(ui.off_centre("hour-fold") < 1.);

    ui.retype("From", "1000");
    ui.turn("from-hours", 1);
    assert_eq!(ui.hours()[0], "11:00", "typed, then rolled");
    ui.retype("To", "2000");
    ui.turn("to-minutes", 1);
    assert_eq!(ui.hours()[1], "20:01");

    ui.click("pick-time-0");
    assert!(!ui.shows("from-hours"));
    assert_eq!(ui.hours(), ["11:00", "20:01"]);
}

#[test]
fn test_t_gui_135_unfolded_wheels_fold_by_their_button_escape_or_enter() {
    let mut ui = blocking(2);
    ui.click("advanced-1");
    ui.click("app-time-1-0-5");
    assert!(ui.shows("app-time-1-0-hours"));
    assert!(ui.off_centre("length-fold") < 1.);
    ui.turn("app-time-1-0-hours", 2);
    for fold in ["button", "escape", "enter"] {
        match fold {
            "button" => ui.click("app-time-1-0-5"),
            key => ui.key(key),
        }
        assert!(!ui.shows("app-time-1-0-hours"), "{fold}");
        ui.click("app-time-1-0-5");
        assert!(ui.shows("app-time-1-0-hours"), "{fold}: open again");
    }
    // Another set unfolds: this one folds.
    ui.click("rule-daily-1-5");
    assert!(ui.shows("rule-daily-1-hours"));
    assert!(!ui.shows("app-time-1-0-hours"));
    ui.click("save");
    assert_eq!(
        ui.minutes_of_the_first_video_app(),
        [180],
        "kept while folded"
    );
}

#[test]
fn test_t_gui_145_one_click_of_the_mouse_wheel_is_one_value() {
    let mut ui = blocking(2);
    ui.click("advanced-1");
    ui.click("app-time-1-0-5");
    ui.turn("app-time-1-0-minutes", 30);
    ui.notch("app-time-1-0-minutes");
    ui.click("save");
    // One hour, and on from minute 30.
    assert_eq!(ui.minutes_of_the_first_video_app(), [91]);
}

#[test]
fn test_t_gui_146_a_wheel_in_a_page_turns_only_once_clicked() {
    let mut ui = blocking(2);
    ui.click("advanced-1");
    ui.click("app-time-1-0-5");
    ui.notch("app-time-1-0-minutes");
    ui.click("app-time-1-0-minutes");
    ui.notch("app-time-1-0-minutes");
    // Somewhere that is nothing.
    ui.cx
        .simulate_click(point(px(600.), px(3900.)), Modifiers::none());
    ui.notch("app-time-1-0-minutes");
    ui.click("save");
    assert_eq!(ui.minutes_of_the_first_video_app(), [61], "one of three");
}

#[test]
fn test_t_gui_136_other_pressed_again_folds_the_wheels() {
    let mut ui = Ui::open(Section::Home);
    ui.click("lock-now-0");
    ui.click("lock-for-3");
    ui.turn("lock-hours", 24);
    ui.click("lock-for-3");
    assert!(!ui.shows("lock-hours"));
    ui.click("lock-1");
    assert!(ui.model().locks.is_empty(), "25 hours kept: asked again");
    assert!(ui.shows("question-0"));
}

impl Ui {
    fn pm(&mut self) -> [bool; 2] {
        self.cx.run_until_parked();
        self.screens
            .update(&mut self.cx, |screens, _| screens.hours_pm(0))
    }

    fn ask(&mut self, action: Action) {
        self.screens.update(&mut self.cx, |screens, _| {
            screens.backend_mut().run(action).unwrap();
        });
        self.wait(1);
    }

    fn said(&mut self) -> Vec<(Tone, String)> {
        self.cx.run_until_parked();
        self.screens.update(&mut self.cx, |screens, _| {
            screens
                .toasts()
                .map(|(tone, text)| (tone, text.to_owned()))
                .collect()
        })
    }

    /// Groups, where the first group is free to be deleted when `free`, and used if not.
    fn groups_to_delete(free: bool) -> Ui {
        let mut ui = Ui::sized(4000.);
        if free {
            for profile in ui.model().profiles {
                ui.ask(Action::DeleteProfile(profile.id));
            }
        }
        ui.go(Section::Groups);
        ui
    }
}

#[test]
fn test_t_gui_147_a_computer_shows_the_icons_ten_to_a_line() {
    let mut ui = Ui::sized(4000.);
    ui.cx.simulate_resize(size(px(1080.), px(4000.)));
    ui.go(Section::Groups);
    ui.click("new-group");
    let [first, tenth, eleventh] = ["group-icon-0", "group-icon-9", "group-icon-10"]
        .map(|id| ui.cx.debug_bounds(id).expect(id));
    let picked = ui.cx.debug_bounds("picked-icon").unwrap();
    let page = ui.cx.debug_bounds("page-end").unwrap();
    assert_eq!(first.top(), tenth.top(), "ten to a line");
    assert!(eleventh.top() > first.top());
    assert_eq!(first.left(), page.left());
    let short = f32::from(page.right() - tenth.right()).abs();
    assert!(short <= 1., "the line ends {short} px before the page");
    assert_eq!(picked.size.width, px(80.));
    // A tile's edge and padding lie around its drawn square.
    assert_eq!(picked.left(), first.left() + px(6.));
}

#[test]
fn test_t_gui_148_the_search_is_emptied_by_its_cross() {
    let mut ui = Ui::open(Section::Groups);
    ui.click("new-group");
    ui.click("next");
    assert!(!ui.shows("clear-search"), "nothing to empty");
    ui.click("Search apps");
    ui.typed("zzz");
    assert!(!ui.shows("group-apps-0"));
    ui.click("clear-search");
    assert!(!ui.shows("clear-search"));
    assert!(ui.shows("group-apps-0"), "every app again");
}

#[test]
fn test_t_gui_149_am_and_pm_are_picked_beside_the_hour() {
    assert!(!blocking(0).shows("half-when-0-0-1"), "24 hours");

    let mut ui = Ui::sized(4000.);
    ui.ask(Action::SetHours { twelve: true });
    ui.go(Section::Profiles);
    ui.review(0);
    ui.click("step-3");
    ui.retype("From", "730");
    ui.click("half-when-0-0-0");
    ui.click("half-when-0-0-1");
    ui.click("save");
    assert_eq!(
        ui.model().profiles[0].weekly[0].from.to_string(),
        "19:30:00"
    );

    let mut ui = Ui::phone();
    ui.ask(Action::SetHours { twelve: true });
    ui.go(Section::Profiles);
    ui.review(0);
    ui.click("edit-blocking");
    let before = ui.model().profiles[0].weekly[0].to;
    let other = if before.hour() < 12 {
        "half-when-0-1-1"
    } else {
        "half-when-0-1-0"
    };
    ui.click(other);
    ui.click("save");
    let after = ui.model().profiles[0].weekly[0].to;
    assert_eq!(after.hour(), (before.hour() + 12) % 24);
}

#[test]
fn test_t_gui_150_each_action_says_what_it_did() {
    let mut ui = Ui::groups_to_delete(true);
    ui.click("delete-group-0");
    ui.click("question-1");
    ui.go(Section::Settings);
    ui.click("hours-1");
    let said = ui.said();
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[0], (Tone::Open, "Group deleted".into()));
    assert_eq!(said[1], (Tone::Open, "Clock changed".into()));
}

#[test]
fn test_t_gui_151_a_refusal_is_said_and_kept_where_it_was_asked() {
    let mut ui = Ui::groups_to_delete(false);
    ui.click("delete-group-0");
    ui.click("question-1");
    let said = ui.said();
    let kept = ui
        .screens
        .update(&mut ui.cx, |screens, _| screens.error().map(str::to_owned));
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].0, Tone::Error);
    assert_eq!(kept, Some(said[0].1.clone()));
}

#[test]
fn test_t_gui_152_each_kind_of_message_has_its_sign_and_colour() {
    let kinds = [Tone::Open, Tone::Warning, Tone::Error];
    let colors = PALETTES[0].dark;
    for (at, kind) in kinds.into_iter().enumerate() {
        for other in &kinds[at + 1..] {
            assert_ne!(kind.sign(), other.sign());
            assert_ne!(kind.color(colors), other.color(colors));
        }
    }
}

#[test]
fn test_t_gui_153_three_messages_at_most_stay_on_a_phone() {
    let mut ui = Ui::phone();
    ui.go(Section::Settings);
    for id in ["hours-1", "hours-0", "hours-1", "hours-0"] {
        ui.click(id);
    }
    let said = ui.said();
    assert_eq!(said.len(), 3, "{said:?}");
    let stack = ui.cx.debug_bounds("toast").unwrap();
    let bar = ui.cx.debug_bounds("nav-bottom-0").unwrap();
    assert!(stack.bottom() <= bar.top(), "{stack:?} over {bar:?}");
    assert!(
        stack.left() >= px(0.) && stack.right() <= px(360.),
        "{stack:?}"
    );
}

#[test]
fn test_t_gui_154_a_message_empties_its_line_and_goes() {
    let mut ui = Ui::groups_to_delete(false);
    ui.click("delete-group-0");
    ui.click("question-1");
    ui.go(Section::Settings);
    ui.click("hours-1");
    assert_eq!(ui.said().len(), 2);
    ui.wait(4);
    let said = ui.said();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].0, Tone::Error);
    let toast = ui.cx.debug_bounds("toast-0").unwrap();
    let line = ui.cx.debug_bounds("toast-line-0").unwrap();
    assert!(line.size.width < toast.size.width / 2., "{line:?}");
    ui.click("toast-close-0");
    assert!(ui.said().is_empty());
}

#[test]
fn test_t_gui_155_a_wait_can_be_given_up_and_the_lock_stays() {
    let mut ui = Ui::open(Section::Home);
    ui.click("lock-now-0");
    ui.click("lock-1");
    // While it runs.
    ui.click("unlock-0");
    ui.click("stay-0");
    assert!(ui.shows("unlock-0") && !ui.shows("waiting-0"));
    // And once it is over.
    ui.click("unlock-0");
    ui.wait(11);
    assert!(ui.shows("confirm-0"));
    ui.click("stay-0");
    assert!(ui.shows("unlock-0") && !ui.shows("confirm-0"));
}
