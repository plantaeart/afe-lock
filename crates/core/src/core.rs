//! The state of one device, its clock, and what each tick tells the platform to do.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Datelike as _, NaiveDate, NaiveDateTime, Weekday};
use serde::{Deserialize, Serialize};

use crate::locks::{SESSION_WARNING, strictest};
use crate::model::*;
use crate::saved::{Saved, stored};
use crate::share::Deed;

/// Seconds between the close request and forcing it.
const FORCE_AFTER: u64 = 10;

/// What is kept for good: replicated between devices and written to backups.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Data {
    pub profiles: BTreeMap<Id, Record<Profile>>,
    pub groups: BTreeMap<Id, Record<Group>>,
    pub sessions: BTreeMap<Id, Record<Session>>,
    /// One-way fingerprints, never the codes.
    pub keys: BTreeMap<Method, Record<String>>,
    pub usage: BTreeMap<Id, Usage>,
    /// When each profile's emergency unlock was last used, UTC seconds.
    pub emergency: BTreeMap<Id, i64>,
}

/// What a daily time is set on: a whole group, or one app of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Timed<'a> {
    Group(&'a str),
    App(&'a App),
}

impl<'a> Timed<'a> {
    /// Its name among the used and unlocked times.
    pub fn key(self) -> Cow<'a, str> {
        match self {
            Self::Group(id) => Cow::Borrowed(id),
            Self::App(app) => Cow::Owned(format!("app:{:?}:{}", app.platform, app.id)),
        }
    }
}

impl Data {
    /// Every daily time a profile sets, with the rule of the group it is set in.
    pub fn times<'a>(
        &'a self,
        profile: &'a Profile,
    ) -> impl Iterator<Item = (Timed<'a>, &'a Rule, u32)> {
        profile
            .groups
            .iter()
            .filter_map(|(id, rule)| {
                let group = self.groups.get(id).filter(|g| !g.deleted)?;
                Some((id, rule, &group.value))
            })
            .flat_map(|(id, rule, group)| {
                let whole = rule.daily_minutes.map(|m| (Timed::Group(id), rule, m));
                let own = rule
                    .app_minutes
                    .iter()
                    .filter(|(app, _)| group.apps.contains(app))
                    .map(move |(app, &m)| (Timed::App(app), rule, m));
                whole.into_iter().chain(own)
            })
    }

    /// The lowest of the daily times set on it by the profiles that count that day.
    pub fn daily_limit(&self, timed: Timed, day: Weekday) -> Option<u32> {
        self.profiles
            .values()
            .filter(|p| !p.deleted && p.value.daily_days.contains(&day))
            .flat_map(|p| self.times(&p.value))
            .filter(|(t, ..)| *t == timed)
            .map(|(.., minutes)| minutes)
            .min()
    }
}

/// The time spent on a group or an app on one date, per device.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Usage {
    pub date: NaiveDate,
    pub by_device: BTreeMap<Id, u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Running {
    pub session: Session,
    pub origin: Id,
    pub started: u64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Pause {
    pub end: u64,
    /// Opened by the emergency unlock: used-up times too.
    #[serde(default)]
    pub all: bool,
}

/// A profile turned off: what was already used up then stays blocked that day.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Off {
    pub date: NaiveDate,
    pub used_up: BTreeSet<Id>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Pending {
    pub ready: u64,
    pub emergency: bool,
}

/// An interval that has begun: it keeps its end whatever the time zone does.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Window {
    pub end_local: NaiveDateTime,
    pub end_utc: i64,
}

/// What is running on this device only.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Live {
    /// Per profile, the run second at which lock now ends.
    pub lock_now: BTreeMap<Id, u64>,
    pub running: BTreeMap<Id, Running>,
    /// Profiles open for some minutes.
    pub pause: BTreeMap<Id, Pause>,
    /// Profiles whose way out was taken, until they are locked again.
    #[serde(default)]
    pub unlocked: BTreeSet<Id>,
    /// Among them, those turned off.
    #[serde(default)]
    pub off: BTreeMap<Id, Off>,
    pub pending: Vec<(Target, Pending)>,
    pub windows: BTreeMap<Id, BTreeMap<NaiveDateTime, Window>>,
    pub front: BTreeSet<String>,
    open: BTreeSet<String>,
    /// Per locked profile, the run second it was first seen locked.
    #[serde(default)]
    pub since: BTreeMap<Id, u64>,
    /// What was done to locks, here and on paired devices, and how many here.
    #[serde(default)]
    pub deeds: Vec<Deed>,
    #[serde(default)]
    pub count: u64,
    /// Per locked open app, the run second at which it is closed or folded.
    grace: BTreeMap<String, u64>,
    warned: BTreeSet<String>,
    /// Which group held which app at the last look: an app new to one has joined the lock
    /// that group may be under. Not saved: after a restart a warning is the safe side.
    #[serde(skip)]
    members: Option<BTreeSet<(Id, String)>>,
}

/// Time as the core believes it: the wall clock only counts when the network sets it
/// or after a restart, and never backwards.
/// shortcut: a clock set by hand after boot is followed at the next restart only.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Clock {
    boot: u64,
    mono: u64,
    pub utc: i64,
    /// Real seconds seen since the first start: durations are measured on this.
    pub run: u64,
    pub offset: i32,
}

/// A point in time, now or a little ahead.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    pub utc: i64,
    pub run: u64,
    pub local: NaiveDateTime,
    pub ahead: u64,
}

/// What is not an item: what runs on this device and the time spent.
#[derive(Serialize, Deserialize)]
struct State {
    live: Live,
    clock: Clock,
    usage: BTreeMap<Id, Usage>,
    emergency: BTreeMap<Id, i64>,
}

pub struct Core {
    pub(crate) config: Config,
    pub(crate) data: Data,
    pub(crate) live: Live,
    pub(crate) clock: Clock,
}

impl Core {
    pub fn new(config: Config, tick: Tick) -> Self {
        Core {
            config,
            data: Data::default(),
            live: Live::default(),
            clock: Clock {
                boot: tick.boot,
                mono: tick.mono,
                utc: tick.utc,
                // Room behind, for what a paired device did before this one was set up.
                run: 1 << 32,
                offset: tick.offset,
            },
        }
    }

    /// Restores what [`Core::save`] gave.
    pub fn load(config: Config, saved: &Saved, tick: Tick) -> Result<Self, Refusal> {
        let state: State = serde_json::from_str(&saved.state).map_err(|_| Refusal::Damaged)?;
        let mut data = Data {
            usage: state.usage,
            emergency: state.emergency,
            ..Data::default()
        };
        for stored in &saved.records {
            stored.put_in(&mut data).ok_or(Refusal::Damaged)?;
        }
        let mut core = Core {
            config,
            data,
            live: state.live,
            clock: state.clock,
        };
        core.advance(tick);
        core.settle();
        Ok(core)
    }

    /// Everything, for the platform to write to disk: each item on its own, and the rest.
    pub fn save(&self) -> Saved {
        self.saved(self.clock)
    }

    /// [`Core::save`] with the clock left at zero: it differs only when there is something new
    /// to keep, however much time has passed.
    pub fn content(&self) -> Saved {
        self.saved(Clock::default())
    }

    fn saved(&self, clock: Clock) -> Saved {
        #[derive(Serialize)]
        struct Borrowed<'a> {
            live: &'a Live,
            clock: Clock,
            usage: &'a BTreeMap<Id, Usage>,
            emergency: &'a BTreeMap<Id, i64>,
        }
        Saved {
            records: stored(&self.data),
            // Maps with string keys and plain values: serializing cannot fail.
            state: serde_json::to_string(&Borrowed {
                live: &self.live,
                clock,
                usage: &self.data.usage,
                emergency: &self.data.emergency,
            })
            .unwrap_or_default(),
        }
    }

    /// Call often (about once a second) and before any other call after time has passed.
    pub fn tick(&mut self, tick: Tick, screen: &Screen) -> Vec<Order> {
        let same_boot = tick.boot == self.clock.boot;
        let passed = self.advance(tick);
        let front = if screen.locked {
            BTreeSet::new()
        } else {
            screen.front.clone()
        };
        // Counted only for what was in front at both ends: a sleeping device adds nothing.
        if same_boot {
            let stayed: Vec<App> = front
                .intersection(&self.live.front)
                .map(|id| App {
                    platform: self.config.platform,
                    id: id.clone(),
                })
                .collect();
            self.count(&stayed, passed);
        }
        self.live.front = front;
        self.settle();
        self.orders(screen)
    }

    /// Moves the clock and returns the real seconds that passed.
    fn advance(&mut self, tick: Tick) -> u64 {
        let clock = &mut self.clock;
        let same_boot = tick.boot == clock.boot;
        let passed = if same_boot {
            tick.mono.saturating_sub(clock.mono)
        } else {
            u64::try_from(tick.utc - clock.utc).unwrap_or(0)
        };
        clock.utc = if tick.synced {
            tick.utc
        } else if same_boot {
            clock.utc.saturating_add_unsigned(passed)
        } else {
            clock.utc.max(tick.utc)
        };
        clock.run += passed;
        clock.boot = tick.boot;
        clock.mono = tick.mono;
        clock.offset = tick.offset;
        passed
    }

    /// Each group and app with a daily time gets the seconds once, however many of the
    /// group's apps run or profiles time it.
    fn count(&mut self, apps: &[App], seconds: u64) {
        let today = self.moment(0).local.date();
        let running: BTreeSet<String> = self
            .profiles()
            .flat_map(|p| self.data.times(p))
            .filter(|(timed, ..)| match *timed {
                Timed::Group(id) => self
                    .live_group(id)
                    .is_some_and(|g| apps.iter().any(|a| g.apps.contains(a))),
                Timed::App(app) => apps.contains(app),
            })
            .map(|(timed, ..)| timed.key().into_owned())
            .collect();
        for key in running {
            let usage = self.data.usage.entry(key).or_default();
            if today > usage.date {
                *usage = Usage {
                    date: today,
                    by_device: BTreeMap::new(),
                };
            }
            *usage
                .by_device
                .entry(self.config.device.clone())
                .or_default() += seconds;
        }
    }

    /// Drops what has ended and records the intervals that have begun.
    pub(crate) fn settle(&mut self) {
        let now = self.moment(0);
        let run = now.run;
        self.live.lock_now.retain(|_, end| *end > run);
        self.live.pause.retain(|_, pause| pause.end > run);
        self.live
            .running
            .retain(|_, running| !finished(&running.session.mode, run - running.started));
        self.remember_windows();
        self.remember_since();
        let mut pending = std::mem::take(&mut self.live.pending);
        pending.retain(|(target, _)| self.is_locked(target));
        self.live.pending = pending;
    }

    fn remember_since(&mut self) {
        let now = self.moment(0);
        let locked: Vec<Id> = self
            .profiles()
            .filter(|p| !self.holds(p, now).is_empty())
            .map(|p| p.id.clone())
            .collect();
        self.live.since.retain(|id, _| locked.contains(id));
        for id in locked {
            self.live.since.entry(id).or_insert(now.run);
        }
    }

    fn orders(&mut self, screen: &Screen) -> Vec<Order> {
        let now = self.moment(0);
        // An app just added to a group gets no warning: the lock it joins was already there.
        let members: BTreeSet<(Id, String)> = self
            .groups()
            .flat_map(|g| g.apps.iter().map(|a| (g.id.clone(), a.id.clone())))
            .collect();
        let joined: BTreeSet<String> = match &self.live.members {
            Some(before) => members
                .difference(before)
                .map(|(_, app)| app.clone())
                .collect(),
            None => BTreeSet::new(),
        };
        self.live.members = Some(members);
        let mut orders = Vec::new();
        for app in &screen.open {
            let action = if let Some((on_open, warning)) = self.choice(app, now) {
                let new = !self.live.open.contains(app);
                let warned = self.live.warned.contains(app);
                let close_at = self.live.grace.entry(app.clone()).or_insert_with(|| {
                    now.run
                        + if new || warned || joined.contains(app) {
                            0
                        } else {
                            warning
                        }
                });
                // A stricter lock joining during the warning shortens it.
                *close_at = (*close_at).min(now.run + warning);
                let close_at = *close_at;
                Some(if now.run < close_at {
                    Action::Warn {
                        closes_in: close_at - now.run,
                    }
                } else if on_open == OnOpen::Fold {
                    Action::Fold
                } else if now.run < close_at + FORCE_AFTER {
                    Action::AskClose
                } else {
                    Action::ForceClose
                })
            } else {
                self.live.grace.remove(app);
                let coming = self.lock_within_warning(app);
                if coming.is_some() {
                    self.live.warned.insert(app.clone());
                } else {
                    self.live.warned.remove(app);
                }
                coming.map(|closes_in| Action::Warn { closes_in })
            };
            if let Some(action) = action {
                orders.push(Order {
                    app: app.clone(),
                    action,
                });
            }
        }
        self.live.grace.retain(|app, _| screen.open.contains(app));
        self.live.warned.retain(|app| screen.open.contains(app));
        self.live.open.clone_from(&screen.open);
        orders
    }

    /// How an open app is dealt with, all its locks together.
    fn choice(&self, app: &str, at: Moment) -> Option<(OnOpen, u64)> {
        self.blockers(app, at)
            .iter()
            .map(|b| (b.on_open, b.warning))
            .reduce(|a, b| (strictest(a.0, b.0), a.1.min(b.1)))
    }

    /// Seconds until a lock begins, if within its warning time.
    fn lock_within_warning(&self, app: &str) -> Option<u64> {
        let profiles = self
            .profiles()
            .flat_map(|p| &p.groups)
            .filter(|(group, _)| self.contains(group, app))
            .map(|(_, rule)| u64::from(rule.warning_minutes) * 60);
        let sessions = self
            .live
            .running
            .values()
            .filter(|r| r.session.groups.iter().any(|g| self.contains(g, app)))
            .map(|_| SESSION_WARNING);
        let horizons: BTreeSet<u64> = profiles
            .chain(sessions)
            .filter(|&warning| warning > 0)
            .collect();
        horizons.into_iter().find_map(|horizon| {
            self.choice(app, self.moment(horizon))?;
            let (mut low, mut high) = (1, horizon);
            while low < high {
                let middle = u64::midpoint(low, high);
                if self.choice(app, self.moment(middle)).is_some() {
                    high = middle;
                } else {
                    low = middle + 1;
                }
            }
            let (_, warning) = self.choice(app, self.moment(low))?;
            (low <= warning).then_some(low)
        })
    }

    pub(crate) fn moment(&self, ahead: u64) -> Moment {
        let utc = self.clock.utc.saturating_add_unsigned(ahead);
        Moment {
            utc,
            run: self.clock.run + ahead,
            local: DateTime::from_timestamp(utc + i64::from(self.clock.offset), 0)
                .unwrap_or_default()
                .naive_utc(),
            ahead,
        }
    }

    pub(crate) fn utc_of(&self, local: NaiveDateTime) -> i64 {
        local.and_utc().timestamp() - i64::from(self.clock.offset)
    }

    /// Whether an app is blocked now, and until when.
    pub fn block(&self, app: &str) -> Option<Block> {
        let now = self.moment(0);
        let mut blockers = self.blockers(app, now);
        if blockers.is_empty() {
            return None;
        }
        let messages = blockers
            .iter()
            .filter_map(|b| b.message.map(str::to_owned))
            .collect();
        let unlockable = blockers.iter().any(|b| b.way_out);
        let mut free_at = None;
        // Locks can chain: follow them to the first free moment.
        for _ in 0..1000 {
            let Some(end) = blockers
                .iter()
                .map(|b| b.until)
                .try_fold(0, |end, until| until.map(|u| u.max(end)))
            else {
                return Some(Block {
                    free_at: None,
                    messages,
                    unlockable,
                });
            };
            free_at = Some(end);
            let ahead = u64::try_from(end - now.utc).unwrap_or(0);
            blockers = self.blockers(app, self.moment(ahead));
            if blockers.is_empty() {
                break;
            }
        }
        Some(Block {
            free_at,
            messages,
            unlockable,
        })
    }

    /// The apps of `platform` blocked now, and when the last of them is free: `None` when one
    /// is until its session is stopped, or when none is.
    pub fn blocked_now(&self, platform: Platform) -> (BTreeSet<&str>, Option<i64>) {
        let mut apps: BTreeSet<&str> = self
            .groups()
            .flat_map(|group| &group.apps)
            .filter(|app| app.platform == platform)
            .map(|app| app.id.as_str())
            .collect();
        let mut until = Some(0);
        apps.retain(|app| {
            let block = self.block(app);
            if let Some(block) = &block {
                until = until.zip(block.free_at).map(|(a, b)| a.max(b));
            }
            block.is_some()
        });
        let until = until.filter(|_| !apps.is_empty());
        (apps, until)
    }

    /// The names of the profiles that hold any of these apps now.
    pub fn holding(&self, apps: &BTreeSet<&str>) -> BTreeSet<&str> {
        let now = self.moment(0);
        apps.iter()
            .flat_map(|app| self.blockers(app, now))
            .filter(|blocker| !blocker.session)
            .map(|blocker| blocker.name)
            .collect()
    }

    /// The names of the profiles and focus sessions an app is warned for: those that hold it
    /// now, else those that will in `ahead` seconds.
    pub fn warned_by(&self, app: &str, ahead: u64) -> BTreeSet<&str> {
        let mut blockers = self.blockers(app, self.moment(0));
        if blockers.is_empty() {
            blockers = self.blockers(app, self.moment(ahead));
        }
        blockers.into_iter().map(|blocker| blocker.name).collect()
    }

    /// The profiles with apps of this device whose set hours start within their longest
    /// warning, with when they do, UTC seconds.
    pub fn locking_soon(&self) -> Vec<(&str, i64)> {
        let now = self.moment(0);
        self.profiles()
            .filter(|profile| self.holds(profile, now).is_empty())
            .filter_map(|profile| {
                let warning = profile
                    .groups
                    .iter()
                    .filter(|(group, _)| {
                        self.live_group(group).is_some_and(|g| {
                            g.apps.iter().any(|a| a.platform == self.config.platform)
                        })
                    })
                    .map(|(_, rule)| u64::from(rule.warning_minutes) * 60)
                    .max()?;
                let at = self.moment(warning);
                let (start, _) = self.intervals(profile, at).into_iter().min()?;
                let start = self.utc_of(start);
                // A profile turned off for the day does not hold at that hour.
                let ahead = u64::try_from(start - now.utc).ok()?;
                (!self.holds(profile, self.moment(ahead)).is_empty())
                    .then_some((profile.name.as_str(), start))
            })
            .collect()
    }

    /// The time as this device counts it, UTC seconds: ahead of nothing a clock set by
    /// hand says.
    pub fn now(&self) -> i64 {
        self.clock.utc
    }

    pub fn group(&self, id: &str) -> Option<&Record<Group>> {
        self.data.groups.get(id)
    }

    pub fn profile(&self, id: &str) -> Option<&Record<Profile>> {
        self.data.profiles.get(id)
    }

    pub fn saved_session(&self, id: &str) -> Option<&Record<Session>> {
        self.data.sessions.get(id)
    }

    pub fn groups(&self) -> impl Iterator<Item = &Group> {
        live(&self.data.groups)
    }

    pub fn profiles(&self) -> impl Iterator<Item = &Profile> {
        live(&self.data.profiles)
    }

    pub fn saved_sessions(&self) -> impl Iterator<Item = &Session> {
        live(&self.data.sessions)
    }

    pub fn running_sessions(&self) -> impl Iterator<Item = &Session> {
        self.live.running.values().map(|r| &r.session)
    }

    /// Seconds left today on a group that a profile gives a daily time.
    pub fn time_left(&self, group: &str) -> Option<u64> {
        self.left(Timed::Group(group))
    }

    /// Seconds left today on an app that a profile gives a daily time of its own.
    pub fn app_time_left(&self, app: &App) -> Option<u64> {
        self.left(Timed::App(app))
    }

    fn left(&self, timed: Timed) -> Option<u64> {
        let today = self.moment(0).local.weekday();
        let limit = u64::from(self.data.daily_limit(timed, today)?) * 60;
        Some(limit.saturating_sub(self.used(&timed.key(), self.moment(0))))
    }

    /// Time another device spent on a group, as replicated: the total for that date.
    pub fn add_usage(&mut self, group: &str, device: &str, date: NaiveDate, seconds: u64) {
        let usage = self.data.usage.entry(group.to_owned()).or_default();
        if date > usage.date {
            *usage = Usage {
                date,
                by_device: BTreeMap::new(),
            };
        }
        if date == usage.date {
            let total = usage.by_device.entry(device.to_owned()).or_default();
            *total = (*total).max(seconds);
        }
    }

    /// Seconds a focus session has been running.
    pub fn session_elapsed(&self, id: &str) -> Option<u64> {
        let running = self.live.running.get(id)?;
        Some(self.clock.run - running.started)
    }
}

/// The items that are not deleted.
fn live<T>(records: &BTreeMap<Id, Record<T>>) -> impl Iterator<Item = &T> {
    records.values().filter(|r| !r.deleted).map(|r| &r.value)
}

pub(crate) fn finished(mode: &Mode, elapsed: u64) -> bool {
    length(mode).is_some_and(|length| elapsed >= length)
}

/// The whole duration of a session in seconds; a stopwatch has none.
pub(crate) fn length(mode: &Mode) -> Option<u64> {
    match *mode {
        Mode::Timer { minutes } => Some(u64::from(minutes) * 60),
        Mode::Pomodoro {
            work,
            short_break,
            long_break,
            rounds,
        } => {
            let breaks = u64::from(rounds.saturating_sub(1));
            let long = breaks / 4;
            Some(
                (u64::from(rounds) * u64::from(work)
                    + (breaks - long) * u64::from(short_break)
                    + long * u64::from(long_break))
                    * 60,
            )
        }
        Mode::Stopwatch => None,
    }
}
