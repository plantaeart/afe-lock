//! S-CORE-001 (profiles and groups) and S-CORE-002 (when apps are locked).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use afe_lock_core::*;
use chrono::Weekday::Mon;
use common::*;

/// One game in group `fun`, in profile `p`.
fn one_profile(at: &str) -> Sim {
    let mut s = Sim::at(at);
    s.group("fun", &["game"], None);
    s.profile("p", &["fun"]);
    s
}

fn interval(s: &mut Sim, from: &str, to: &str) {
    let mut p = profile("p", &["fun"]);
    p.weekly = vec![weekly(&[Mon], from, to)];
    s.core.save_profile(p).unwrap();
}

#[test]
fn test_t_unit_001_saved_profile_reads_back() {
    let mut s = Sim::at(&monday("08:00"));
    let mut a = group("a", &["game"], Some(30));
    a.apps.insert(phone_app("social"));
    s.core.save_group(a.clone()).unwrap();
    s.group("b", &["chat"], None);
    let mut p = profile("p", &["a", "b"]);
    p.message = Some("read a book".into());
    p.strength = Strength::Hard;
    s.core.save_profile(p.clone()).unwrap();

    s.restart(&monday("08:00"));
    assert_eq!(s.core.profile("p").unwrap().value, p);
    assert_eq!(s.core.group("a").unwrap().value, a);
}

#[test]
fn test_t_unit_002_empty_profile_or_group_is_refused() {
    let mut s = Sim::at(&monday("08:00"));
    assert_eq!(
        s.core.save_profile(profile("p", &[])),
        Err(Refusal::NoGroup)
    );
    assert_eq!(
        s.core.save_group(group("g", &[], None)),
        Err(Refusal::NoApp)
    );
    assert!(s.core.profile("p").is_none());
    assert!(s.core.group("g").is_none());
}

#[test]
fn test_t_unit_003_one_locked_profile_is_enough_to_block() {
    let mut s = one_profile(&monday("08:00"));
    s.profile("other", &["fun"]);
    assert!(!s.blocked("game"));
    s.core.lock_now("p", 30, false).unwrap();
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_004_only_this_platforms_apps_are_blocked() {
    let mut s = Sim::at(&monday("08:00"));
    let mut g = group("fun", &["game"], None);
    g.apps.insert(phone_app("social"));
    s.core.save_group(g).unwrap();
    s.profile("p", &["fun"]);
    s.core.lock_now("p", 30, false).unwrap();

    assert!(s.blocked("game"));
    assert!(!s.blocked("social"));
    assert!(
        s.core
            .group("fun")
            .unwrap()
            .value
            .apps
            .contains(&phone_app("social"))
    );
}

#[test]
fn test_t_unit_005_deletion_leaves_a_marked_record() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("g", &["game"], None);
    let before = s.core.group("g").unwrap().changed;
    s.minutes(5);
    s.core.delete_group("g").unwrap();

    let record = s.core.group("g").unwrap();
    assert!(record.deleted);
    assert_eq!(record.value.id, "g");
    assert_eq!(record.changed, before + 300);
}

#[test]
fn test_t_unit_042_a_group_alone_blocks_nothing_and_has_one_time() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"], Some(1));
    s.open("game");
    s.minutes(2);
    assert!(!s.blocked("game"));

    s.profile("a", &["fun"]);
    s.profile("b", &["fun"]);
    assert!(s.blocked("game"));
    assert_eq!(s.core.time_left("fun"), Some(0));
}

#[test]
fn test_t_unit_043_a_group_in_use_cannot_be_deleted() {
    let mut s = one_profile(&monday("08:00"));
    assert_eq!(s.core.delete_group("fun"), Err(Refusal::GroupInUse));
    assert!(!s.core.group("fun").unwrap().deleted);
    assert!(s.core.profile("p").unwrap().value.groups.contains("fun"));
}

#[test]
fn test_t_unit_064_block_carries_the_profile_message() {
    let mut s = one_profile(&monday("08:00"));
    s.core.lock_now("p", 30, false).unwrap();
    assert!(s.core.block("game").unwrap().messages.is_empty());

    let mut p = profile("p", &["fun"]);
    p.message = Some("read a book".into());
    s.core.save_profile(p).unwrap();
    assert_eq!(s.core.block("game").unwrap().messages, ["read a book"]);
}

#[test]
fn test_t_unit_006_interval_blocks_between_its_times() {
    let mut s = one_profile(&monday("08:00"));
    interval(&mut s, "09:00", "12:00");
    assert!(!s.blocked("game"));
    s.minutes(120);
    assert!(s.blocked("game"));
    s.minutes(119);
    assert!(s.blocked("game"));
    s.minutes(1);
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_007_interval_runs_into_the_next_day() {
    let mut s = one_profile(&monday("20:00"));
    interval(&mut s, "22:00", "07:00");
    s.minutes(10 * 60);
    assert!(s.blocked("game"));
    s.minutes(60);
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_052_one_off_interval_covers_its_dates() {
    let mut s = one_profile("2027-01-02 12:00");
    let mut p = profile("p", &["fun"]);
    p.dated = vec![Dated {
        from: date("2027-01-03 09:00"),
        to: date("2027-01-10 18:00"),
    }];
    s.core.save_profile(p).unwrap();
    s.minutes(3 * 24 * 60);
    assert!(s.blocked("game"));
    s.minutes(6 * 24 * 60);
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_008_lock_now_lasts_its_duration() {
    let mut s = one_profile(&monday("08:00"));
    s.core.lock_now("p", 30, false).unwrap();
    s.minutes(29);
    assert!(s.blocked("game"));
    s.minutes(1);
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_009_daily_time_counts_front_use_of_every_device() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"], Some(30));
    s.profile("p", &["fun"]);
    s.core
        .add_usage("fun", "phone", date(&monday("00:00")).date(), 20 * 60);
    s.open("game");
    s.minutes(5);
    assert_eq!(s.core.time_left("fun"), Some(5 * 60));

    s.screen.locked = true;
    s.tick();
    s.minutes(10);
    s.screen.locked = false;
    s.screen.front.clear();
    s.tick();
    s.minutes(10);
    assert_eq!(s.core.time_left("fun"), Some(5 * 60));
}

#[test]
fn test_t_unit_010_used_up_group_blocks_until_midnight() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"], Some(1));
    s.group("chat", &["talk"], Some(60));
    s.profile("p", &["fun", "chat"]);
    s.open("game");
    s.minutes(1);

    assert!(s.blocked("game"));
    assert!(!s.blocked("talk"));
    let midnight = date("2027-01-05 00:00").and_utc().timestamp();
    assert_eq!(s.core.block("game").unwrap().free_at, Some(midnight));
    s.screen = Screen::default();
    s.minutes(16 * 60);
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_011_the_last_lock_to_end_wins() {
    let mut s = one_profile(&monday("11:00"));
    interval(&mut s, "09:00", "12:00");
    s.core.lock_now("p", 120, false).unwrap();
    s.minutes(90);
    assert!(s.blocked("game"));
}

fn action(orders: &[Order]) -> Option<&Action> {
    orders.iter().find(|o| o.app == "game").map(|o| &o.action)
}

#[test]
fn test_t_unit_012_open_app_is_warned_then_asked_then_forced() {
    let mut s = one_profile(&monday("08:00"));
    assert_eq!(action(&s.open("game")), None);
    s.core.lock_now("p", 30, false).unwrap();

    assert_eq!(action(&s.tick()), Some(&Action::Warn { closes_in: 60 }));
    assert_eq!(action(&s.pass(59)), Some(&Action::Warn { closes_in: 1 }));
    assert_eq!(action(&s.pass(1)), Some(&Action::AskClose));
    assert_eq!(action(&s.pass(9)), Some(&Action::AskClose));
    assert_eq!(action(&s.pass(1)), Some(&Action::ForceClose));
}

/// Saves group `fun` again with its own way of handling an open app.
fn handling(s: &mut Sim, id: &str, on_open: OnOpen, warning_minutes: u32) {
    let mut g = group(id, &["game"], None);
    g.on_open = on_open;
    g.warning_minutes = warning_minutes;
    s.core.save_group(g).unwrap();
}

#[test]
fn test_t_unit_013_a_fold_group_is_folded_never_closed() {
    let mut s = one_profile(&monday("08:00"));
    handling(&mut s, "fun", OnOpen::Fold, 1);
    s.open("game");
    s.core.lock_now("p", 30, false).unwrap();
    assert_eq!(action(&s.tick()), Some(&Action::Warn { closes_in: 60 }));
    assert_eq!(action(&s.pass(60)), Some(&Action::Fold));
    assert_eq!(action(&s.pass(120)), Some(&Action::Fold));
    s.screen = Screen::default();
    s.tick();
    assert_eq!(action(&s.open("game")), Some(&Action::Fold));
}

#[test]
fn test_t_unit_014_warning_comes_before_a_scheduled_lock() {
    let mut s = one_profile(&monday("08:00"));
    interval(&mut s, "09:00", "12:00");
    s.open("game");
    assert_eq!(action(&s.minutes(58)), None);
    assert_eq!(action(&s.minutes(1)), Some(&Action::Warn { closes_in: 60 }));
    assert!(!s.blocked("game"));
    assert_eq!(action(&s.minutes(1)), Some(&Action::AskClose));
    assert_eq!(action(&s.pass(10)), Some(&Action::ForceClose));
}

#[test]
fn test_t_unit_074_a_group_closes_after_a_minute_unless_told_otherwise() {
    let new = Group::default();
    assert_eq!((new.on_open, new.warning_minutes), (OnOpen::Close, 1));
    let mut s = one_profile(&monday("08:00"));
    handling(&mut s, "fun", OnOpen::Fold, 5);
    let saved = &s.core.group("fun").unwrap().value;
    assert_eq!((saved.on_open, saved.warning_minutes), (OnOpen::Fold, 5));
}

#[test]
fn test_t_unit_075_a_longer_warning_starts_earlier() {
    let mut s = one_profile(&monday("08:00"));
    handling(&mut s, "fun", OnOpen::Close, 5);
    interval(&mut s, "09:00", "12:00");
    s.open("game");
    assert_eq!(action(&s.minutes(54)), None);
    assert_eq!(
        action(&s.minutes(1)),
        Some(&Action::Warn { closes_in: 300 })
    );
}

#[test]
fn test_t_unit_076_an_app_opened_during_a_lock_is_dealt_with_at_once() {
    for (choice, expected) in [
        (OnOpen::Close, Action::AskClose),
        (OnOpen::Fold, Action::Fold),
    ] {
        let mut s = one_profile(&monday("08:00"));
        handling(&mut s, "fun", choice, 5);
        s.core.lock_now("p", 30, false).unwrap();
        assert_eq!(action(&s.open("game")), Some(&expected));
    }
}

#[test]
fn test_t_unit_077_close_beats_fold_with_the_shortest_warning() {
    let mut s = one_profile(&monday("08:00"));
    handling(&mut s, "fun", OnOpen::Fold, 5);
    handling(&mut s, "work", OnOpen::Close, 1);
    s.profile("q", &["work"]);
    s.open("game");
    s.core.lock_now("p", 30, false).unwrap();
    s.core.lock_now("q", 30, false).unwrap();
    assert_eq!(action(&s.tick()), Some(&Action::Warn { closes_in: 60 }));
    assert_eq!(action(&s.pass(60)), Some(&Action::AskClose));
}

#[test]
fn test_t_unit_078_a_warning_is_at_most_10_minutes() {
    let mut s = Sim::at(&monday("08:00"));
    let mut g = group("fun", &["game"], None);
    g.warning_minutes = 11;
    assert_eq!(s.core.save_group(g.clone()), Err(Refusal::WarningTooLong));
    g.warning_minutes = 10;
    assert_eq!(s.core.save_group(g), Ok(()));
}

#[test]
fn test_t_unit_079_no_warning_closes_at_once() {
    let mut s = one_profile(&monday("08:00"));
    handling(&mut s, "fun", OnOpen::Close, 0);
    s.open("game");
    s.core.lock_now("p", 30, false).unwrap();
    assert_eq!(action(&s.tick()), Some(&Action::AskClose));
    assert_eq!(action(&s.pass(10)), Some(&Action::ForceClose));
}

#[test]
fn test_t_unit_080_a_locked_group_only_gets_stricter() {
    let mut s = one_profile(&monday("08:00"));
    s.core.lock_now("p", 30, false).unwrap();
    for (choice, warning) in [(OnOpen::Fold, 1), (OnOpen::Close, 2)] {
        let mut g = group("fun", &["game"], None);
        (g.on_open, g.warning_minutes) = (choice, warning);
        assert_eq!(s.core.save_group(g), Err(Refusal::Locked));
    }
    handling(&mut s, "fun", OnOpen::Close, 0);
}
