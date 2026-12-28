//! S-CORE-003 (unlocking) and S-CORE-004 (changes while locked).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use afe_lock_core::*;
use chrono::Weekday::Mon;
use common::*;

fn locked() -> Sim {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.profile("p", &["fun"]);
    s.core.lock_now("p", 8 * 60, false).unwrap();
    s
}

fn p() -> Target {
    Target::Profile("p".into())
}

/// Group `fun` with 1 minute a day, already used, in profile `p`.
fn used_up(used_time_final: bool, emergency: bool) -> Sim {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut profile = profile("p", &["fun"]);
    daily(&mut profile, "fun", 1);
    profile.unlock.used_time_final = used_time_final;
    profile.unlock.emergency = emergency;
    s.core.save_profile(profile).unwrap();
    s.open("game");
    s.minutes(1);
    s.screen = Screen::default();
    s.tick();
    assert!(s.blocked("game"));
    s
}

#[test]
fn test_t_unit_015_unlock_opens_that_profile_only() {
    let mut s = locked();
    s.group("chat", &["talk"]);
    s.profile("q", &["chat"]);
    s.core.lock_now("q", 60, false).unwrap();
    s.unlock("p", Until::NextPeriod);
    assert!(!s.blocked("game"));
    assert!(s.blocked("talk"));
}

#[test]
fn test_t_unit_016_wait_then_confirm_in_time() {
    let waiting = |confirm| {
        let mut s = Sim::at(&monday("08:00"));
        s.group("fun", &["game"]);
        let mut profile = profile("p", &["fun"]);
        profile.unlock.gate = gate(&[Method::Wait], 10);
        profile.unlock.gate.confirm = confirm;
        s.core.save_profile(profile).unwrap();
        s.core.lock_now("p", 60, false).unwrap();
        s.core.request(&p(), false).unwrap();
        s
    };
    let mut s = waiting(Confirm::WithinFiveMinutes);
    s.minutes(9);
    assert_eq!(
        s.core.confirm(&p(), Until::NextPeriod),
        Err(Refusal::NotYet)
    );
    s.minutes(7);
    assert_eq!(
        s.core.confirm(&p(), Until::NextPeriod),
        Err(Refusal::TooLate)
    );

    let mut s = waiting(Confirm::WithinFiveMinutes);
    s.minutes(12);
    assert_eq!(s.core.confirm(&p(), Until::NextPeriod), Ok(()));

    let mut s = waiting(Confirm::UntilLockEnds);
    s.minutes(16);
    assert_eq!(s.core.confirm(&p(), Until::NextPeriod), Ok(()));
}

#[test]
fn test_t_unit_017_each_registered_object_unlocks() {
    for method in [Method::Code, Method::Barcode, Method::Nfc] {
        let mut s = Sim::at(&monday("08:00"));
        s.group("fun", &["game"]);
        s.core.register_key(method, "key-123").unwrap();
        let mut profile = profile("p", &["fun"]);
        profile.unlock.gate = gate(&[method], 0);
        s.core.save_profile(profile).unwrap();
        s.core.lock_now("p", 60, false).unwrap();

        assert_eq!(
            s.core.present(&p(), method, "key-123", Until::NextPeriod),
            Ok(())
        );
        assert!(!s.blocked("game"));
    }
}

#[test]
fn test_t_unit_018_wrong_key_or_disabled_method_is_refused() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.core.register_key(Method::Code, "right").unwrap();
    s.core.register_key(Method::Nfc, "tag").unwrap();
    let mut profile = profile("p", &["fun"]);
    profile.unlock.gate = gate(&[Method::Code], 0);
    s.core.save_profile(profile).unwrap();
    s.core.lock_now("p", 60, false).unwrap();

    let code = s
        .core
        .present(&p(), Method::Code, "wrong", Until::NextPeriod);
    assert_eq!(code, Err(Refusal::WrongKey));
    let tag = s.core.present(&p(), Method::Nfc, "tag", Until::NextPeriod);
    assert_eq!(tag, Err(Refusal::MethodNotAllowed));
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_019_unlock_for_some_minutes_then_relock() {
    let mut s = locked();
    s.unlock("p", Until::Minutes);
    assert!(!s.blocked("game"));
    s.minutes(14);
    assert!(!s.blocked("game"));
    s.minutes(1);
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_020_until_next_period_depends_on_the_lock() {
    let mut s = Sim::at(&monday("09:30"));
    s.group("fun", &["game"]);
    let mut profile = profile("p", &["fun"]);
    daily(&mut profile, "fun", 1);
    profile.weekly = vec![
        weekly(&[Mon], "09:00", "12:00"),
        weekly(&[Mon], "14:00", "15:00"),
    ];
    s.core.save_profile(profile).unwrap();
    s.open("game");
    s.minutes(1);
    s.screen = Screen::default();
    s.core.lock_now("p", 60, false).unwrap();
    s.unlock("p", Until::NextPeriod);

    assert!(!s.blocked("game"));
    s.minutes(4 * 60);
    assert!(!s.blocked("game"), "used-up time stays open until midnight");
    s.minutes(30);
    assert!(s.blocked("game"), "the next interval locks again");
}

#[test]
fn test_t_unit_021_final_used_time_survives_an_unlock() {
    let mut s = used_up(true, false);
    s.group("chat", &["talk"]);
    let mut profile = profile("p", &["fun", "chat"]);
    daily(&mut profile, "fun", 1);
    profile.unlock.used_time_final = true;
    s.core.delete_profile("p").unwrap_err();
    s.core.save_profile(profile).unwrap();
    s.core.lock_now("p", 60, false).unwrap();
    s.unlock("p", Until::NextPeriod);
    assert!(s.blocked("game"));
    assert!(!s.blocked("talk"));
}

#[test]
fn test_t_unit_022_emergency_waits_an_hour_once_a_week() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut profile = profile("p", &["fun"]);
    profile.unlock.emergency = true;
    s.core.save_profile(profile).unwrap();
    s.core.lock_now("p", 14 * 24 * 60, true).unwrap();

    s.core.request(&p(), true).unwrap();
    s.minutes(59);
    assert_eq!(s.core.confirm(&p(), Until::Minutes), Err(Refusal::NotYet));
    s.minutes(1);
    assert_eq!(s.core.confirm(&p(), Until::Minutes), Ok(()));
    s.minutes(6 * 24 * 60);
    assert_eq!(
        s.core.request(&p(), true),
        Err(Refusal::EmergencyAlreadyUsed)
    );
    s.minutes(24 * 60);
    assert_eq!(s.core.request(&p(), true), Ok(()));
}

#[test]
fn test_t_unit_023_emergency_opens_final_used_time() {
    let mut s = used_up(true, true);
    s.core.request(&p(), true).unwrap();
    s.minutes(60);
    s.core.confirm(&p(), Until::NextPeriod).unwrap();
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_024_no_method_and_no_emergency_means_waiting() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.core.register_key(Method::Code, "key").unwrap();
    let mut profile = profile("p", &["fun"]);
    profile.unlock.gate = gate(&[], 0);
    s.core.save_profile(profile).unwrap();
    s.core.lock_now("p", 60, false).unwrap();

    assert_eq!(s.core.request(&p(), false), Err(Refusal::MethodNotAllowed));
    assert_eq!(s.core.request(&p(), true), Err(Refusal::MethodNotAllowed));
    let code = s.core.present(&p(), Method::Code, "key", Until::Minutes);
    assert_eq!(code, Err(Refusal::MethodNotAllowed));
    s.minutes(59);
    assert!(s.blocked("game"));
    s.minutes(1);
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_044_a_shared_used_group_needs_every_profile() {
    let mut s = used_up(false, false);
    s.profile("q", &["fun"]);
    s.limit("q", "fun", 1);
    s.unlock("p", Until::NextPeriod);
    assert!(s.blocked("game"));
    s.unlock("q", Until::NextPeriod);
    assert!(!s.blocked("game"));

    let mut s = used_up(false, false);
    let mut other = profile("q", &["fun"]);
    other.unlock.used_time_final = true;
    daily(&mut other, "fun", 1);
    s.core.save_profile(other).unwrap();
    s.unlock("p", Until::NextPeriod);
    s.unlock("q", Until::NextPeriod);
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_087_an_apps_used_up_time_follows_the_same_unlock_rules() {
    for used_time_final in [false, true] {
        let mut s = Sim::at(&monday("08:00"));
        s.group("fun", &["game"]);
        let mut p = profile("p", &["fun"]);
        app_daily(&mut p, "fun", "game", 1);
        p.unlock.used_time_final = used_time_final;
        s.core.save_profile(p).unwrap();
        s.open("game");
        s.minutes(1);
        assert!(s.blocked("game"));
        s.unlock("p", Until::NextPeriod);
        assert_eq!(s.blocked("game"), used_time_final);
    }
}

/// A profile with an interval, a group with a daily time, Medium, locked by lock now.
fn rich() -> (Sim, Profile) {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.group("chat", &["talk"]);
    let mut profile = profile("p", &["fun"]);
    daily(&mut profile, "fun", 30);
    profile.weekly = vec![weekly(&[Mon], "09:00", "12:00")];
    s.core.save_profile(profile.clone()).unwrap();
    s.core.lock_now("p", 60, false).unwrap();
    (s, profile)
}

#[test]
fn test_t_unit_025_stricter_changes_apply_while_locked() {
    let (mut s, mut profile) = rich();
    profile.groups.insert("chat".into(), Rule::default());
    profile.weekly[0].to = time("13:00");
    profile.weekly.push(weekly(&[Mon], "20:00", "21:00"));
    profile.strength = Strength::Hard;
    assert!(s.core.save_profile(profile).is_ok());
    assert!(s.blocked("talk"));
    assert_eq!(s.core.save_group(group("fun", &["game", "video"])), Ok(()));
    assert!(s.blocked("video"));
    assert_eq!(s.core.lock_now("p", 90, false), Ok(()));
}

#[test]
fn test_t_unit_026_looser_changes_are_refused_while_locked() {
    let (mut s, profile) = rich();
    let mut hard = profile.clone();
    hard.strength = Strength::Hard;
    s.core.save_profile(hard.clone()).unwrap();

    let change = |edit: &dyn Fn(&mut Profile)| {
        let mut changed = hard.clone();
        edit(&mut changed);
        changed
    };
    for looser in [
        change(&|p| p.weekly.clear()),
        change(&|p| p.weekly[0].to = time("11:00")),
        change(&|p| p.strength = Strength::Medium),
        change(&|p| p.groups = rules(&["chat"])),
    ] {
        assert_eq!(s.core.save_profile(looser), Err(Refusal::Locked));
    }
    assert_eq!(s.core.delete_profile("p"), Err(Refusal::Locked));
    assert_eq!(
        s.core.save_group(group("fun", &["other"])),
        Err(Refusal::Locked)
    );
    assert_eq!(s.core.lock_now("p", 30, false), Err(Refusal::Locked));
    assert_eq!(s.core.profile("p").unwrap().value, hard);
}

#[test]
fn test_t_unit_027_unlock_settings_are_frozen_while_locked() {
    let (mut s, profile) = rich();
    let edits: [&dyn Fn(&mut Profile); 4] = [
        &|p| p.unlock.gate.wait_minutes = 0,
        &|p| p.unlock.gate.methods.clear(),
        &|p| p.unlock.minutes = 60,
        &|p| p.unlock.emergency = true,
    ];
    for edit in edits {
        let mut changed = profile.clone();
        edit(&mut changed);
        assert_eq!(s.core.save_profile(changed), Err(Refusal::Locked));
    }
}

#[test]
fn test_t_unit_028_keys_cannot_change_during_a_lock() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.core.register_key(Method::Barcode, "old").unwrap();
    let mut profile = profile("p", &["fun"]);
    profile.unlock.gate = gate(&[Method::Barcode], 0);
    s.core.save_profile(profile).unwrap();
    s.core.lock_now("p", 60, false).unwrap();

    assert_eq!(
        s.core.register_key(Method::Barcode, "new"),
        Err(Refusal::Locked)
    );
    assert_eq!(s.core.remove_key(Method::Barcode), Err(Refusal::Locked));
    assert_eq!(
        s.core
            .present(&p(), Method::Barcode, "old", Until::NextPeriod),
        Ok(())
    );
}

#[test]
fn test_t_unit_029_temporary_unlock_still_counts_as_locked() {
    let mut s = locked();
    s.unlock("p", Until::Minutes);
    assert_eq!(s.core.delete_profile("p"), Err(Refusal::Locked));
}

#[test]
fn test_t_unit_030_full_unlock_allows_any_change() {
    let mut s = locked();
    s.unlock("p", Until::NextPeriod);
    s.group("chat", &["talk"]);
    assert!(s.core.save_profile(profile("p", &["chat"])).is_ok());
    assert_eq!(s.core.delete_profile("p"), Ok(()));
}

#[test]
fn test_t_unit_045_a_shared_group_is_frozen_by_a_locked_profile() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game", "video"]);
    s.profile("p", &["fun"]);
    s.profile("idle", &["fun"]);
    s.core.lock_now("p", 60, false).unwrap();
    assert_eq!(
        s.core.save_group(group("fun", &["game"])),
        Err(Refusal::Locked)
    );
}

#[test]
fn test_t_unit_073_keys_cannot_change_during_a_guarded_session() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.core.register_key(Method::Barcode, "old").unwrap();
    let stop = Some(gate(&[Method::Barcode], 0));
    let timer = session("f", Mode::Timer { minutes: 60 }, &["fun"], stop);
    s.core.start_session(timer, false).unwrap();

    let replaced = s.core.register_key(Method::Barcode, "new");
    assert_eq!(replaced, Err(Refusal::Locked));
    assert_eq!(s.core.remove_key(Method::Barcode), Err(Refusal::Locked));
    let target = Target::Session("f".into());
    let stopped = s
        .core
        .present(&target, Method::Barcode, "old", Until::NextPeriod);
    assert_eq!(stopped, Ok(()));
    assert_eq!(s.core.register_key(Method::Barcode, "new"), Ok(()));
}
