//! What a window reads that needs no rule of its own (S-UI-003, S-UI-005).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use afe_lock_core::*;
use common::*;

fn fun() -> Sim {
    let mut sim = Sim::at(&monday("08:00"));
    sim.group("fun", &["game"]);
    sim
}

#[test]
fn daily_times_are_listed_with_what_is_left_of_the_lowest() {
    let mut sim = fun();
    let mut work = profile("work", &["fun"]);
    daily(&mut work, "fun", 60);
    app_daily(&mut work, "fun", "game", 30);
    sim.core.save_profile(work).unwrap();
    let mut study = profile("study", &["fun"]);
    daily(&mut study, "fun", 45);
    sim.core.save_profile(study).unwrap();
    sim.open("game");
    sim.pass(120);

    assert_eq!(
        sim.core.daily(),
        [
            DailyTime {
                group: "fun".into(),
                app: None,
                left: 45 * 60 - 120,
                limit: 45,
            },
            DailyTime {
                group: "fun".into(),
                app: Some(app("game")),
                left: 30 * 60 - 120,
                limit: 30,
            },
        ]
    );
}

#[test]
fn a_locked_profile_holds_its_groups_and_says_since_when() {
    let mut sim = fun();
    sim.profile("work", &["fun"]);
    assert!(!sim.core.is_held("fun"));
    let start = sim.clock.utc;
    sim.core.lock_now("work", 60, false).unwrap();
    sim.tick();
    sim.minutes(10);

    assert!(sim.core.is_held("fun"));
    let since = |sim: &Sim| sim.core.status("work").unwrap().locked_since;
    assert_eq!(since(&sim), Some(start));
    sim.restart(&monday("08:20"));
    assert_eq!(since(&sim), Some(start), "kept through a restart");
}

#[test]
fn a_used_emergency_says_when_it_comes_back() {
    let mut sim = fun();
    let mut work = profile("work", &["fun"]);
    work.unlock.emergency = true;
    sim.core.save_profile(work).unwrap();
    sim.core.lock_now("work", 600, false).unwrap();
    assert_eq!(sim.core.status("work").unwrap().emergency_back, None);

    let target = Target::Profile("work".into());
    sim.core.request(&target, true).unwrap();
    sim.minutes(60);
    sim.core.confirm(&target, Until::Minutes).unwrap();
    let back = sim.clock.utc + 7 * 86_400;
    assert_eq!(sim.core.status("work").unwrap().emergency_back, Some(back));
}

#[test]
fn a_pomodoro_says_its_round_and_break() {
    let mut sim = fun();
    let deep = session("deep", Mode::POMODORO, &["fun"], None);
    sim.core.start_session(deep, false).unwrap();
    sim.minutes(1);
    assert_eq!(
        sim.core.phase("deep"),
        Some(Phase {
            seconds: 24 * 60,
            length: Some(25 * 60),
            round: Some((1, 4)),
            resting: false,
        })
    );
    sim.minutes(25);
    let phase = sim.core.phase("deep").unwrap();
    assert!(phase.resting);
    assert_eq!(phase.seconds, 4 * 60);
    assert_eq!(phase.round, Some((1, 4)));
}

#[test]
fn a_block_says_whether_there_is_a_way_out() {
    let mut sim = fun();
    let mut work = profile("work", &["fun"]);
    work.unlock.gate.methods.clear();
    sim.core.save_profile(work).unwrap();
    sim.core.lock_now("work", 60, false).unwrap();
    assert!(!sim.core.block("game").unwrap().unlockable);

    sim.profile("study", &["fun"]);
    sim.core.lock_now("study", 60, false).unwrap();
    assert!(sim.core.block("game").unwrap().unlockable);
}

#[test]
fn a_deleted_focus_is_no_longer_listed() {
    let mut sim = fun();
    let deep = session("deep", Mode::POMODORO, &["fun"], None);
    sim.core.save_session(deep).unwrap();
    sim.core.delete_session("deep").unwrap();
    assert_eq!(sim.core.saved_sessions().count(), 0);
    assert_eq!(sim.core.delete_session("deep"), Err(Refusal::Unknown));
}

#[test]
fn locking_now_ends_the_minutes_a_profile_was_unlocked_for() {
    let mut sim = fun();
    sim.profile("work", &["fun"]);
    sim.core.lock_now("work", 60, false).unwrap();
    sim.unlock("work", Until::Minutes);
    assert!(!sim.blocked("game"));

    sim.core.lock_now("work", 60, false).unwrap();
    assert!(sim.blocked("game"));
}
