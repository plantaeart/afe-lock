//! What a window is told about the locks (read by S-UI-003 and S-UI-005).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use afe_lock_core::*;
use common::*;

fn work() -> Target {
    Target::Profile("work".into())
}

/// Monday 08:00, with "work" locking "game" on Mondays from 09:00 to 17:00.
fn morning() -> Sim {
    let mut sim = Sim::at(&monday("08:00"));
    sim.group("games", &["game"]);
    let mut profile = profile("work", &["games"]);
    profile.weekly = vec![weekly(&[chrono::Weekday::Mon], "09:00", "17:00")];
    profile.unlock.gate.wait_minutes = 5;
    profile.unlock.emergency = true;
    sim.core.save_profile(profile).unwrap();
    sim
}

#[test]
fn a_free_profile_says_when_it_locks_next() {
    let sim = morning();
    let status = sim.core.status("work").unwrap();
    assert_eq!(status.locked_until, None);
    assert_eq!(status.open, None);
    assert_eq!(status.next_start, Some(sim.clock.utc + 3600));
    assert!(sim.core.status("nobody").is_none());
}

#[test]
fn a_lock_goes_from_waiting_to_unlockable_to_open_for_a_while() {
    let mut sim = morning();
    sim.minutes(60);
    let end = sim.clock.utc + 8 * 3600;
    assert_eq!(sim.core.status("work").unwrap().locked_until, Some(end));
    assert_eq!(sim.core.wait(&work()), None);

    sim.core.request(&work(), false).unwrap();
    sim.minutes(2);
    assert_eq!(
        sim.core.wait(&work()),
        Some(Wait::Waiting {
            left: 180,
            emergency: false
        })
    );
    sim.minutes(4);
    assert_eq!(
        sim.core.wait(&work()),
        Some(Wait::Ready { left: Some(240) })
    );
    sim.core.confirm(&work()).unwrap();
    let status = sim.core.status("work").unwrap();
    assert!(status.unlockable);
    assert_eq!(status.open, None);
    sim.core.open("work", Choice::Minutes(15)).unwrap();
    let status = sim.core.status("work").unwrap();
    assert!(!status.unlockable);
    assert_eq!(status.open, Some(Opened::Until(sim.clock.utc + 15 * 60)));
    assert_eq!(status.locked_until, Some(end), "still a locked profile");
}

#[test]
fn an_emergency_unlock_says_until_when_it_is_open() {
    let mut sim = morning();
    sim.minutes(60);
    sim.core.request(&work(), true).unwrap();
    sim.minutes(60);
    sim.core.confirm(&work()).unwrap();
    let status = sim.core.status("work").unwrap();
    assert!(status.locked_until.is_some(), "still a locked profile");
    assert_eq!(status.open, Some(Opened::Until(sim.clock.utc + 3600)));
}
