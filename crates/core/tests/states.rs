//! S-CORE-003: unlockable, open and off, and data saved before them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use afe_lock_core::*;
use chrono::Weekday::Mon;
use common::*;
use serde_json::{Value, json};

fn p() -> Target {
    Target::Profile("p".into())
}

/// Profile "p" on `game`, locked every Monday from 09:00 to 17:00.
fn scheduled(at: &str) -> Sim {
    let mut s = Sim::at(&monday(at));
    s.group("fun", &["game"]);
    let mut profile = profile("p", &["fun"]);
    profile.weekly = vec![weekly(&[Mon], "09:00", "17:00")];
    s.core.save_profile(profile).unwrap();
    s
}

fn unlockable(s: &mut Sim) {
    s.core.request(&p(), false).unwrap();
    s.minutes(1);
    s.core.confirm(&p()).unwrap();
}

#[test]
fn test_t_unit_106_unlockable_stays_blocked_and_lasts_until_relock() {
    let mut s = scheduled("10:00");
    // Not confirmed in time: locked again.
    s.core.request(&p(), false).unwrap();
    s.minutes(7);
    assert_eq!(s.core.confirm(&p()), Err(Refusal::TooLate));
    assert!(!s.core.status("p").unwrap().unlockable);

    unlockable(&mut s);
    assert!(s.blocked("game"));
    assert!(s.core.status("p").unwrap().unlockable);
    assert_eq!(s.core.delete_profile("p"), Err(Refusal::Locked));

    s.minutes(7 * 24 * 60);
    assert!(s.blocked("game"), "the next week's interval");
    assert!(s.core.status("p").unwrap().unlockable);
    s.restart("2027-01-11 10:30");
    assert_eq!(s.core.open("p", Choice::Minutes(5)), Ok(()));
    assert!(!s.blocked("game"));
}

#[test]
fn test_t_unit_107_off_locks_nothing_but_what_was_used_up_today() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.group("chat", &["talk"]);
    let mut limits = profile("p", &["fun", "chat"]);
    daily(&mut limits, "fun", 1);
    daily(&mut limits, "chat", 2);
    s.core.save_profile(limits).unwrap();
    s.open("game");
    s.minutes(1);
    s.screen = Screen::default();
    s.core.lock_now("p", 60, false).unwrap();
    unlockable(&mut s);
    s.core.open("p", Choice::Off).unwrap();

    assert_eq!(s.core.status("p").unwrap().open, Some(Opened::Off));
    assert!(s.blocked("game"), "used up before it was turned off");
    assert!(!s.blocked("talk"), "lock now no longer holds it");
    s.open("talk");
    s.minutes(5);
    assert!(!s.blocked("talk"), "a time reached while off");
    assert_eq!(s.core.delete_profile("p"), Err(Refusal::Locked));

    s.screen = Screen::default();
    s.minutes(24 * 60);
    assert!(!s.blocked("game"), "midnight");
    s.open("game");
    s.minutes(5);
    assert!(!s.blocked("game"));
    assert_eq!(s.core.status("p").unwrap().open, Some(Opened::Off));
    // Nothing holds it: it can be changed.
    let mut changed = s.core.profile("p").unwrap().value.clone();
    changed.name = "new".into();
    daily(&mut changed, "fun", 60);
    assert!(s.core.save_profile(changed).is_ok());
}

#[test]
fn test_t_unit_108_relock_and_lock_now_take_the_way_out_back() {
    let mut s = scheduled("10:00");
    for choice in [None, Some(Choice::Minutes(30)), Some(Choice::Off)] {
        for by_lock_now in [false, true] {
            unlockable(&mut s);
            if let Some(choice) = choice {
                s.core.open("p", choice).unwrap();
            }
            if by_lock_now {
                s.core.lock_now("p", 60, false).unwrap();
            } else {
                s.core.relock("p").unwrap();
            }
            assert!(s.blocked("game"));
            let status = s.core.status("p").unwrap();
            assert_eq!((status.unlockable, status.open), (false, None));
            assert_eq!(s.core.open("p", Choice::Off), Err(Refusal::Locked));
        }
    }
    assert_eq!(s.core.relock("p"), Ok(()), "already locked");
    assert_eq!(s.core.relock("nobody"), Err(Refusal::Unknown));
}

#[test]
fn test_t_unit_111_forgetting_a_device_keeps_the_rest_and_records_no_deletion() {
    let mut s = Sim::at(&monday("08:00"));
    let mut mixed = group("mixed", &["game"]);
    mixed.apps.insert(phone_app("play"));
    let mut phone = group("phone", &[]);
    phone.apps.insert(phone_app("feed"));
    s.core.save_group(mixed).unwrap();
    s.core.save_group(phone).unwrap();
    s.profile("p", &["mixed", "phone"]);
    s.profile("q", &["phone"]);
    let focus = session("f", Mode::Timer { minutes: 60 }, &["phone"], None);
    s.core.save_session(focus.clone()).unwrap();
    s.core.start_session(focus, false).unwrap();
    s.core.lock_now("p", 60, false).unwrap();
    s.core.lock_now("q", 60, false).unwrap();

    assert_eq!(s.core.would_forget(Platform::Phone), ["phone", "q", "f"]);
    s.core.forget(Platform::Phone);

    assert!(s.core.group("phone").is_none(), "no deletion mark");
    assert!(s.core.profile("q").is_none());
    assert!(s.core.saved_session("f").is_none());
    assert_eq!(s.core.running_sessions().count(), 0);
    assert_eq!(s.core.status("q"), None);
    let group = &s.core.group("mixed").unwrap().value;
    assert_eq!(group.apps, [app("game")].into());
    let profile = &s.core.profile("p").unwrap().value;
    assert_eq!(profile.groups.keys().collect::<Vec<_>>(), ["mixed"]);
    assert!(s.blocked("game"), "its lock holds");
    let records = s.core.save().records;
    assert!(records.iter().all(|r| !r.deleted));
    assert!(s.core.would_forget(Platform::Phone).is_empty());
}

#[test]
fn test_t_unit_109_data_saved_before_these_states_loads() {
    let mut s = scheduled("10:00");
    s.core.lock_now("p", 60, false).unwrap();
    s.core.request(&p(), false).unwrap();
    let mut saved = s.core.save();

    // As the released version wrote it.
    let unlock = json!({
        "gate": {"methods": ["Wait"], "wait_minutes": 1, "confirm": "WithinFiveMinutes"},
        "minutes": 15,
        "emergency": false,
    });
    for record in &mut saved.records {
        if record.kind == Kind::Profile {
            let mut value: Value = serde_json::from_str(&record.value).unwrap();
            value["unlock"] = unlock.clone();
            record.value = value.to_string();
        }
    }
    let mut state: Value = serde_json::from_str(&saved.state).unwrap();
    let run = state["clock"]["run"].as_u64().unwrap();
    let live = state["live"].as_object_mut().unwrap();
    live.remove("unlocked");
    live.remove("off");
    live.insert(
        "pause".into(),
        json!({"p": {"end": run + 600, "emergency": false}}),
    );
    live.insert(
        "opened_windows".into(),
        json!({"p": ["2026-12-28T09:00:00"]}),
    );
    live.insert(
        "deeds".into(),
        json!([{"by": "", "n": 1, "at": run, "what": {"Open": {
            "profile": "p", "until": "Minutes", "emergency": false, "unlock": unlock,
        }}}]),
    );
    saved.state = state.to_string();

    let core = Core::load(config(Platform::Desktop), &saved, s.clock).unwrap();
    s.core = core;
    let gate = &s.core.profile("p").unwrap().value.unlock.gate;
    assert_eq!((gate.confirm, gate.confirm_minutes), (Confirm::Within, 5));
    assert!(!s.blocked("game"), "the minutes it was unlocked for");
    s.minutes(10);
    assert!(s.blocked("game"));
    assert!(!s.core.status("p").unwrap().unlockable);
}
