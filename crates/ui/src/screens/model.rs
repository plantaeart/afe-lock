//! What the screens show, and what they ask for.

use std::collections::BTreeSet;
use std::path::PathBuf;

use afe_lock_core::{
    App, AppKind, Choice, EVERY_DAY, Group, Id, Language, Method, Platform, Profile, Session,
    Target, tr,
};
use chrono::{Datelike as _, Local, NaiveTime};

use crate::complex::{AppFace, AppView};
use crate::design::Look;
pub use afe_lock_core::Update;

/// An app that can be put in a group.
#[derive(Clone, Debug)]
pub struct AppItem {
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub open: bool,
    pub icon: Option<PathBuf>,
    /// The paired device that has it; `None` for this one.
    pub device: Option<String>,
    /// Neither this device nor a paired one has it.
    pub away: bool,
    /// Its icon is on its way.
    pub coming: bool,
    /// What it is mostly used for, for the ready-made Focus.
    pub kind: Option<AppKind>,
}

/// The icons of a paired device on their way here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Syncing {
    pub device: String,
    pub got: usize,
    pub total: usize,
    /// It has gone quiet.
    pub waiting: bool,
}

impl AppItem {
    pub fn is(&self, app: &App) -> bool {
        self.platform == app.platform && self.id == app.id
    }

    /// Its name, with its device's when it is another.
    pub fn label(&self) -> String {
        match &self.device {
            Some(device) => format!("{} · {device}", self.name),
            None => self.name.clone(),
        }
    }
}

/// A paired device.
#[derive(Clone, Debug)]
pub struct Paired {
    pub id: String,
    pub name: String,
    pub platform: Platform,
    pub brand: String,
    pub model: String,
    /// The version of afe-lock it runs.
    pub version: String,
}

/// An hour of the day, as the user chose to read it.
pub fn hour_words(time: NaiveTime, twelve: bool) -> String {
    let format = if twelve { "%-I:%M %p" } else { "%H:%M" };
    time.format(format).to_string()
}

/// The hour as its field holds it: on a 12 hour clock AM or PM is picked beside it.
pub fn hour_digits(time: NaiveTime, twelve: bool) -> String {
    let format = if twelve { "%-I:%M" } else { "%H:%M" };
    time.format(format).to_string()
}

/// A typed hour, on either clock: `21:00`, `9:00 pm`, `9pm`.
pub fn parse_hour(text: &str) -> Option<NaiveTime> {
    let text = text.trim().to_ascii_uppercase().replace(' ', "");
    let Some(before) = text.strip_suffix("AM").or_else(|| text.strip_suffix("PM")) else {
        return NaiveTime::parse_from_str(&text, "%H:%M").ok();
    };
    let full = if before.contains(':') {
        text
    } else {
        format!("{before}:00{}", &text[before.len()..])
    };
    NaiveTime::parse_from_str(&full, "%I:%M%p").ok()
}

/// Whether an hour can still come of what is in a field: each digit is refused as it is
/// typed, wherever in the field.
pub fn hour_possible(text: &str, twelve: bool) -> bool {
    let text = text.trim_end_matches(['a', 'A', 'p', 'P', 'm', 'M', ' ']);
    let (hours, minutes) = match text.split_once(':') {
        Some(split) => split,
        None if text.len() <= 2 => (text, ""),
        None if text.len() <= 4 && text.is_char_boundary(2) => text.split_at(2),
        None => return false,
    };
    let within = |part: &str, most: u32| {
        part.len() <= 2
            && part.bytes().all(|b| b.is_ascii_digit())
            && part.parse().map_or(part.is_empty(), |n: u32| n <= most)
    };
    within(hours, if twelve { 12 } else { 23 }) && within(minutes, 59)
}

/// What an hour typed at the end of its field becomes: `19` reads `19:`, `7` reads `07:`. On
/// a 12 hour clock `a` or `p` also picks AM or PM, `Some(true)` being PM.
pub fn mask_hour(typed: &str, twelve: bool) -> (String, Option<bool>) {
    let digits = |part: &str| {
        part.chars()
            .filter(char::is_ascii_digit)
            .collect::<String>()
    };
    let (hours, mut minutes) = match typed.split_once(':') {
        Some((hours, minutes)) => (digits(hours), digits(minutes)),
        None => {
            let mut all = digits(typed);
            // A first digit that can start no two digit hour is the hour.
            if all.starts_with(|c| c > if twelve { '1' } else { '2' }) {
                all.insert(0, '0');
            }
            if all.len() < 2 && (all.is_empty() || half_of(typed, twelve).is_none()) {
                return (all, None);
            }
            let minutes = all.split_off(all.len().min(2));
            (all, minutes)
        }
    };
    let half = half_of(typed, twelve);
    if hours.is_empty() {
        return (typed.to_owned(), None);
    }
    // `9p` is nine in the evening, sharp.
    if half.is_some() && minutes.is_empty() {
        minutes.push_str("00");
    }
    (format!("{hours:0>2}:{minutes}"), half)
}

fn half_of(typed: &str, twelve: bool) -> Option<bool> {
    let letter = typed
        .chars()
        .find(|c| twelve && matches!(c, 'a' | 'A' | 'p' | 'P'))?;
    Some(matches!(letter, 'p' | 'P'))
}

/// How a running lock can be left.
#[derive(Clone, Debug)]
pub enum Way {
    /// Only its end unlocks it.
    None,
    /// Stops at once: a focus session started that way.
    Free,
    /// Ways that can be asked for now.
    Ask {
        wait: bool,
        /// A phone's ways: the barcode, the NFC tag.
        scan: bool,
        tap: bool,
        /// `None`: not offered. `Some(Some(when))`: used, back at `when`.
        emergency: Option<Option<String>>,
    },
    Waiting {
        left: u64,
        part: f32,
        emergency: bool,
    },
    /// The wait is over; confirm within `left` seconds, or until the lock ends.
    Ready { left: Option<u64> },
    /// Confirmed: still locked, until the user picks how long to open it.
    Unlockable,
}

/// A profile that is locked now.
#[derive(Clone, Debug)]
pub struct Lock {
    pub profile: Id,
    pub name: String,
    pub apps: Vec<AppFace>,
    /// The hour it ends.
    pub until: String,
    /// The time left, in words.
    pub left: String,
    /// What is left of it, from 1 down to 0.
    pub part: f32,
    pub way: Way,
    /// Unlocked for some minutes: it is still a locked profile, shown as unlocked.
    pub paused: bool,
    /// Only used-up daily times lock it.
    pub used_up: bool,
}

/// How a profile that does not hold its apps now was left.
#[derive(Clone, Debug)]
pub enum Opening {
    /// Open until this hour, with the seconds left and what part of it that is, 1 to 0.
    Until { hour: String, left: u64, part: f32 },
    /// Turned off until it is locked again.
    Off,
    /// Confirmed, and nothing is locked now: the next lock will let the user choose.
    Unlockable,
}

/// A profile that was unlocked and is not holding its apps.
#[derive(Clone, Debug)]
pub struct Unlocked {
    pub profile: Id,
    pub name: String,
    pub state: Opening,
}

/// Why something is refused, as a sentence on screen.
pub fn said(refusal: impl std::fmt::Display) -> String {
    let text = refusal.to_string();
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// What is left today of a daily time, of a group or of one app of it.
#[derive(Clone, Debug)]
pub struct Daily {
    pub group: Id,
    /// The app's id when the time is its own.
    pub app: Option<String>,
    pub left: u32,
    pub limit: u32,
}

/// When a profile that is free now locks next, in words.
#[derive(Clone, Debug)]
pub struct Next {
    pub profile: Id,
    pub at: String,
}

/// The focus session that is running.
#[derive(Clone, Debug)]
pub struct Running {
    pub session: Session,
    pub time: String,
    pub part: f32,
    pub status: String,
    pub way: Way,
}

/// What a phone must be allowed to do before afe-lock works there (S-AND-005).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Permission {
    /// To know which app is in front, and to leave it.
    Accessibility,
    /// To keep running while a lock does.
    Battery,
    /// What some brands add: to be started again after the phone closed it.
    Startup,
}

/// The phone's maker, where its menus have been written down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brand {
    OnePlus,
    Samsung,
    #[default]
    Other,
}

/// A locked app a phone has just left, for its block screen (S-AND-002).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub name: String,
    /// When it is free, in words.
    pub free: String,
    pub message: Option<String>,
    pub unlockable: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    /// A newer release, once looked for.
    pub update: Option<Update>,
    /// The screens are on a phone.
    pub phone: bool,
    pub brand: Brand,
    /// The phone's Android API level.
    pub android: u32,
    /// What the phone cannot tell and the user has not said is done.
    pub unsure: Vec<Permission>,
    /// Permissions the phone has not given, the most needed first.
    pub missing: Vec<Permission>,
    pub blocked: Option<Notice>,
    /// The objects registered on a phone.
    pub keys: BTreeSet<Method>,
    pub apps: Vec<AppItem>,
    pub devices: Vec<Paired>,
    /// The pairing code on show, as its QR holds it.
    pub code: Option<String>,
    /// What removing the paired device would take away from here.
    pub unpairing: Vec<String>,
    pub sync: Option<Syncing>,
    /// A phone that may not use the local network: it reaches a computer the long way.
    pub local_off: bool,
    /// Hours are read on a 12 hour clock.
    pub twelve: bool,
    /// The language chosen in Settings.
    pub language: Language,
    pub groups: Vec<Group>,
    pub profiles: Vec<Profile>,
    pub locks: Vec<Lock>,
    pub open: Vec<Unlocked>,
    /// Groups a running lock holds: apps cannot be taken out of them.
    pub held: BTreeSet<Id>,
    pub daily: Vec<Daily>,
    /// Soonest first.
    pub next: Vec<Next>,
    pub saved: Vec<Session>,
    pub running: Option<Running>,
    pub look: Look,
    /// How apps are listed when they are picked.
    pub view: AppView,
    /// No service answers: nothing can be shown or changed.
    pub offline: bool,
    /// What the user has to know, such as data that could not be saved.
    pub notices: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Action {
    LockNow {
        profile: Id,
        minutes: u32,
    },
    Ask {
        target: Target,
        emergency: bool,
    },
    /// Ends a wait: a profile becomes unlockable, a Focus stops.
    Confirm {
        target: Target,
    },
    /// Gives a wait up: the lock stays.
    Withdraw {
        target: Target,
    },
    /// Opens an unlockable profile.
    Open {
        profile: Id,
        choice: Choice,
    },
    Relock(Id),
    /// What a paired device is called here; empty for its own name.
    Rename {
        id: String,
        name: String,
    },
    /// Reads hours on a 12 or 24 hour clock.
    SetHours {
        twelve: bool,
    },
    SaveGroup(Group),
    DeleteGroup(Id),
    SaveProfile(Profile),
    DeleteProfile(Id),
    Start(Session),
    Stop(Id),
    Save(Session),
    Forget(Id),
    SetLook(Look),
    SetView(AppView),
    SetLanguage(Language),
    /// Writes a backup of everything to this file.
    Export(PathBuf),
    Import(PathBuf),
    /// Starts the service when none answers.
    StartService,
    /// Reads an object with the phone: without a target to register it, with one to
    /// unlock it.
    ReadKey {
        method: Method,
        target: Option<Target>,
    },
    RemoveKey(Method),
    /// Shows a code for a phone to pair with, or takes it away.
    Pair,
    CancelPair,
    /// Reads a computer's code with the phone's camera and pairs with it.
    ScanCode,
    Unpair(String),
    /// Asks the phone for a permission.
    Allow(Permission),
    /// Asks the phone for its local network, which only makes sharing faster.
    AllowLocalNetwork,
    /// Opens the phone's page where the local network is turned off again.
    StopLocalNetwork,
    /// Closes the block screen, with `leave` also afe-lock itself.
    CloseBlock {
        leave: bool,
    },
    /// Asks whether a newer release is out.
    CheckUpdate,
    /// Installs it, or on a phone opens what installs it.
    Update,
    /// Starts the app again, as the version just installed.
    Restart,
}

impl Model {
    /// What a profile just saved does now, in a sentence.
    pub fn after_saving(&self, profile: &str) -> String {
        let lock = self.locks.iter().find(|l| l.profile == profile);
        let saved = self.profiles.iter().find(|p| p.id == profile);
        let now = if let Some(lock) = lock {
            tr!("model.locked_until", until = lock.until)
        } else if let Some(daily) = saved.filter(|p| p.is_daily()) {
            let today = Local::now().weekday();
            // The week from today on: the first day it counts.
            let next = EVERY_DAY
                .into_iter()
                .cycle()
                .skip(today.num_days_from_monday() as usize)
                .take(7)
                .find(|day| daily.daily_days.contains(day));
            match next {
                Some(day) if day != today => {
                    tr!("model.counts_from", day = afe_lock_core::words::day(day))
                }
                _ => tr!("model.counting_today").to_owned(),
            }
        } else if let Some(next) = self.next.iter().find(|n| n.profile == profile) {
            tr!("model.starts", at = next.at)
        } else {
            tr!("model.lock_now_only").to_owned()
        };
        tr!("model.saved", now = now)
    }
}

/// Where the screens get their data: the service, or made-up data for a preview.
pub trait Backend: 'static {
    fn model(&self) -> Model;
    /// An id for a new item of this kind, that no saved one has.
    fn new_id(&mut self, kind: &str) -> String;
    /// Done, with something to say about it, or refused with the reason.
    fn run(&mut self, action: Action) -> Result<Option<String>, String>;
    /// Called once a second.
    fn tick(&mut self) {}
}
