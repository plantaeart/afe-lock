//! A simulated device: a clock the test moves by hand, and a screen with fake apps.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};

use afe_lock_core::*;
use chrono::{NaiveDateTime, NaiveTime, Weekday};

pub const DIALER: &str = "dialer";

pub struct Sim {
    pub core: Core,
    pub clock: Tick,
    pub screen: Screen,
}

pub fn config(platform: Platform) -> Config {
    Config {
        device: match platform {
            Platform::Desktop => "desktop".into(),
            Platform::Phone => "phone".into(),
        },
        platform,
        protected: [DIALER, "afe-lock"].map(String::from).into(),
    }
}

pub fn date(text: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap()
}

/// 2027-01-04 is a Monday.
pub fn monday(time: &str) -> String {
    format!("2027-01-04 {time}")
}

pub fn time(text: &str) -> NaiveTime {
    NaiveTime::parse_from_str(text, "%H:%M").unwrap()
}

impl Sim {
    pub fn at(local: &str) -> Self {
        let clock = Tick {
            utc: date(local).and_utc().timestamp(),
            offset: 0,
            boot: 1,
            mono: 1000,
            synced: false,
        };
        Sim {
            core: Core::new(config(Platform::Desktop), clock),
            clock,
            screen: Screen::default(),
        }
    }

    /// The same, on a phone.
    pub fn phone(local: &str) -> Self {
        let mut sim = Sim::at(local);
        sim.core = Core::new(config(Platform::Phone), sim.clock);
        sim
    }

    pub fn tick(&mut self) -> Vec<Order> {
        self.core.tick(self.clock, &self.screen)
    }

    /// Real time passes and the wall clock follows it.
    pub fn pass(&mut self, seconds: u64) -> Vec<Order> {
        self.clock.utc += seconds as i64;
        self.clock.mono += seconds;
        self.tick()
    }

    pub fn minutes(&mut self, minutes: u64) -> Vec<Order> {
        self.pass(minutes * 60)
    }

    /// The device restarts and its clock reads `local`.
    pub fn restart(&mut self, local: &str) {
        let state = self.core.save();
        self.clock.boot += 1;
        self.clock.mono = 0;
        self.clock.utc = date(local).and_utc().timestamp() - i64::from(self.clock.offset);
        self.core = Core::load(config(Platform::Desktop), &state, self.clock).unwrap();
    }

    pub fn open(&mut self, app: &str) -> Vec<Order> {
        self.screen.open.insert(app.into());
        self.screen.front = [app.into()].into();
        self.tick()
    }

    pub fn blocked(&self, app: &str) -> bool {
        self.core.block(app).is_some()
    }

    /// A group of desktop apps, saved.
    pub fn group(&mut self, id: &str, apps: &[&str]) {
        self.core.save_group(group(id, apps)).unwrap();
    }

    /// Gives a group a daily time in a saved profile.
    pub fn limit(&mut self, profile: &str, group: &str, minutes: u32) {
        let mut changed = self.core.profile(profile).unwrap().value.clone();
        daily(&mut changed, group, minutes);
        self.core.save_profile(changed).unwrap();
    }

    /// Gives an app of a group a daily time of its own in a saved profile.
    pub fn app_limit(&mut self, profile: &str, group: &str, id: &str, minutes: u32) {
        let mut changed = self.core.profile(profile).unwrap().value.clone();
        app_daily(&mut changed, group, id, minutes);
        self.core.save_profile(changed).unwrap();
    }

    /// A profile on those groups, with the wait method (1 minute).
    pub fn profile(&mut self, id: &str, groups: &[&str]) {
        self.core.save_profile(profile(id, groups)).unwrap();
    }

    /// Waits out the profile's wait method, confirms and takes the choice.
    pub fn unlock(&mut self, id: &str, choice: Choice) {
        let target = Target::Profile(id.into());
        self.core.request(&target, false).unwrap();
        self.minutes(1);
        self.core.confirm(&target).unwrap();
        self.core.open(id, choice).unwrap();
    }
}

pub fn app(id: &str) -> App {
    App {
        platform: Platform::Desktop,
        id: id.into(),
    }
}

pub fn phone_app(id: &str) -> App {
    App {
        platform: Platform::Phone,
        id: id.into(),
    }
}

pub fn group(id: &str, apps: &[&str]) -> Group {
    Group {
        id: id.into(),
        name: id.into(),
        apps: apps.iter().map(|a| app(a)).collect(),
        ..Group::default()
    }
}

pub fn ids(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

/// Groups a profile locks in the default way.
pub fn rules(groups: &[&str]) -> BTreeMap<String, Rule> {
    groups
        .iter()
        .map(|g| (g.to_string(), Rule::default()))
        .collect()
}

/// Makes it a Daily time profile, of every day unless it has its days already.
fn timed(profile: &mut Profile) {
    if profile.daily_days.is_empty() {
        profile.daily_days = EVERY_DAY.to_vec();
    }
}

pub fn daily(profile: &mut Profile, group: &str, minutes: u32) {
    timed(profile);
    profile.groups.get_mut(group).unwrap().daily_minutes = Some(minutes);
}

/// A daily time of its own for a desktop app of a group.
pub fn app_daily(profile: &mut Profile, group: &str, id: &str, minutes: u32) {
    timed(profile);
    let rule = profile.groups.get_mut(group).unwrap();
    rule.app_minutes.insert(app(id), minutes);
}

pub fn gate(methods: &[Method], wait_minutes: u32) -> Gate {
    Gate {
        methods: methods.iter().copied().collect(),
        wait_minutes,
        confirm: Confirm::Within,
        confirm_minutes: 5,
    }
}

pub fn profile(id: &str, groups: &[&str]) -> Profile {
    Profile {
        id: id.into(),
        name: id.into(),
        groups: rules(groups),
        unlock: Unlock {
            emergency_wait: 60,
            emergency_open: 60,
            gate: gate(&[Method::Wait], 1),
            emergency: false,
        },
        ..Profile::default()
    }
}

pub fn weekly(days: &[Weekday], from: &str, to: &str) -> Weekly {
    Weekly {
        days: days.to_vec(),
        from: time(from),
        to: time(to),
    }
}

pub const WEEK: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];

pub fn session(id: &str, mode: Mode, groups: &[&str], stop: Option<Gate>) -> Session {
    Session {
        id: id.into(),
        name: id.into(),
        icon: ICONS[0].into(),
        mode,
        groups: ids(groups),
        stop,
        devices: Devices::Both,
        on_open: OnOpen::Close,
    }
}
