//! The words of the specs as data: what the user sets up, what a platform reports and what it is told.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::RangeInclusive;

use chrono::{NaiveDateTime, NaiveTime, Weekday};
use serde::{Deserialize, Serialize};

/// A stable id chosen by the caller, unique across devices.
pub type Id = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Platform {
    Desktop,
    Phone,
}

/// An app as one kind of device knows it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct App {
    pub platform: Platform,
    pub id: String,
}

/// The icons a group or a profile can have, each with a drawing in `assets/icons`.
pub const ICONS: [&str; 40] = [
    "gamepad-2",
    "message-circle",
    "play",
    "music",
    "users",
    "shopping-bag",
    "newspaper",
    "mail",
    "tv",
    "camera",
    "globe",
    "book-open",
    "briefcase",
    "code",
    "dumbbell",
    "moon",
    "heart",
    "dices",
    "wallet",
    "headphones",
    "smartphone",
    "film",
    "trophy",
    "football",
    "rocket",
    "brain",
    "coffee",
    "pizza",
    "plane",
    "car",
    "bed",
    "sun",
    "leaf",
    "flame",
    "palette",
    "graduation-cap",
    "chart",
    "bell",
    "paw",
    "star",
];

/// Apps to reuse; how they lock is said by each profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub id: Id,
    pub name: String,
    /// One of [`ICONS`].
    pub icon: String,
    pub apps: BTreeSet<App>,
}

impl Default for Group {
    fn default() -> Self {
        Group {
            id: Id::new(),
            name: String::new(),
            icon: ICONS[0].into(),
            apps: BTreeSet::new(),
        }
    }
}

/// What a daily time can be, in minutes.
pub const DAILY_MINUTES: RangeInclusive<u32> = 1..=24 * 60;

/// How a profile locks one of its groups.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub daily_minutes: Option<u32>,
    pub on_open: OnOpen,
    /// How long an open app is warned before it is closed or folded; 0 acts at once.
    pub warning_minutes: u32,
    /// Apps of the group with a daily time of their own, on top of the group's.
    #[serde(with = "pairs")]
    pub app_minutes: BTreeMap<App, u32>,
}

/// JSON keys are text only: a map keyed by app is written as a list.
mod pairs {
    use super::{App, BTreeMap};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(map: &BTreeMap<App, u32>, to: S) -> Result<S::Ok, S::Error> {
        to.collect_seq(map)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<App, u32>, D::Error> {
        Ok(Vec::<(App, u32)>::deserialize(from)?.into_iter().collect())
    }
}

impl Default for Rule {
    fn default() -> Self {
        Rule {
            daily_minutes: None,
            on_open: OnOpen::Close,
            warning_minutes: 1,
            app_minutes: BTreeMap::new(),
        }
    }
}

/// An interval on chosen weekdays; an end earlier than the start runs into the next day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weekly {
    pub days: Vec<Weekday>,
    pub from: NaiveTime,
    pub to: NaiveTime,
}

/// A one-off interval between two local moments.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dated {
    pub from: NaiveDateTime,
    pub to: NaiveDateTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Method {
    Wait,
    Code,
    Barcode,
    Nfc,
}

/// How long a finished wait can be confirmed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Confirm {
    /// Within the gate's `confirm_minutes`.
    #[default]
    #[serde(rename = "WithinFiveMinutes")]
    Within,
    UntilLockEnds,
}

/// The friction chosen beforehand: which methods open, and how waiting works.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gate {
    pub methods: BTreeSet<Method>,
    pub wait_minutes: u32,
    pub confirm: Confirm,
    #[serde(default = "default_confirm_minutes")]
    pub confirm_minutes: u32,
}

fn default_confirm_minutes() -> u32 {
    5
}

impl Default for Gate {
    fn default() -> Self {
        Gate {
            methods: BTreeSet::new(),
            wait_minutes: 0,
            confirm: Confirm::default(),
            confirm_minutes: default_confirm_minutes(),
        }
    }
}

/// The waits and open times the emergency unlock can have, in minutes.
pub const EMERGENCY_MINUTES: [u32; 3] = [20, 30, 60];

fn an_hour() -> u32 {
    60
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unlock {
    pub gate: Gate,
    pub emergency: bool,
    /// Minutes between asking for the emergency unlock and confirming it.
    #[serde(default = "an_hour")]
    pub emergency_wait: u32,
    /// Minutes everything then stays open.
    #[serde(default = "an_hour")]
    pub emergency_open: u32,
}

impl Default for Unlock {
    fn default() -> Self {
        Unlock {
            gate: Gate::default(),
            emergency: false,
            emergency_wait: an_hour(),
            emergency_open: an_hour(),
        }
    }
}

/// What a lock does to an open app of a group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnOpen {
    #[default]
    Close,
    /// Out of the way (minimised, or covered on a phone) but still running.
    Fold,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Strength {
    #[default]
    Medium,
    Hard,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: Id,
    pub name: String,
    /// One of [`ICONS`].
    pub icon: String,
    pub groups: BTreeMap<Id, Rule>,
    /// The days a Daily time profile counts on. Without any, it is a Schedule profile.
    #[serde(default)]
    pub daily_days: Vec<Weekday>,
    pub weekly: Vec<Weekly>,
    pub dated: Vec<Dated>,
    pub unlock: Unlock,
    pub strength: Strength,
    pub message: Option<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            id: Id::new(),
            name: String::new(),
            icon: ICONS[0].into(),
            groups: BTreeMap::new(),
            daily_days: Vec::new(),
            weekly: Vec::new(),
            dated: Vec::new(),
            unlock: Unlock::default(),
            strength: Strength::default(),
            message: None,
        }
    }
}

/// The week, Monday first.
pub const EVERY_DAY: [Weekday; 7] = {
    use Weekday::{Fri, Mon, Sat, Sun, Thu, Tue, Wed};
    [Mon, Tue, Wed, Thu, Fri, Sat, Sun]
};

impl Profile {
    /// Whether it limits the time used on its days, rather than locking at set hours.
    pub fn is_daily(&self) -> bool {
        !self.daily_days.is_empty()
    }

    /// Gives a profile saved before the two types one of them: daily times alone count
    /// every day, and beside hours they are dropped.
    pub(crate) fn settle(&mut self) {
        if self.is_daily() || !self.groups.values().any(Rule::is_timed) {
            return;
        }
        if self.weekly.is_empty() && self.dated.is_empty() {
            self.daily_days = EVERY_DAY.to_vec();
        } else {
            for rule in self.groups.values_mut() {
                rule.daily_minutes = None;
                rule.app_minutes.clear();
            }
        }
    }
}

impl Rule {
    /// Whether it sets a daily time, on the group or on one of its apps.
    pub fn is_timed(&self) -> bool {
        self.daily_minutes.is_some() || !self.app_minutes.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Timer {
        minutes: u32,
    },
    Pomodoro {
        work: u32,
        short_break: u32,
        /// Taken instead of the short break after every fourth work period.
        long_break: u32,
        rounds: u32,
    },
    Stopwatch,
}

impl Mode {
    pub const POMODORO: Mode = Mode::Pomodoro {
        work: 25,
        short_break: 5,
        long_break: 15,
        rounds: 4,
    };
}

/// Which devices a focus session blocks, seen from the one that started it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Devices {
    This,
    Other,
    Both,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: Id,
    pub name: String,
    /// One of [`ICONS`].
    pub icon: String,
    pub mode: Mode,
    pub groups: BTreeSet<Id>,
    /// `None`: stops freely.
    pub stop: Option<Gate>,
    pub devices: Devices,
    /// What happens to its open apps, after a 1 minute warning.
    pub on_open: OnOpen,
}

/// A stored item with what replication needs: when it changed and whether it was deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record<T> {
    pub changed: i64,
    pub deleted: bool,
    pub value: T,
}

/// What the platform knows about time. The core never reads a clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tick {
    /// Wall clock, seconds since 1970 UTC.
    pub utc: i64,
    /// Local time zone: seconds to add to UTC.
    pub offset: i32,
    /// Changes at every restart of the device.
    pub boot: u64,
    /// Seconds of real time since that restart, sleep included.
    pub mono: u64,
    /// The wall clock is set by the network, not by hand.
    pub synced: bool,
}

/// What is on the screen; app ids are those of this device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    pub open: BTreeSet<String>,
    /// The apps whose time counts now: the one in front and what started it.
    pub front: BTreeSet<String>,
    pub locked: bool,
}

/// What the platform does with an open app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Warn { closes_in: u64 },
    AskClose,
    ForceClose,
    Fold,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub app: String,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// UTC seconds; `None` only for a stopwatch, which the user can stop at any time.
    pub free_at: Option<i64>,
    pub messages: Vec<String>,
    /// At least one of the locks on it has a way out.
    pub unlockable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// An unlock method needs an object the user can lose.
    LosingTheObjectCanStopUnlocking,
}

/// What an unlock is aimed at.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Target {
    Profile(Id),
    Session(Id),
}

/// The minutes an unlockable profile can be opened for.
pub const OPEN_MINUTES: [u32; 3] = [5, 15, 30];

/// What the user does with an unlockable profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    /// One of [`OPEN_MINUTES`].
    Minutes(u32),
    /// The profile locks nothing until it is locked again.
    Off,
}

/// Which device the core runs on, and the apps it must never block.
#[derive(Clone, Debug)]
pub struct Config {
    pub device: Id,
    pub platform: Platform,
    /// Phone dialer, home screen or desktop shell, system settings and afe-lock itself.
    pub protected: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unknown,
    NoGroup,
    NoApp,
    UnknownIcon,
    GroupInUse,
    Locked,
    NoFreeHour,
    NoDuration,
    DailyTimeOutOfRange,
    GroupWithoutDailyTime,
    DailyTimeInSchedule,
    HoursInDailyProfile,
    UsedUp,
    WarningTooLong,
    IntervalHasNoEnd,
    NeedsConfirmation,
    NotLocked,
    MethodNotAllowed,
    WrongKey,
    RandomTag,
    NotYet,
    TooLate,
    EmergencyAlreadyUsed,
    NotABackup,
    NewerBackup,
    Damaged,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unknown => "this item no longer exists",
            Self::NoGroup => "a profile or session needs at least one group",
            Self::NoApp => "a group needs at least one app",
            Self::UnknownIcon => "this is not one of the icons",
            Self::GroupInUse => "a profile uses this group",
            Self::Locked => "this cannot be made looser while a lock runs",
            Self::NoFreeHour => "an app would have no free hour in the week",
            Self::NoDuration => "the duration must end",
            Self::DailyTimeOutOfRange => "a daily time is from 1 minute to 24 hours",
            Self::GroupWithoutDailyTime => "give each group a daily time",
            Self::DailyTimeInSchedule => "a schedule profile has no daily times",
            Self::HoursInDailyProfile => "a daily time profile has no hours",
            Self::UsedUp => "a used-up daily time stays locked until midnight",
            Self::WarningTooLong => "a warning is at most 10 minutes",
            Self::IntervalHasNoEnd => "the interval does not end after it starts",
            Self::NeedsConfirmation => "longer than 24 hours: confirm first",
            Self::NotLocked => "nothing is locked",
            Self::MethodNotAllowed => "this unlock method is not enabled",
            Self::WrongKey => "this is not the registered key",
            Self::RandomTag => "this tag gives a new number each time: choose another",
            Self::NotYet => "the wait is not over",
            Self::TooLate => "the time to confirm has passed: ask again",
            Self::EmergencyAlreadyUsed => "the emergency unlock was used in the last 7 days",
            Self::NotABackup => "this is not an AFE lock backup, or it is damaged",
            Self::NewerBackup => "this backup comes from a newer version",
            Self::Damaged => "the saved data is damaged",
        })
    }
}

impl std::error::Error for Refusal {}
