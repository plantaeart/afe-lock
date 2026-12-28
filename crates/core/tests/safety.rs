//! S-SAFE-001 (nothing stays locked for ever) and S-SAFE-002 (restarts and clock changes).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use afe_lock_core::*;
use chrono::Weekday::{Fri, Mon, Sat, Sun, Thu, Tue, Wed};
use common::*;

fn locked(minutes: u32) -> Sim {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.profile("p", &["fun"]);
    s.core.lock_now("p", minutes, false).unwrap();
    s
}

#[test]
fn test_t_unit_031_protected_apps_always_open() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &[DIALER, "afe-lock", "game"]);
    s.profile("p", &["fun"]);
    s.core.lock_now("p", 60, false).unwrap();
    assert!(s.blocked("game"));
    assert!(!s.blocked(DIALER));
    assert!(!s.blocked("afe-lock"));
    assert!(s.open(DIALER).is_empty());
}

#[test]
fn test_t_unit_032_profiles_together_leave_a_free_hour() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut weekdays = profile("a", &["fun"]);
    // Two halves make the whole day.
    weekdays.weekly = vec![
        weekly(&[Mon, Tue, Wed, Thu, Fri], "00:00", "12:00"),
        weekly(&[Mon, Tue, Wed, Thu, Fri], "12:00", "00:00"),
    ];
    s.core.save_profile(weekdays).unwrap();
    let mut weekend = profile("b", &["fun"]);
    weekend.weekly = vec![
        weekly(&[Sat, Sun], "00:00", "12:00"),
        weekly(&[Sat, Sun], "12:00", "00:00"),
    ];
    assert_eq!(
        s.core.save_profile(weekend.clone()),
        Err(Refusal::NoFreeHour)
    );
    assert!(s.core.profile("b").is_none());

    weekend.weekly[1].to = time("23:00");
    assert!(s.core.save_profile(weekend).is_ok());
}

#[test]
fn test_t_unit_033_lock_now_needs_a_duration() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.profile("p", &["fun"]);
    assert_eq!(s.core.lock_now("p", 0, false), Err(Refusal::NoDuration));
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_034_daily_time_is_from_a_minute_to_a_day() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    for minutes in [0, 25 * 60] {
        let mut group = profile("p", &["fun"]);
        daily(&mut group, "fun", minutes);
        let mut own = profile("p", &["fun"]);
        app_daily(&mut own, "fun", "game", minutes);
        for refused in [group, own] {
            let refused = s.core.save_profile(refused);
            assert_eq!(refused, Err(Refusal::DailyTimeOutOfRange));
        }
    }
    let mut whole = profile("p", &["fun"]);
    daily(&mut whole, "fun", 24 * 60);
    assert!(s.core.save_profile(whole).is_ok());
}

#[test]
fn test_t_unit_035_physical_methods_warn() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    assert_eq!(s.core.save_profile(profile("p", &["fun"])), Ok(vec![]));
    let mut physical = profile("p", &["fun"]);
    physical.unlock.gate = gate(&[Method::Barcode], 0);
    assert_eq!(
        s.core.save_profile(physical),
        Ok(vec![Warning::LosingTheObjectCanStopUnlocking])
    );
}

#[test]
fn test_t_unit_036_free_time_is_the_later_end() {
    let mut s = locked(60);
    s.profile("q", &["fun"]);
    s.core.lock_now("q", 120, false).unwrap();
    assert_eq!(
        s.core.block("game").unwrap().free_at,
        Some(s.clock.utc + 120 * 60)
    );
}

#[test]
fn test_t_unit_053_more_than_a_day_needs_confirmation() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.profile("p", &["fun"]);
    let long = 25 * 60;
    assert_eq!(
        s.core.lock_now("p", long, false),
        Err(Refusal::NeedsConfirmation)
    );
    let timer = session("f", Mode::Timer { minutes: long }, &["fun"], None);
    assert_eq!(
        s.core.start_session(timer.clone(), false),
        Err(Refusal::NeedsConfirmation)
    );
    assert!(!s.blocked("game"));
    assert_eq!(s.core.start_session(timer, true), Ok(()));
    assert_eq!(s.core.lock_now("p", long, true), Ok(()));
}

#[test]
fn test_t_unit_054_one_off_interval_must_end_after_it_starts() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut backwards = profile("p", &["fun"]);
    backwards.dated = vec![Dated {
        from: date("2027-01-10 18:00"),
        to: date("2027-01-03 09:00"),
    }];
    assert_eq!(
        s.core.save_profile(backwards),
        Err(Refusal::IntervalHasNoEnd)
    );
}

#[test]
fn test_t_unit_037_restart_keeps_everything() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut both = profile("p", &["fun"]);
    daily(&mut both, "fun", 30);
    both.unlock.emergency = true;
    both.unlock.gate = gate(&[Method::Wait], 10);
    s.core.save_profile(both).unwrap();
    s.open("game");
    s.minutes(10);
    s.screen = Screen::default();
    s.tick();
    s.core.lock_now("p", 600, false).unwrap();
    let target = Target::Profile("p".into());
    s.core.request(&target, true).unwrap();
    s.minutes(60);
    s.core.confirm(&target, Until::Minutes).unwrap();
    s.minutes(15);
    s.core.request(&target, false).unwrap();

    s.restart(&monday("09:25"));
    assert!(s.blocked("game"));
    assert_eq!(s.core.time_left("fun"), Some(20 * 60));
    assert_eq!(
        s.core.request(&target, true),
        Err(Refusal::EmergencyAlreadyUsed)
    );
    s.minutes(10);
    assert_eq!(s.core.confirm(&target, Until::NextPeriod), Ok(()));
}

#[test]
fn test_t_unit_038_setting_the_clock_forward_shortens_nothing() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut waiting = profile("p", &["fun"]);
    waiting.unlock.gate = gate(&[Method::Wait], 10);
    s.core.save_profile(waiting).unwrap();
    s.core.lock_now("p", 60, false).unwrap();
    let target = Target::Profile("p".into());
    s.core.request(&target, false).unwrap();

    s.clock.utc += 2 * 3600;
    s.tick();
    assert!(s.blocked("game"));
    assert_eq!(
        s.core.confirm(&target, Until::NextPeriod),
        Err(Refusal::NotYet)
    );
    s.minutes(59);
    assert!(s.blocked("game"));
    s.minutes(1);
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_039_an_earlier_clock_after_restart_is_not_believed() {
    let mut s = Sim::at(&monday("15:00"));
    s.group("fun", &["game"]);
    let mut afternoon = profile("p", &["fun"]);
    afternoon.weekly = vec![weekly(&[Mon], "14:00", "16:00")];
    s.core.save_profile(afternoon).unwrap();
    s.restart(&monday("09:00"));
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_040_daily_time_resets_once_per_date() {
    let mut s = Sim::at(&monday("23:00"));
    s.group("fun", &["game"]);
    s.profile("p", &["fun"]);
    s.limit("p", "fun", 1);
    s.minutes(2 * 60);
    s.open("game");
    s.minutes(1);
    assert!(s.blocked("game"));

    // The time zone moves back to Monday evening, then midnight comes again.
    s.screen = Screen::default();
    s.clock.offset = -2 * 3600;
    s.tick();
    assert!(s.blocked("game"));
    s.minutes(2 * 60);
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_041_a_running_lock_keeps_its_end_across_time_zones() {
    let mut s = Sim::at(&monday("11:00"));
    s.group("fun", &["game"]);
    let mut morning = profile("p", &["fun"]);
    morning.weekly = vec![weekly(&[Mon], "09:00", "12:00")];
    s.core.save_profile(morning).unwrap();
    s.tick();
    s.clock.offset = 3 * 3600;
    s.tick();
    assert!(s.blocked("game"));
    s.minutes(59);
    assert!(s.blocked("game"));
    s.minutes(1);
    assert!(!s.blocked("game"));
}

#[test]
fn a_network_set_clock_is_followed_but_lock_now_keeps_its_length() {
    let mut s = locked(60);
    let mut evening = profile("q", &["fun"]);
    evening.weekly = vec![weekly(&[Mon], "20:00", "21:00")];
    s.core.save_profile(evening).unwrap();

    s.clock.synced = true;
    s.clock.utc += 12 * 3600;
    s.tick();
    assert!(s.blocked("game"));
    assert_eq!(
        s.core.block("game").unwrap().free_at,
        Some(date(&monday("21:00")).and_utc().timestamp())
    );
}
