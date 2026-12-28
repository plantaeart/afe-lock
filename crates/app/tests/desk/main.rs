//! The window and the service together, and installing them (S-DESK-004).

#![cfg(any(target_os = "linux", windows))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../common/ui.rs"]
mod ui;

use afe_lock_core::*;
use afe_lock_desktop::*;
use afe_lock_ui::screens::Section;
use ui::*;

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
