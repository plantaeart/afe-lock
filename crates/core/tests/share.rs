//! S-SYNC-002: what two paired devices give each other.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use afe_lock_core::*;
use common::*;

/// One device's side of an exchange, through text as on the network.
fn told(from: &Sim, name: &str) -> Bundle {
    let text = serde_json::to_string(&from.core.share(name)).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Both ways; whether each took all it was given.
fn exchange(a: &mut Sim, b: &mut Sim) -> (bool, bool) {
    merge(a, b, false)
}

fn merge(a: &mut Sim, b: &mut Sim, first: bool) -> (bool, bool) {
    let (from_a, from_b) = (told(a, "a"), told(b, "b"));
    (
        a.core.receive("a", "b", &from_b, first),
        b.core.receive("b", "a", &from_a, first),
    )
}

/// A group holding a computer app and a phone app.
fn both(id: &str) -> Group {
    let mut group = group(id, &["game"]);
    group.apps.insert(phone_app("play"));
    group
}

/// Both devices with the profile "work" on that group.
fn pair(local: &str) -> (Sim, Sim) {
    let (mut a, mut b) = (Sim::at(local), Sim::phone(local));
    a.core.save_group(both("fun")).unwrap();
    a.profile("work", &["fun"]);
    exchange(&mut a, &mut b);
    (a, b)
}

/// Real time for both.
fn minutes(a: &mut Sim, b: &mut Sim, passed: u64) {
    a.minutes(passed);
    b.minutes(passed);
}

fn work() -> Target {
    Target::Profile("work".into())
}

fn saved(sim: &Sim, id: &str) -> Profile {
    sim.core.profile(id).unwrap().value.clone()
}

fn apps(sim: &Sim, group: &str) -> usize {
    sim.core.group(group).unwrap().value.apps.len()
}

#[test]
fn test_t_unit_097_each_gets_what_the_other_set_up() {
    let mut a = Sim::at(&monday("08:00"));
    let mut b = Sim::phone(&monday("08:00"));
    a.core.save_group(both("fun")).unwrap();
    a.profile("work", &["fun"]);
    b.core.save_group(group("chat", &["talk"])).unwrap();
    b.profile("rest", &["chat"]);
    assert_eq!(exchange(&mut a, &mut b), (true, true));
    for sim in [&a, &b] {
        assert_eq!(sim.core.profiles().count(), 2);
        assert_eq!(sim.core.groups().count(), 2);
    }
}

#[test]
fn test_t_unit_098_an_edit_made_after_the_other_wins_with_clocks_apart() {
    let mut a = Sim::at(&monday("10:00"));
    let mut b = Sim::phone(&monday("09:00"));
    a.core.save_group(both("fun")).unwrap();
    exchange(&mut a, &mut b);
    let mut more = both("fun");
    more.apps.insert(app("chat"));
    b.core.save_group(more).unwrap();
    exchange(&mut a, &mut b);
    assert_eq!((apps(&a, "fun"), apps(&b, "fun")), (3, 3));
}

#[test]
fn test_t_unit_119_a_lock_started_on_the_other_device_warns_an_open_app_first() {
    let (mut a, mut b) = pair(&monday("08:00"));
    b.open("play");
    a.core.lock_now("work", 60, false).unwrap();
    // Told a few seconds after it was done: it began before this device's last look.
    minutes(&mut a, &mut b, 1);
    exchange(&mut a, &mut b);
    let orders = b.pass(1);
    let play = orders.iter().find(|o| o.app == "play").map(|o| &o.action);
    assert_eq!(play, Some(&Action::Warn { closes_in: 60 }));
}

#[test]
fn test_t_unit_099_a_looser_change_waits_for_the_lock_to_end() {
    let (mut a, mut b) = pair(&monday("08:00"));
    b.core.lock_now("work", 60, false).unwrap();
    a.core.save_group(group("fun", &["game"])).unwrap();
    let mut looser = saved(&a, "work");
    looser.unlock.gate.wait_minutes = 0;
    a.core.save_profile(looser).unwrap();
    assert!(!exchange(&mut a, &mut b).1);
    assert_eq!(apps(&b, "fun"), 2);
    assert_eq!(saved(&b, "work").unlock.gate.wait_minutes, 1);
    minutes(&mut a, &mut b, 61);
    assert_eq!(exchange(&mut a, &mut b), (true, true));
    assert_eq!(apps(&b, "fun"), 1);
    assert_eq!(saved(&b, "work").unlock.gate.wait_minutes, 0);

    b.core.lock_now("work", 60, false).unwrap();
    // Not locked there yet: it can still be deleted.
    a.core.delete_profile("work").unwrap();
    exchange(&mut a, &mut b);
    assert!(b.core.status("work").unwrap().locked_until.is_some());
    assert_eq!(b.core.profiles().count(), 1);
}

#[test]
fn test_t_unit_100_time_used_on_either_counts_and_so_does_an_emergency() {
    let (mut a, mut b) = pair(&monday("08:00"));
    let mut limited = saved(&a, "work");
    daily(&mut limited, "fun", 60);
    limited.unlock.emergency = true;
    a.core.save_profile(limited).unwrap();
    exchange(&mut a, &mut b);
    a.open("game");
    b.open("play");
    a.minutes(20);
    b.minutes(30);
    exchange(&mut a, &mut b);
    exchange(&mut a, &mut b);
    assert_eq!(a.core.time_left("fun"), Some(10 * 60));
    assert_eq!(b.core.time_left("fun"), Some(10 * 60));

    a.core.lock_now("work", 120, false).unwrap();
    a.core.request(&work(), true).unwrap();
    minutes(&mut a, &mut b, 60);
    a.core.confirm(&work()).unwrap();
    exchange(&mut a, &mut b);
    // Longer than what is left of the lock still running.
    b.core.lock_now("work", 90, false).unwrap();
    assert_eq!(
        b.core.request(&work(), true),
        Err(Refusal::EmergencyAlreadyUsed)
    );
}

#[test]
fn test_t_unit_101_a_lock_now_holds_on_both_and_is_shared_once() {
    let (mut a, mut b) = pair(&monday("08:00"));
    a.core.lock_now("work", 60, false).unwrap();
    minutes(&mut a, &mut b, 10);
    exchange(&mut a, &mut b);
    b.minutes(49);
    assert!(b.blocked("play"));
    b.minutes(1);
    assert!(!b.blocked("play"));

    b.core.lock_now("work", 60, false).unwrap();
    exchange(&mut a, &mut b);
    assert!(a.blocked("game"));
    b.unlock("work", Choice::Off);
    a.minutes(1);
    exchange(&mut a, &mut b);
    exchange(&mut a, &mut b);
    assert!(!a.blocked("game") && !b.blocked("play"));
}

#[test]
fn test_t_unit_102_an_unlock_opens_the_other_too() {
    let (mut a, mut b) = pair(&monday("08:00"));
    let mut scheduled = saved(&a, "work");
    scheduled.weekly = vec![weekly(&WEEK, "09:00", "12:00")];
    a.core.save_profile(scheduled).unwrap();
    exchange(&mut a, &mut b);
    minutes(&mut a, &mut b, 120);
    assert!(a.blocked("game") && b.blocked("play"));
    a.unlock("work", Choice::Minutes(15));
    b.minutes(1);
    exchange(&mut a, &mut b);
    assert!(!b.blocked("play"));
    assert!(matches!(
        b.core.status("work").unwrap().open,
        Some(Opened::Until(_))
    ));
    b.minutes(15);
    assert!(b.blocked("play"));
    a.minutes(15);
    a.unlock("work", Choice::Off);
    b.minutes(1);
    exchange(&mut a, &mut b);
    assert!(!a.blocked("game") && !b.blocked("play"));
}

#[test]
fn test_t_unit_103_an_unlock_opens_nothing_newer_or_set_otherwise() {
    let (mut a, mut b) = pair(&monday("08:00"));
    a.core.lock_now("work", 60, false).unwrap();
    a.unlock("work", Choice::Off);
    b.minutes(1);
    minutes(&mut a, &mut b, 5);
    b.core.lock_now("work", 60, false).unwrap();
    exchange(&mut a, &mut b);
    assert!(b.blocked("play"), "locked after the unlock");

    let (mut a, mut b) = pair(&monday("08:00"));
    b.core.lock_now("work", 60, false).unwrap();
    let mut looser = saved(&a, "work");
    looser.unlock.gate.wait_minutes = 0;
    a.core.save_profile(looser).unwrap();
    a.core.lock_now("work", 60, false).unwrap();
    a.core.request(&work(), false).unwrap();
    a.core.confirm(&work()).unwrap();
    a.core.open("work", Choice::Off).unwrap();
    exchange(&mut a, &mut b);
    assert!(b.blocked("play"), "an easier way out than here");
}

#[test]
fn test_t_unit_110_confirm_open_and_relock_are_done_on_both_once() {
    let (mut a, mut b) = pair(&monday("08:00"));
    a.core.lock_now("work", 600, false).unwrap();
    exchange(&mut a, &mut b);
    a.core.request(&work(), false).unwrap();
    a.minutes(1);
    b.minutes(1);
    a.core.confirm(&work()).unwrap();
    exchange(&mut a, &mut b);
    assert!(b.core.status("work").unwrap().unlockable);
    assert!(b.blocked("play"));

    b.core.open("work", Choice::Off).unwrap();
    exchange(&mut a, &mut b);
    assert!(!a.blocked("game") && !b.blocked("play"));

    minutes(&mut a, &mut b, 1);
    a.core.relock("work").unwrap();
    exchange(&mut a, &mut b);
    exchange(&mut a, &mut b);
    for sim in [&a, &b] {
        let status = sim.core.status("work").unwrap();
        assert_eq!((status.unlockable, status.open), (false, None));
    }
    assert!(a.blocked("game") && b.blocked("play"));

    // A choice made before a relock here does not undo it.
    let (mut a, mut b) = pair(&monday("08:00"));
    a.core.lock_now("work", 600, false).unwrap();
    exchange(&mut a, &mut b);
    a.unlock("work", Choice::Off);
    minutes(&mut a, &mut b, 5);
    b.core.relock("work").unwrap();
    exchange(&mut a, &mut b);
    assert!(b.blocked("play"));
    assert!(a.blocked("game"), "the relock is passed on");
}

#[test]
fn test_t_unit_112_two_halves_of_a_group_become_whole() {
    let (mut a, mut b) = pair(&monday("08:00"));
    let mut limited = saved(&a, "work");
    daily(&mut limited, "fun", 60);
    app_daily(&mut limited, "fun", "game", 30);
    let rule = limited.groups.get_mut("fun").unwrap();
    rule.app_minutes.insert(phone_app("play"), 20);
    a.core.save_profile(limited.clone()).unwrap();
    a.core
        .save_session(session("f", Mode::POMODORO, &["fun"], None))
        .unwrap();
    exchange(&mut a, &mut b);
    a.core.forget(Platform::Phone);
    b.core.forget(Platform::Desktop);
    assert_eq!((apps(&a, "fun"), apps(&b, "fun")), (1, 1));

    assert_eq!(merge(&mut a, &mut b, true), (true, true));
    for _ in 0..2 {
        for sim in [&a, &b] {
            assert_eq!(apps(sim, "fun"), 2);
            assert_eq!(saved(sim, "work"), limited);
            assert_eq!(sim.core.saved_sessions().count(), 1);
        }
        assert_eq!(a.core.group("fun"), b.core.group("fun"));
        assert_eq!(a.core.profile("work"), b.core.profile("work"));
        exchange(&mut a, &mut b);
    }

    // One after the other, as over the network.
    a.core.forget(Platform::Phone);
    b.core.forget(Platform::Desktop);
    let from_a = told(&a, "a");
    b.core.receive("b", "a", &from_a, true);
    let from_b = told(&b, "b");
    a.core.receive("a", "b", &from_b, true);
    assert_eq!(a.core.group("fun"), b.core.group("fun"));
    assert_eq!(a.core.profile("work"), b.core.profile("work"));
    assert_eq!(saved(&a, "work"), limited);
}

#[test]
fn test_t_unit_113_the_first_exchange_deletes_nothing() {
    let (mut a, mut b) = pair(&monday("08:00"));
    a.core.delete_profile("work").unwrap();
    a.core.delete_group("fun").unwrap();
    assert_eq!(merge(&mut a, &mut b, true), (true, true));
    for _ in 0..2 {
        for sim in [&a, &b] {
            assert_eq!(sim.core.profiles().count(), 1);
            assert_eq!(sim.core.groups().count(), 1);
        }
        assert_eq!(a.core.group("fun"), b.core.group("fun"));
        assert_eq!(a.core.profile("work"), b.core.profile("work"));
        exchange(&mut a, &mut b);
    }
    // Later a deletion is taken as always.
    a.core.delete_profile("work").unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(b.core.profiles().count(), 0);
}

#[test]
fn test_t_unit_104_a_focus_runs_where_it_was_meant_to() {
    let (mut a, mut b) = pair(&monday("08:00"));
    let mut focus = session("f", Mode::Timer { minutes: 45 }, &["fun"], None);
    a.core.start_session(focus.clone(), false).unwrap();
    minutes(&mut a, &mut b, 5);
    exchange(&mut a, &mut b);
    assert!(a.blocked("game") && b.blocked("play"));
    assert_eq!(b.core.session_elapsed("f"), Some(5 * 60));
    b.core.stop_session("f").unwrap();
    exchange(&mut a, &mut b);
    assert!(!a.blocked("game") && !b.blocked("play"));

    focus.devices = Devices::Other;
    a.core.start_session(focus.clone(), false).unwrap();
    exchange(&mut a, &mut b);
    assert!(!a.blocked("game") && b.blocked("play"));
    a.core.stop_session("f").unwrap();
    exchange(&mut a, &mut b);
    assert!(!b.blocked("play"));

    focus.devices = Devices::This;
    a.core.start_session(focus, false).unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(b.core.running_sessions().count(), 0);
}

#[test]
fn test_t_unit_105_a_new_device_gets_it_all() {
    let mut a = Sim::at(&monday("08:00"));
    a.core.save_group(both("fun")).unwrap();
    a.profile("work", &["fun"]);
    let mut limited = profile("limits", &["fun"]);
    daily(&mut limited, "fun", 60);
    a.core.save_profile(limited).unwrap();
    a.open("game");
    a.minutes(20);
    // Put away: nothing more is counted.
    a.screen = Screen::default();
    a.tick();
    a.core.lock_now("work", 60, false).unwrap();
    a.minutes(15);
    let mut b = Sim::phone(&monday("08:35"));
    exchange(&mut a, &mut b);
    assert_eq!(b.core.profiles().count(), 2);
    assert_eq!(b.core.time_left("fun"), Some(40 * 60));
    b.minutes(44);
    assert!(b.blocked("play"));
    b.minutes(1);
    assert!(!b.blocked("play"));
}
