//! A simulated device: a clock the test moves by hand, and a screen with fake apps.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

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
    pub fn group(&mut self, id: &str, apps: &[&str], daily_minutes: Option<u32>) {
        self.core
            .save_group(group(id, apps, daily_minutes))
            .unwrap();
    }

    /// A profile on those groups, with the wait method (1 minute) and 15 minute unlocks.
    pub fn profile(&mut self, id: &str, groups: &[&str]) {
        self.core.save_profile(profile(id, groups)).unwrap();
    }

    /// Waits out the profile's wait method and confirms.
    pub fn unlock(&mut self, id: &str, until: Until) {
        let target = Target::Profile(id.into());
        self.core.request(&target, false).unwrap();
        self.minutes(1);
        self.core.confirm(&target, until).unwrap();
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

pub fn group(id: &str, apps: &[&str], daily_minutes: Option<u32>) -> Group {
    Group {
        id: id.into(),
        name: id.into(),
        apps: apps.iter().map(|a| app(a)).collect(),
        daily_minutes,
        ..Group::default()
    }
}

pub fn ids(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

pub fn gate(methods: &[Method], wait_minutes: u32) -> Gate {
    Gate {
        methods: methods.iter().copied().collect(),
        wait_minutes,
        confirm: Confirm::WithinFiveMinutes,
    }
}

pub fn profile(id: &str, groups: &[&str]) -> Profile {
    Profile {
        id: id.into(),
        name: id.into(),
        groups: ids(groups),
        unlock: Unlock {
            gate: gate(&[Method::Wait], 1),
            minutes: 15,
            emergency: false,
            used_time_final: false,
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
        mode,
        groups: ids(groups),
        stop,
        devices: Devices::Both,
    }
}
