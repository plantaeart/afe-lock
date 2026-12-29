//! S-CORE-001 (profiles and groups) and S-CORE-002 (when apps are locked).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use afe_lock_core::*;
use chrono::{Weekday, Weekday::Mon};
use common::*;

/// One game in group `fun`, in profile `p`.
fn one_profile(at: &str) -> Sim {
    let mut s = Sim::at(at);
    s.group("fun", &["game"]);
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
    let mut a = group("a", &["game"]);
    a.apps.insert(phone_app("social"));
    a.icon = "music".into();
    s.core.save_group(a.clone()).unwrap();
    s.group("b", &["chat"]);
    let mut p = profile("p", &["a", "b"]);
    p.message = Some("read a book".into());
    p.strength = Strength::Hard;
    p.icon = "moon".into();
    daily(&mut p, "b", 60);
    p.groups.insert(
        "a".into(),
        Rule {
            daily_minutes: Some(30),
            on_open: OnOpen::Fold,
            warning_minutes: 5,
            app_minutes: [(app("game"), 10)].into(),
        },
    );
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
    assert_eq!(s.core.save_group(group("g", &[])), Err(Refusal::NoApp));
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
    let mut g = group("fun", &["game"]);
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
    s.group("g", &["game"]);
    let before = s.core.group("g").unwrap().changed;
    s.minutes(5);
    s.core.delete_group("g").unwrap();

    let record = s.core.group("g").unwrap();
    assert!(record.deleted);
    assert_eq!(record.value.id, "g");
    assert_eq!(record.changed, before + 300);
}

#[test]
fn test_t_unit_042_a_group_alone_blocks_nothing_and_its_time_counts_once() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.open("game");
    s.minutes(2);
    assert!(!s.blocked("game"));

    for profile in ["a", "b"] {
        s.profile(profile, &["fun"]);
        s.limit(profile, "fun", 2);
    }
    s.minutes(1);
    assert_eq!(s.core.time_left("fun"), Some(60));
}

#[test]
fn test_t_unit_081_an_icon_is_one_of_the_20() {
    let mut s = Sim::at(&monday("08:00"));
    let mut g = group("fun", &["game"]);
    g.icon = "rocket".into();
    assert_eq!(s.core.save_group(g.clone()), Err(Refusal::UnknownIcon));
    g.icon = "moon".into();
    assert_eq!(s.core.save_group(g), Ok(()));
    assert_eq!(s.core.group("fun").unwrap().value.icon, "moon");

    let mut p = profile("p", &["fun"]);
    p.icon = "rocket".into();
    assert_eq!(s.core.save_profile(p), Err(Refusal::UnknownIcon));
    assert_eq!(ICONS.len(), 20);
}

#[test]
fn test_t_unit_043_a_group_in_use_cannot_be_deleted() {
    let mut s = one_profile(&monday("08:00"));
    assert_eq!(s.core.delete_group("fun"), Err(Refusal::GroupInUse));
    assert!(!s.core.group("fun").unwrap().deleted);
    assert!(
        s.core
            .profile("p")
            .unwrap()
            .value
            .groups
            .contains_key("fun")
    );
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
    s.group("fun", &["game"]);
    s.profile("p", &["fun"]);
    s.limit("p", "fun", 30);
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
    s.group("fun", &["game"]);
    s.group("chat", &["talk"]);
    let mut p = profile("p", &["fun", "chat"]);
    daily(&mut p, "fun", 1);
    daily(&mut p, "chat", 60);
    s.core.save_profile(p).unwrap();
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
fn test_t_unit_092_a_daily_time_limits_only_its_days() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut weekend = profile("weekend", &["fun"]);
    weekend.daily_days = vec![Weekday::Sat, Weekday::Sun];
    daily(&mut weekend, "fun", 30);
    s.core.save_profile(weekend).unwrap();
    let mut always = profile("always", &["fun"]);
    daily(&mut always, "fun", 60);
    s.core.save_profile(always).unwrap();

    s.open("game");
    s.minutes(59);
    assert!(
        !s.blocked("game"),
        "Monday: the weekend's 30 minutes do not count"
    );
    s.minutes(1);
    assert!(s.blocked("game"));

    s.restart("2027-01-09 08:00");
    s.open("game");
    s.minutes(29);
    assert!(!s.blocked("game"));
    s.minutes(1);
    assert!(s.blocked("game"), "Saturday: 30 minutes");
}

#[test]
fn test_t_unit_093_each_type_refuses_the_others_settings() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    s.group("chat", &["talk"]);
    let mut timed = profile("p", &["fun", "chat"]);
    daily(&mut timed, "fun", 30);
    assert_eq!(
        s.core.save_profile(timed.clone()),
        Err(Refusal::GroupWithoutDailyTime)
    );
    daily(&mut timed, "chat", 30);
    timed.weekly = vec![weekly(&[Weekday::Mon], "09:00", "12:00")];
    assert_eq!(
        s.core.save_profile(timed),
        Err(Refusal::HoursInDailyProfile)
    );

    let mut scheduled = profile("q", &["fun"]);
    scheduled.groups.get_mut("fun").unwrap().daily_minutes = Some(30);
    assert_eq!(
        s.core.save_profile(scheduled),
        Err(Refusal::DailyTimeInSchedule)
    );
}

#[test]
fn test_t_unit_096_profiles_saved_before_the_two_types_get_one() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    for id in ["times", "both"] {
        let mut p = profile(id, &["fun"]);
        daily(&mut p, "fun", 30);
        s.core.save_profile(p).unwrap();
    }
    // As an earlier version wrote them: no days, and hours beside a daily time.
    let mut backup: serde_json::Value = serde_json::from_str(&s.core.export()).unwrap();
    let profiles = &mut backup["data"]["profiles"];
    for id in ["times", "both"] {
        let value = profiles[id]["value"].as_object_mut().unwrap();
        value.remove("daily_days");
        profiles[id]["changed"] = serde_json::json!(i64::MAX);
    }
    profiles["both"]["value"]["weekly"] =
        serde_json::json!([{"days": ["Mon"], "from": "09:00:00", "to": "12:00:00"}]);

    let mut other = Sim::at(&monday("08:00"));
    other.core.import(&backup.to_string()).unwrap();
    let read = |id: &str| other.core.profile(id).unwrap().value.clone();
    assert_eq!(read("times").daily_days.len(), 7);
    assert_eq!(read("times").groups["fun"].daily_minutes, Some(30));
    assert!(read("both").daily_days.is_empty());
    assert_eq!(read("both").groups["fun"].daily_minutes, None);
    assert_eq!(read("both").weekly.len(), 1);
}

#[test]
fn test_t_unit_082_the_lowest_daily_time_applies() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    for (profile, minutes) in [("a", 30), ("b", 45)] {
        s.profile(profile, &["fun"]);
        s.limit(profile, "fun", minutes);
    }
    s.open("game");
    s.minutes(29);
    assert!(!s.blocked("game"));
    s.minutes(1);
    assert!(s.blocked("game"));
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

/// Saves profile `p` again with its own way of handling an open app of group `fun`.
fn handling(s: &mut Sim, on_open: OnOpen, warning_minutes: u32) {
    let mut p = s.core.profile("p").unwrap().value.clone();
    p.groups
        .insert("fun".into(), rule(on_open, warning_minutes));
    s.core.save_profile(p).unwrap();
}

fn rule(on_open: OnOpen, warning_minutes: u32) -> Rule {
    Rule {
        on_open,
        warning_minutes,
        ..Rule::default()
    }
}

#[test]
fn test_t_unit_013_a_fold_group_is_folded_never_closed() {
    let mut s = one_profile(&monday("08:00"));
    handling(&mut s, OnOpen::Fold, 1);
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
    let new = Rule::default();
    assert_eq!((new.on_open, new.warning_minutes), (OnOpen::Close, 1));
    let mut s = one_profile(&monday("08:00"));
    assert_eq!(s.core.profile("p").unwrap().value.groups["fun"], new);
    handling(&mut s, OnOpen::Fold, 5);
    let saved = s.core.profile("p").unwrap().value.groups["fun"].clone();
    assert_eq!(saved, rule(OnOpen::Fold, 5));
}

#[test]
fn test_t_unit_075_a_longer_warning_starts_earlier() {
    let mut s = one_profile(&monday("08:00"));
    interval(&mut s, "09:00", "12:00");
    handling(&mut s, OnOpen::Close, 5);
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
        handling(&mut s, choice, 5);
        s.core.lock_now("p", 30, false).unwrap();
        assert_eq!(action(&s.open("game")), Some(&expected));
    }
}

#[test]
fn test_t_unit_077_close_beats_fold_with_the_shortest_warning() {
    let mut s = one_profile(&monday("08:00"));
    handling(&mut s, OnOpen::Fold, 5);
    s.profile("q", &["fun"]);
    s.open("game");
    s.core.lock_now("p", 30, false).unwrap();
    s.core.lock_now("q", 30, false).unwrap();
    assert_eq!(action(&s.tick()), Some(&Action::Warn { closes_in: 60 }));
    assert_eq!(action(&s.pass(60)), Some(&Action::AskClose));
}

#[test]
fn test_t_unit_078_a_warning_is_at_most_10_minutes() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    let mut p = profile("p", &["fun"]);
    p.groups.insert("fun".into(), rule(OnOpen::Close, 11));
    assert_eq!(s.core.save_profile(p.clone()), Err(Refusal::WarningTooLong));
    p.groups.insert("fun".into(), rule(OnOpen::Close, 10));
    assert!(s.core.save_profile(p).is_ok());
}

#[test]
fn test_t_unit_079_no_warning_closes_at_once() {
    let mut s = one_profile(&monday("08:00"));
    handling(&mut s, OnOpen::Close, 0);
    s.open("game");
    s.core.lock_now("p", 30, false).unwrap();
    assert_eq!(action(&s.tick()), Some(&Action::AskClose));
    assert_eq!(action(&s.pass(10)), Some(&Action::ForceClose));
}

#[test]
fn test_t_unit_080_a_locked_group_only_gets_stricter() {
    let mut s = one_profile(&monday("08:00"));
    s.limit("p", "fun", 30);
    s.core.lock_now("p", 30, false).unwrap();
    let held = s.core.profile("p").unwrap().value.clone();
    let save = |s: &mut Sim, rule: Rule| {
        let mut changed = held.clone();
        changed.groups.insert("fun".into(), rule);
        s.core.save_profile(changed)
    };
    let now = held.groups["fun"].clone();
    for looser in [
        Rule {
            on_open: OnOpen::Fold,
            ..now.clone()
        },
        Rule {
            warning_minutes: 2,
            ..now.clone()
        },
        Rule {
            daily_minutes: Some(31),
            ..now.clone()
        },
        Rule {
            daily_minutes: None,
            ..now.clone()
        },
    ] {
        assert_eq!(save(&mut s, looser), Err(Refusal::Locked));
    }
    let stricter = Rule {
        daily_minutes: Some(20),
        warning_minutes: 0,
        ..now
    };
    assert!(save(&mut s, stricter).is_ok());
}

#[test]
fn test_t_unit_084_another_profile_cannot_loosen_a_locked_daily_time() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    for (id, minutes) in [("a", 2), ("b", 1)] {
        let mut p = profile(id, &["fun"]);
        p.unlock.emergency = true;
        daily(&mut p, "fun", minutes);
        s.core.save_profile(p).unwrap();
    }
    s.open("game");
    s.minutes(1);
    let b = Target::Profile("b".into());
    s.core.request(&b, true).unwrap();
    s.minutes(60);
    s.core.confirm(&b, Until::NextPeriod).unwrap();
    assert!(s.blocked("game"), "a still holds it, at the lowest time");

    let mut looser = s.core.profile("b").unwrap().value.clone();
    looser.groups.insert("fun".into(), Rule::default());
    assert_eq!(s.core.save_profile(looser), Err(Refusal::Locked));
    assert_eq!(s.core.delete_profile("b"), Err(Refusal::Locked));
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_085_an_app_and_its_group_both_run_out() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game", "video"]);
    s.profile("p", &["fun"]);
    s.limit("p", "fun", 60);
    s.app_limit("p", "fun", "game", 30);
    s.open("game");
    s.minutes(30);
    assert!(s.blocked("game"));
    assert!(!s.blocked("video"));
    assert_eq!(s.core.app_time_left(&app("game")), Some(0));
    assert_eq!(s.core.time_left("fun"), Some(30 * 60));

    s.open("video");
    s.minutes(30);
    assert!(s.blocked("video"));
}

#[test]
fn test_t_unit_086_the_lowest_time_of_an_app_applies() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game"]);
    for (id, minutes) in [("a", 45), ("b", 30)] {
        s.profile(id, &["fun"]);
        s.app_limit(id, "fun", "game", minutes);
    }
    s.open("game");
    s.minutes(29);
    assert!(!s.blocked("game"));
    s.minutes(1);
    assert!(s.blocked("game"));
}

#[test]
fn test_t_unit_088_a_locked_apps_time_only_gets_lower() {
    let mut s = Sim::at(&monday("08:00"));
    s.group("fun", &["game", "video"]);
    for id in ["p", "other"] {
        s.profile(id, &["fun"]);
    }
    s.app_limit("p", "fun", "game", 30);
    s.app_limit("other", "fun", "video", 10);
    s.core.lock_now("p", 30, false).unwrap();

    // Added, then lowered.
    s.app_limit("p", "fun", "video", 20);
    s.app_limit("p", "fun", "game", 20);
    let held = s.core.profile("p").unwrap().value.clone();
    for minutes in [Some(21), None] {
        let mut looser = held.clone();
        let times = &mut looser.groups.get_mut("fun").unwrap().app_minutes;
        match minutes {
            Some(minutes) => times.insert(app("game"), minutes),
            None => times.remove(&app("game")),
        };
        assert_eq!(s.core.save_profile(looser), Err(Refusal::Locked));
    }
    // The lower time another profile gives is what the locked one counts on.
    assert_eq!(s.core.delete_profile("other"), Err(Refusal::Locked));
}

#[test]
fn test_t_unit_089_a_typed_daily_time_is_read_as_minutes() {
    for (text, minutes) in [
        ("2h45", 165),
        (" 2 H 45 m ", 165),
        ("90m", 90),
        ("45", 45),
        ("24h", 24 * 60),
    ] {
        assert_eq!(parse_daily_minutes(text), Ok(minutes), "{text}");
    }
    for text in ["", "h", "m", "abc", "2x", "-5", "1.5h", "45h30x"] {
        assert_eq!(
            parse_daily_minutes(text),
            Err(Refusal::UnreadableTime),
            "{text}"
        );
    }
    for text in ["0", "25h", "1441", "99999999999h"] {
        assert_eq!(
            parse_daily_minutes(text),
            Err(Refusal::DailyTimeOutOfRange),
            "{text}"
        );
    }
    // A time to lock for is read the same way, without the limit of a day.
    assert_eq!(parse_minutes("48h"), Ok(48 * 60));
    assert_eq!(parse_minutes("0"), Err(Refusal::NoDuration));
    assert_eq!(parse_minutes("soon"), Err(Refusal::UnreadableTime));
}

#[test]
fn test_t_unit_090_a_default_name_takes_the_first_free_number() {
    assert_eq!(next_name("Group", []), "Group 1");
    let taken = ["Group 1", "Group 3", "Games"];
    assert_eq!(next_name("Group", taken), "Group 2");
}
