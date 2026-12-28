//! S-CORE-005 (focus sessions) and S-CORE-006 (backup file).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use afe_lock_core::*;
use common::*;

fn groups() -> Sim {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.group("chat", &["talk"]);
    s
}

fn f() -> Target {
    Target::Session("f".into())
}

#[test]
fn test_t_unit_091_a_saved_focus_keeps_its_name_and_icon() {
    let mut s = groups();
    let mut focus = session("f", Mode::Stopwatch, &["fun"], None);
    focus.name = "Reading".into();
    focus.icon = "book-open".into();
    s.core.save_session(focus.clone()).unwrap();
    assert_eq!(s.core.saved_session("f").unwrap().value, focus);
    focus.icon = "rocket".into();
    assert_eq!(s.core.save_session(focus), Err(Refusal::UnknownIcon));
}

#[test]
fn test_t_unit_055_timer_blocks_its_groups_for_its_length() {
    let mut s = groups();
    let timer = session("f", Mode::Timer { minutes: 45 }, &["fun", "chat"], None);
    s.core.start_session(timer, false).unwrap();
    s.minutes(44);
    assert!(s.blocked("game") && s.blocked("talk"));
    s.minutes(1);
    assert!(!s.blocked("game") && !s.blocked("talk"));
}

#[test]
fn test_t_unit_056_pomodoro_opens_during_breaks() {
    let mut s = groups();
    s.core
        .start_session(session("f", Mode::POMODORO, &["fun"], None), false)
        .unwrap();
    s.minutes(10);
    assert!(s.blocked("game"));
    s.minutes(17);
    assert!(!s.blocked("game"));
    s.minutes(4);
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_057_stopwatch_runs_until_stopped() {
    let mut s = groups();
    let stop = Some(gate(&[Method::Wait], 30));
    s.core
        .start_session(session("f", Mode::Stopwatch, &["fun"], stop), false)
        .unwrap();
    s.minutes(3 * 60);
    assert!(s.blocked("game"));
    assert_eq!(s.core.session_elapsed("f"), Some(3 * 3600));
    assert_eq!(s.core.stop_session("f"), Ok(()));
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_058_stopping_applies_the_session_choice() {
    let mut s = groups();
    s.core
        .start_session(session("free", Mode::POMODORO, &["fun"], None), false)
        .unwrap();
    let stop = Some(gate(&[Method::Wait], 10));
    s.core
        .start_session(session("f", Mode::POMODORO, &["chat"], stop), false)
        .unwrap();
    s.minutes(27);

    assert_eq!(s.core.stop_session("free"), Ok(()));
    assert_eq!(s.core.stop_session("f"), Err(Refusal::MethodNotAllowed));
    s.core.request(&f(), false).unwrap();
    s.minutes(10);
    s.core.confirm(&f(), Until::NextPeriod).unwrap();
    assert_eq!(s.core.session_elapsed("f"), None);
    assert_eq!(s.core.session_elapsed("free"), None);
}

#[test]
fn test_t_unit_059_stopping_leaves_profile_locks() {
    let mut s = groups();
    s.profile("p", &["fun"]);
    s.core.lock_now("p", 60, false).unwrap();
    s.core
        .start_session(session("f", Mode::Stopwatch, &["fun"], None), false)
        .unwrap();
    s.core.stop_session("f").unwrap();
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_060_saved_session_starts_again() {
    let mut s = groups();
    let mut saved = session(
        "f",
        Mode::POMODORO,
        &["fun"],
        Some(gate(&[Method::Wait], 5)),
    );
    saved.devices = Devices::This;
    s.core.save_session(saved.clone()).unwrap();
    s.restart(&monday("08:00"));
    assert_eq!(s.core.saved_session("f").unwrap().value, saved);
    s.core.start_session(saved, false).unwrap();
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_061_other_device_only_blocks_nothing_here() {
    let mut s = groups();
    let mut other = session("f", Mode::Stopwatch, &["fun"], None);
    other.devices = Devices::Other;
    s.core.start_session(other, false).unwrap();
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_062_groups_are_frozen_by_a_session_with_a_method() {
    let mut s = groups();
    s.group("fun", &["game", "video"]);
    let stop = Some(gate(&[Method::Wait], 5));
    s.core
        .start_session(session("f", Mode::Stopwatch, &["fun"], None), false)
        .unwrap();
    assert_eq!(s.core.save_group(group("fun", &["game"])), Ok(()));
    s.core
        .start_session(
            session("g", Mode::Timer { minutes: 60 }, &["fun"], stop),
            false,
        )
        .unwrap();
    s.group("fun", &["game", "video"]);
    assert_eq!(
        s.core.save_group(group("fun", &["game"])),
        Err(Refusal::Locked)
    );
}

#[test]
fn test_t_unit_063_sessions_keep_their_real_time() {
    let mut s = groups();
    s.core
        .start_session(
            session("f", Mode::Timer { minutes: 60 }, &["fun"], None),
            false,
        )
        .unwrap();
    s.minutes(10);
    s.clock.utc += 2 * 3600;
    s.tick();
    assert_eq!(s.core.session_elapsed("f"), Some(600));
    s.clock.utc -= 2 * 3600;
    s.restart(&monday("08:10"));
    s.minutes(49);
    assert!(s.blocked("game"));
    s.minutes(1);
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_083_a_session_can_fold_instead_of_closing() {
    let mut s = groups();
    s.open("game");
    let mut folding = session("f", Mode::Timer { minutes: 60 }, &["fun"], None);
    folding.on_open = OnOpen::Fold;
    s.core.start_session(folding, false).unwrap();
    let action = |orders: Vec<Order>| orders.into_iter().map(|o| o.action).next();
    assert_eq!(action(s.tick()), Some(Action::Warn { closes_in: 60 }));
    assert_eq!(action(s.pass(60)), Some(Action::Fold));
    assert_eq!(action(s.pass(60)), Some(Action::Fold));
}

/// Profiles, groups, a saved session, a key, used time and a used emergency unlock.
fn full() -> Sim {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.core.register_key(Method::Code, "printed-secret").unwrap();
    let mut profile = profile("p", &["fun"]);
    daily(&mut profile, "fun", 30);
    profile.unlock.emergency = true;
    profile.unlock.gate = gate(&[Method::Code], 0);
    s.core.save_profile(profile).unwrap();
    s.core
        .save_session(session("f", Mode::POMODORO, &["fun"], None))
        .unwrap();
    s.open("game");
    s.minutes(10);
    s.screen = Screen::default();
    s.tick();
    s.core.lock_now("p", 120, false).unwrap();
    s.core.request(&Target::Profile("p".into()), true).unwrap();
    s.minutes(60);
    s.core
        .confirm(&Target::Profile("p".into()), Until::NextPeriod)
        .unwrap();
    s
}

fn restored(backup: &str) -> Sim {
    let mut s = Sim::at("2027-01-04 10:00");
    s.core.import(backup).unwrap();
    s
}

#[test]
fn test_t_unit_066_backup_holds_everything() {
    let s = full();
    let mut new = restored(&s.core.export());
    assert_eq!(new.core.group("fun"), s.core.group("fun"));
    assert_eq!(new.core.profile("p"), s.core.profile("p"));
    assert_eq!(new.core.saved_session("f"), s.core.saved_session("f"));
    assert_eq!(new.core.time_left("fun"), Some(20 * 60));
    new.core.lock_now("p", 120, false).unwrap();
    assert_eq!(
        new.core.request(&Target::Profile("p".into()), true),
        Err(Refusal::EmergencyAlreadyUsed)
    );
}

#[test]
fn test_t_unit_067_import_keeps_the_newest_of_each_record() {
    let mut s = full();
    let backup = s.core.export();
    s.minutes(5);
    s.group("fun", &["game", "video"]);
    s.core.delete_profile("p").unwrap();
    s.core.import(&backup).unwrap();
    assert!(
        s.core
            .group("fun")
            .unwrap()
            .value
            .apps
            .contains(&app("video"))
    );
    assert!(s.core.profile("p").unwrap().deleted);

    let new = restored(&backup);
    assert!(!new.core.profile("p").unwrap().deleted);
}

#[test]
fn test_t_unit_068_no_import_during_a_lock() {
    let backup = full().core.export();
    let mut s = groups();
    s.profile("p", &["fun"]);
    s.core.lock_now("p", 60, false).unwrap();
    assert_eq!(s.core.import(&backup), Err(Refusal::Locked));

    let mut s = groups();
    let stop = Some(gate(&[Method::Wait], 5));
    s.core
        .start_session(session("f", Mode::Stopwatch, &["fun"], None), false)
        .unwrap();
    assert_eq!(s.core.import(&backup), Ok(()));
    s.core
        .start_session(
            session("g", Mode::Timer { minutes: 60 }, &["fun"], stop),
            false,
        )
        .unwrap();
    assert_eq!(s.core.import(&backup), Err(Refusal::Locked));
}

#[test]
fn test_t_unit_069_bad_files_change_nothing() {
    let good = full().core.export();
    let mut s = groups();
    let before = s.core.save();
    let damaged = &good[..good.len() / 2];
    let newer = good.replacen("\"version\":1", "\"version\":2", 1);
    assert_ne!(newer, good);
    for (file, refusal) in [
        (damaged, Refusal::NotABackup),
        ("{\"hello\":1}", Refusal::NotABackup),
        (&newer, Refusal::NewerBackup),
    ] {
        assert_eq!(s.core.import(file), Err(refusal));
    }
    assert_eq!(s.core.save(), before);
}

#[test]
fn test_t_unit_070_restore_starts_no_lock_or_session() {
    let mut s = groups();
    s.profile("p", &["fun"]);
    s.core.lock_now("p", 600, false).unwrap();
    s.core
        .start_session(session("f", Mode::Stopwatch, &["chat"], None), false)
        .unwrap();
    let new = restored(&s.core.export());
    assert!(!new.blocked("game"));
    assert!(!new.blocked("talk"));
    assert_eq!(new.core.session_elapsed("f"), None);
}

#[test]
fn test_t_unit_071_backup_hides_the_codes() {
    assert!(!full().core.export().contains("printed-secret"));
}

#[test]
fn test_t_unit_072_restored_key_still_unlocks() {
    let mut new = restored(&full().core.export());
    new.core.lock_now("p", 60, false).unwrap();
    let unlock = new.core.present(
        &Target::Profile("p".into()),
        Method::Code,
        "printed-secret",
        Until::NextPeriod,
    );
    assert_eq!(unlock, Ok(()));
}
