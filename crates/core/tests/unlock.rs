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
fn used_up(emergency: bool) -> Sim {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut profile = profile("p", &["fun"]);
    daily(&mut profile, "fun", 1);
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
    s.unlock("p", Choice::Minutes(5));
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
    let mut s = waiting(Confirm::Within);
    s.minutes(9);
    assert_eq!(s.core.confirm(&p()), Err(Refusal::NotYet));
    s.minutes(7);
    assert_eq!(s.core.confirm(&p()), Err(Refusal::TooLate));

    let mut s = waiting(Confirm::Within);
    s.minutes(12);
    assert_eq!(s.core.confirm(&p()), Ok(()));

    let mut s = waiting(Confirm::UntilLockEnds);
    s.minutes(16);
    assert_eq!(s.core.confirm(&p()), Ok(()));

    // The window is the gate's own.
    let mut s = waiting(Confirm::Within);
    let mut longer = s.core.profile("p").unwrap().value.clone();
    longer.unlock.gate.confirm_minutes = 10;
    s.core.delete_profile("p").unwrap_err();
    assert_eq!(s.core.save_profile(longer.clone()), Err(Refusal::Locked));
    s.minutes(61);
    s.core.save_profile(longer).unwrap();
    s.core.lock_now("p", 60, false).unwrap();
    s.core.request(&p(), false).unwrap();
    s.minutes(19);
    assert_eq!(s.core.confirm(&p()), Ok(()));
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

        assert_eq!(s.core.present(&p(), method, "key-123"), Ok(()));
        // Straight to unlockable: blocked until a choice is made.
        assert!(s.core.status("p").unwrap().unlockable);
        assert!(s.blocked("game"));
        assert_eq!(s.core.open("p", Choice::Minutes(5)), Ok(()));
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

    let code = s.core.present(&p(), Method::Code, "wrong");
    assert_eq!(code, Err(Refusal::WrongKey));
    let tag = s.core.present(&p(), Method::Nfc, "tag");
    assert_eq!(tag, Err(Refusal::MethodNotAllowed));
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_019_open_for_some_minutes_then_unlockable_again() {
    let mut s = locked();
    assert_eq!(s.core.open("p", Choice::Minutes(15)), Err(Refusal::Locked));
    s.unlock("p", Choice::Minutes(15));
    assert!(!s.blocked("game"));
    assert_eq!(s.core.open("p", Choice::Off), Err(Refusal::Locked));
    s.minutes(14);
    assert!(!s.blocked("game"));
    s.minutes(1);
    assert!(s.blocked("game"));
    for minutes in [0, 10, 60] {
        let refused = s.core.open("p", Choice::Minutes(minutes));
        assert_eq!(refused, Err(Refusal::MethodNotAllowed));
    }
    // No new wait.
    assert_eq!(s.core.open("p", Choice::Minutes(30)), Ok(()));
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_020_an_emergency_unlock_opens_for_its_time_then_locks_again() {
    let mut s = Sim::at(&monday("09:30"));
    s.group("fun", &["game"]);
    let mut profile = profile("p", &["fun"]);
    profile.weekly = vec![weekly(&[Mon], "09:00", "12:00")];
    profile.unlock.emergency = true;
    profile.unlock.emergency_open = 20;
    s.core.save_profile(profile).unwrap();
    s.core.lock_now("p", 2 * 60, false).unwrap();
    emergency(&mut s, "p");

    assert!(!s.blocked("game"));
    let open = s.core.status("p").unwrap().open;
    assert_eq!(open, Some(Opened::Until(s.clock.utc + 20 * 60)));
    s.minutes(19);
    assert!(!s.blocked("game"));
    s.minutes(1);
    assert!(s.blocked("game"), "locked again");
}

#[test]
fn test_t_unit_021_used_up_time_survives_an_unlock() {
    let mut s = used_up(false);
    s.group("chat", &["talk"]);
    let mut profile = profile("p", &["fun", "chat"]);
    daily(&mut profile, "fun", 1);
    daily(&mut profile, "chat", 60);
    s.core.delete_profile("p").unwrap_err();
    s.core.save_profile(profile).unwrap();
    s.core.lock_now("p", 60, false).unwrap();
    s.unlock("p", Choice::Minutes(15));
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
    assert_eq!(s.core.confirm(&p()), Err(Refusal::NotYet));
    s.minutes(1);
    assert_eq!(s.core.confirm(&p()), Ok(()));
    s.core.lock_now("p", 14 * 24 * 60, true).unwrap();
    s.minutes(6 * 24 * 60);
    assert_eq!(
        s.core.request(&p(), true),
        Err(Refusal::EmergencyAlreadyUsed)
    );
    s.minutes(24 * 60);
    assert_eq!(s.core.request(&p(), true), Ok(()));

    // A shorter wait is the profile's own; no other length than the three.
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut short = profile_of(&["fun"]);
    short.unlock.emergency_wait = 45;
    assert_eq!(
        s.core.save_profile(short.clone()),
        Err(Refusal::MethodNotAllowed)
    );
    short.unlock.emergency_wait = 30;
    s.core.save_profile(short).unwrap();
    s.core.lock_now("p", 8 * 60, false).unwrap();
    s.core.request(&p(), true).unwrap();
    s.minutes(29);
    assert_eq!(s.core.confirm(&p()), Err(Refusal::NotYet));
    s.minutes(1);
    assert_eq!(s.core.confirm(&p()), Ok(()));
}

/// Profile `p` of these groups with the emergency unlock on.
fn profile_of(groups: &[&str]) -> Profile {
    let mut profile = profile("p", groups);
    profile.unlock.emergency = true;
    profile
}

#[test]
fn test_t_unit_023_emergency_opens_used_up_time() {
    let mut s = used_up(true);
    s.core.request(&p(), true).unwrap();
    s.minutes(60);
    s.core.confirm(&p()).unwrap();
    assert!(!s.blocked("game"));
    s.minutes(60);
    assert!(s.blocked("game"), "used up again once the hour is over");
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
    let code = s.core.present(&p(), Method::Code, "key");
    assert_eq!(code, Err(Refusal::MethodNotAllowed));
    s.minutes(59);
    assert!(s.blocked("game"));
    s.minutes(1);
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_044_a_shared_used_group_needs_every_profile() {
    let mut s = used_up(true);
    let mut other = profile("q", &["fun"]);
    other.unlock.emergency = true;
    daily(&mut other, "fun", 1);
    s.core.save_profile(other).unwrap();
    let q = Target::Profile("q".into());
    s.core.request(&p(), true).unwrap();
    s.core.request(&q, true).unwrap();
    s.minutes(60);
    s.core.confirm(&p()).unwrap();
    assert!(s.blocked("game"));
    s.core.confirm(&q).unwrap();
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_095_used_up_time_alone_has_only_the_emergency_way_out() {
    let mut s = used_up(false);
    assert_eq!(s.core.request(&p(), false), Err(Refusal::UsedUp));
    assert!(!s.core.block("game").unwrap().unlockable);
    assert!(s.core.status("p").unwrap().used_up_only);

    let s = used_up(true);
    assert!(s.core.block("game").unwrap().unlockable);

    // A lock now over it can still be waited out: the used-up time stays.
    let mut s = used_up(false);
    s.core.lock_now("p", 60, false).unwrap();
    assert!(!s.core.status("p").unwrap().used_up_only);
    assert!(s.core.block("game").unwrap().unlockable);
    s.unlock("p", Choice::Minutes(15));
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_087_an_apps_used_up_time_follows_the_same_unlock_rules() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut p = profile("p", &["fun"]);
    app_daily(&mut p, "fun", "game", 1);
    p.unlock.emergency = true;
    s.core.save_profile(p).unwrap();
    s.open("game");
    s.minutes(1);
    assert!(s.blocked("game"));
    emergency(&mut s, "p");
    assert!(!s.blocked("game"));
}

/// Asks for the emergency unlock, waits its hour and confirms.
fn emergency(s: &mut Sim, profile: &str) {
    let target = Target::Profile(profile.into());
    s.core.request(&target, true).unwrap();
    s.minutes(60);
    s.core.confirm(&target).unwrap();
}

/// A Schedule profile with an interval, Medium, locked by lock now.
fn rich() -> (Sim, Profile) {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.group("chat", &["talk"]);
    let mut profile = profile("p", &["fun"]);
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
fn test_t_unit_094_a_locked_daily_profile_keeps_its_type_and_days() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut held = profile("p", &["fun"]);
    held.daily_days = vec![Mon];
    daily(&mut held, "fun", 30);
    s.core.save_profile(held.clone()).unwrap();
    s.core.lock_now("p", 60, false).unwrap();

    let mut fewer = held.clone();
    fewer.daily_days = vec![chrono::Weekday::Tue];
    assert_eq!(s.core.save_profile(fewer), Err(Refusal::Locked));
    let mut scheduled = held.clone();
    scheduled.daily_days.clear();
    scheduled.groups = rules(&["fun"]);
    assert_eq!(s.core.save_profile(scheduled), Err(Refusal::Locked));

    held.daily_days.push(chrono::Weekday::Tue);
    assert!(s.core.save_profile(held).is_ok());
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
        &|p| p.unlock.gate.confirm_minutes = 60,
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
    assert_eq!(s.core.present(&p(), Method::Barcode, "old"), Ok(()));
}

#[test]
fn test_t_unit_029_temporary_unlock_still_counts_as_locked() {
    let mut s = locked();
    s.unlock("p", Choice::Minutes(15));
    assert_eq!(s.core.delete_profile("p"), Err(Refusal::Locked));
}

#[test]
fn test_t_unit_030_full_unlock_allows_any_change() {
    let mut s = locked();
    s.unlock("p", Choice::Off);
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
    let stopped = s.core.present(&target, Method::Barcode, "old");
    assert_eq!(stopped, Ok(()));
    assert_eq!(s.core.register_key(Method::Barcode, "new"), Ok(()));
}

#[test]
fn test_t_unit_120_a_given_up_wait_keeps_the_lock_and_starts_over() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut profile = profile("p", &["fun"]);
    profile.unlock.gate = gate(&[Method::Wait], 10);
    profile.unlock.emergency = true;
    s.core.save_profile(profile).unwrap();
    s.core.lock_now("p", 8 * 60, false).unwrap();

    // A wait running, then one over.
    for passed in [3, 11] {
        s.core.request(&p(), false).unwrap();
        s.minutes(passed);
        s.core.withdraw(&p());
        assert_eq!(s.core.confirm(&p()), Err(Refusal::NotYet));
        assert!(s.core.wait(&p()).is_none() && s.blocked("game"));
    }
    s.core.request(&p(), false).unwrap();
    s.minutes(9);
    assert_eq!(s.core.confirm(&p()), Err(Refusal::NotYet), "in full again");

    // Given up, the emergency unlock is not used.
    s.core.request(&p(), true).unwrap();
    s.minutes(61);
    s.core.withdraw(&p());
    assert_eq!(s.core.request(&p(), true), Ok(()));
}
