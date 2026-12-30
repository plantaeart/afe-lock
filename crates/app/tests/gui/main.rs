//! What clicking through the window does on the real service (S-UI-003 to S-UI-005).

#![cfg(any(target_os = "linux", windows))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../common/ui.rs"]
mod ui;

use std::cell::Cell;
use std::fs;
use std::rc::Rc;

use afe_lock_app::service::BlockView;
use afe_lock_core::*;
use afe_lock_desktop::*;
use afe_lock_ui::base;
use afe_lock_ui::design::Look;
use afe_lock_ui::screens::{Action, Backend as _, Opening, Section, Way};
use chrono::NaiveTime;
use gpui_kit::{AppContext as _, Modifiers, TestAppContext, VisualTestContext, px, size};
use ui::*;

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
    // With the day in front when it ends after midnight.
    let hour = lock.until.rsplit(' ').next().unwrap();
    assert_eq!(hour.len(), 5, "an hour: {}", lock.until);
    assert_eq!(lock.part, 1.);
    let apps: Vec<&str> = lock.apps.iter().map(|a| a.name.as_ref()).collect();
    assert_eq!(apps, ["Chat", "Space Game"]);
    assert!(ui.shows("home-ring") && ui.shows("open-lock-0"));
    assert!(!ui.shows("lock-now-0"), "what runs is not offered again");

    ui.pass(3600);
    let lock = ui.model().locks[0].clone();
    assert_eq!(lock.left, "1 h left");
    assert_eq!(lock.part, 0.5);
}

#[test]
fn test_t_gui_014_a_daily_time_shows_the_minutes_left() {
    let mut profile = a_profile("work", "Work", "games");
    profile.daily_days = afe_lock_core::EVERY_DAY.to_vec();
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
    assert!(!ui.shows("confirm-0"));
    ui.pass(1);
    assert!(ui.shows("confirm-0"));

    ui.pass(301);
    assert!(matches!(ui.model().locks[0].way, Way::Ask { .. }));
    ui.click("unlock-0");
    ui.pass(300);
    ui.click("confirm-0");
    assert!(matches!(ui.model().locks[0].way, Way::Unlockable));
    ui.click("open-15-0");
    assert!(matches!(ui.model().open[0].state, Opening::Until { .. }));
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
    ui.click("confirm-0");
    assert!(ui.model().locks[0].paused, "open for the emergency time");
    // That hour was also all the lock had left.
    ui.pass(3600);
    assert!(ui.model().locks.is_empty());
    ui.click("lock-now-0");
    ui.click("lock-1");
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
fn test_t_gui_077_a_used_up_time_offers_only_the_emergency_unlock() {
    let mut profile = a_profile("work", "Work", "games");
    profile.daily_days = afe_lock_core::EVERY_DAY.to_vec();
    profile.groups.get_mut("games").unwrap().daily_minutes = Some(1);
    profile.unlock.emergency = true;
    // A group of the same profile with time to spare.
    let mut free = profile.groups["games"].clone();
    free.daily_minutes = Some(60);
    profile.groups.insert("chat".into(), free);
    let mut ui = Ui::new(&[
        group("games", "Games", &["game"]),
        group("chat", "Chat", &["chat"]),
        Request::SaveProfile(profile),
    ]);
    {
        let mut service = ui.wire.service.lock().unwrap();
        run(service.system_mut(), "game", 10);
        service.system_mut().windows[0].focused = true;
    }
    ui.pass(1);
    ui.pass(60);
    assert_eq!(ui.model().locks.len(), 1);
    let lock = ui.model().locks[0].clone();
    let apps: Vec<&str> = lock.apps.iter().map(|a| a.name.as_ref()).collect();
    assert!(lock.used_up);
    assert_eq!(apps, ["Space Game"], "only what is used up is locked");
    assert!(!ui.shows("unlock-0"), "nothing to wait out");
    assert!(ui.shows("urgent-0"));
}

#[test]
fn test_t_gui_079_saving_a_profile_says_what_it_does_now() {
    let mut ui = Ui::new(&[group("games", "Games", &["game"])]);
    let save = |ui: &mut Ui, profile| {
        ui.screens.update(&mut ui.cx, |screens, _| {
            let said = screens.backend_mut().run(Action::SaveProfile(profile));
            said.unwrap().unwrap()
        })
    };

    let mut profile = a_profile("work", "Work", "games");
    assert_eq!(
        save(&mut ui, profile.clone()),
        "Profile saved. Locks only with \"Lock now\""
    );

    profile.daily_days = afe_lock_core::EVERY_DAY.to_vec();
    profile.groups.get_mut("games").unwrap().daily_minutes = Some(30);
    assert_eq!(
        save(&mut ui, profile.clone()),
        "Profile saved. Counting today"
    );

    // The test's clock starts at 08:00.
    let hour = |h| NaiveTime::from_hms_opt(h, 0, 0).unwrap();
    profile.daily_days.clear();
    profile.groups.get_mut("games").unwrap().daily_minutes = None;
    profile.weekly = vec![Weekly {
        days: afe_lock_core::EVERY_DAY.to_vec(),
        from: hour(7),
        to: hour(10),
    }];
    let said = save(&mut ui, profile);
    assert!(
        said.starts_with("Profile saved. Locked now, until "),
        "{said}"
    );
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
            confirm: Confirm::Within,
            confirm_minutes: 5,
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
    assert!(!ui.shows("confirm-100"));
    ui.pass(300);
    assert_eq!(ui.model().running.unwrap().time, "40:00");
    ui.click("confirm-100");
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
    assert!(ui.shows("panel-app-Chat") && ui.shows("panel-app-Space Game"));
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
            let view = cx.new(|_| BlockView::new(blocked, false, unlock));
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

/// Through the guide from the type step to the summary, locking the first group.
fn to_the_summary(ui: &mut Ui) {
    ui.click("next");
    ui.click("next");
    ui.click("profile-groups-0");
    ui.click("next");
    ui.click("next");
    ui.click("next");
    assert_eq!(ui.at(), (Section::Profiles, Some(5)));
}

#[test]
fn test_t_gui_054_going_back_in_the_guide_keeps_what_was_entered() {
    let mut ui = Ui::new(&[group("games", "Games", &["game"])]);
    ui.click("first-profile");
    ui.click("next");
    // The name is changed only when tapped.
    ui.click("Profile name");
    ui.cx.simulate_keystrokes("ctrl-a");
    ui.typed("Deep");
    ui.click("next");
    ui.click("profile-groups-0");
    ui.click("next");
    ui.click("add-time");
    ui.click("next");
    assert_eq!(ui.at(), (Section::Profiles, Some(4)));
    ui.click("step-1");
    assert_eq!(ui.at(), (Section::Profiles, Some(1)));
    ui.click("next");
    ui.click("next");
    ui.click("next");
    ui.click("next");
    ui.click("create");
    let profile = ui.model().profiles[0].clone();
    assert_eq!(profile.name, "Deep");
    assert_eq!(profile.groups.keys().collect::<Vec<_>>(), ["games"]);
    assert_eq!(profile.weekly.len(), 1);
}

#[test]
fn test_t_gui_055_a_group_is_picked_or_created_inside_the_guide() {
    let mut ui = Ui::new(&[group("games", "Games", &["game"])]);
    ui.click("first-profile");
    ui.click("next");
    ui.click("next");
    ui.click("profile-groups-0");
    ui.click("guide-group");
    ui.click("next");
    ui.click("group-apps-0");
    ui.click("next");
    ui.click("create");
    assert_eq!(ui.at(), (Section::Profiles, Some(2)), "back in the guide");
    ui.click("next");
    ui.click("next");
    ui.click("next");
    ui.click("create");
    assert_eq!(ui.model().groups.len(), 2);
    assert_eq!(ui.model().profiles[0].groups.len(), 2);
}

#[test]
fn test_t_gui_056_a_step_with_no_group_is_not_left_and_says_why() {
    let mut ui = Ui::new(&[group("games", "Games", &["game"])]);
    ui.click("first-profile");
    ui.click("next");
    ui.click("next");
    ui.click("next");
    assert_eq!(ui.at(), (Section::Profiles, Some(2)));
    assert_eq!(ui.error(), "Choose at least one group");
}

#[test]
fn test_t_gui_057_the_summary_of_a_barcode_profile_warns_of_losing_the_object() {
    let mut profile = a_profile("work", "Work", "games");
    profile.unlock.gate.methods = [Method::Barcode].into();
    let mut ui = Ui::new(&[
        group("games", "Games", &["game"]),
        Request::SaveProfile(profile),
    ]);
    ui.go(Section::Profiles);
    ui.click("open-profile-0");
    ui.click("edit-profile-0");
    assert!(ui.shows("lost-object-warning"));
    assert!(!ui.shows("no-way-out"), "a barcode is a way out");
}

#[test]
fn test_t_gui_058_leaving_at_the_summary_creates_and_locks_nothing() {
    let mut ui = Ui::new(&[group("games", "Games", &["game"])]);
    ui.click("first-profile");
    to_the_summary(&mut ui);
    ui.go(Section::Home);
    // Asked first, then discarded.
    ui.click("question-1");
    assert_eq!(ui.at(), (Section::Home, None));
    assert!(ui.model().profiles.is_empty() && ui.model().locks.is_empty());
}

#[test]
fn test_t_gui_059_a_group_made_on_its_own_screen_can_be_picked_later() {
    let mut ui = Ui::new(&[]);
    ui.go(Section::Groups);
    ui.click("new-group");
    ui.click("next");
    ui.click("group-apps-0");
    ui.click("next");
    ui.click("create");
    ui.go(Section::Profiles);
    ui.click("new-profile");
    to_the_summary(&mut ui);
    ui.click("create");
    assert_eq!(ui.model().profiles[0].groups.len(), 1);
}

#[test]
fn test_t_gui_060_the_sleep_start_fills_name_and_hours_but_picks_no_app() {
    let mut ui = Ui::new(&[group("games", "Games", &["game"])]);
    ui.click("first-profile");
    ui.click("next");
    ui.click("start-2");
    ui.click("next");
    // Nothing chosen for the user.
    ui.click("next");
    assert_eq!(ui.at(), (Section::Profiles, Some(2)));
    ui.click("profile-groups-0");
    ui.click("next");
    // One day less: every value can be changed.
    ui.click("when-0-6");
    ui.click("next");
    ui.click("next");
    ui.click("create");
    let profile = ui.model().profiles[0].clone();
    assert_eq!(profile.name, "Sleep");
    let hours = &profile.weekly[0];
    assert_eq!(hours.days.len(), 6);
    assert_eq!(
        (hours.from.to_string(), hours.to.to_string()),
        ("23:00:00".to_owned(), "07:00:00".to_owned())
    );
}

#[test]
fn test_t_gui_112_an_app_no_device_has_is_still_shown() {
    let phone_app = App {
        platform: Platform::Phone,
        id: "com.example.discord".into(),
    };
    let games = Group {
        id: "games".into(),
        name: "Games".into(),
        apps: [phone_app].into(),
        ..Group::default()
    };
    let mut ui = Ui::new(&[Request::SaveGroup(games)]);
    let apps = ui.model().apps;
    let shown = apps.iter().find(|a| a.id == "com.example.discord");
    let shown = shown.expect("listed with no phone paired");
    assert_eq!((shown.name.as_str(), shown.away), ("discord", true));
    assert!(
        apps.iter()
            .all(|a| a.away == (a.platform == Platform::Phone))
    );
}
