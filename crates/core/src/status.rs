//! What a window is told about the locks, without any rule of its own (S-UI-003).

use chrono::Datelike;
use serde::{Deserialize, Serialize};

use crate::core::{Core, Moment, Timed};
use crate::model::*;
use crate::unlock::EMERGENCY_EVERY_SECONDS;

/// A profile as it stands now. Times are UTC seconds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// When what holds it now ends; `None` when nothing does.
    pub locked_until: Option<i64>,
    /// Since when it has been locked without a break, as far as this device saw.
    pub locked_since: Option<i64>,
    /// Only used-up daily times hold it: no unlock method applies, the emergency one does.
    pub used_up_only: bool,
    /// When the emergency unlock can be used again; `None` when it can now.
    pub emergency_back: Option<i64>,
    /// Its way out was taken: apps stay blocked until [`Core::open`] is called.
    /// False while it is open or off.
    pub unlockable: bool,
    /// It is unlocked for now.
    pub open: Option<Opened>,
    /// When its next interval starts.
    pub next_start: Option<i64>,
}

/// Until when an unlocked profile stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opened {
    Until(i64),
    /// Only after an emergency unlock.
    UntilNextLock,
    /// Turned off until it is locked again.
    Off,
}

/// Where the wait asked for to unlock a profile or stop a session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    /// Seconds before it can be confirmed.
    Waiting { left: u64, emergency: bool },
    /// Can be confirmed for `left` seconds; `None` until the lock ends.
    Ready { left: Option<u64> },
}

/// What is left today of a daily time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyTime {
    pub group: Id,
    /// Set when the time is that of one app of the group.
    pub app: Option<App>,
    /// Seconds.
    pub left: u64,
    /// Minutes: the lowest any profile sets.
    pub limit: u32,
}

/// Where a running focus session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phase {
    /// Seconds left of this part; for a stopwatch, seconds run.
    pub seconds: u64,
    /// How long this part is; `None` for a stopwatch.
    pub length: Option<u64>,
    /// This round of how many, for a Pomodoro.
    pub round: Option<(u32, u32)>,
    pub resting: bool,
}

impl Core {
    /// Every daily time of a group or an app, once each.
    pub fn daily(&self) -> Vec<DailyTime> {
        let mut found: Vec<DailyTime> = Vec::new();
        for (timed, ..) in self.profiles().flat_map(|p| self.data.times(p)) {
            let (group, app) = match timed {
                Timed::Group(id) => (id.to_owned(), None),
                Timed::App(app) => {
                    let held = self.groups().find(|g| g.apps.contains(app));
                    let Some(group) = held else { continue };
                    (group.id.clone(), Some(app.clone()))
                }
            };
            if found.iter().any(|d| d.group == group && d.app == app) {
                continue;
            }
            let left = match &app {
                Some(app) => self.app_time_left(app),
                None => self.time_left(&group),
            };
            let today = self.moment(0).local.weekday();
            let (Some(left), Some(limit)) = (left, self.data.daily_limit(timed, today)) else {
                continue;
            };
            found.push(DailyTime {
                group,
                app,
                left,
                limit,
            });
        }
        // Whole groups before their apps.
        found.sort_by(|a, b| (&a.group, &a.app).cmp(&(&b.group, &b.app)));
        found
    }

    /// Whether a running lock holds this group: apps cannot be taken out of it.
    pub fn is_held(&self, group: &str) -> bool {
        self.group_locked(group)
    }

    pub fn phase(&self, session: &str) -> Option<Phase> {
        let elapsed = self.session_elapsed(session)?;
        let running = self.live.running.get(session)?;
        crate::locks::phase(&running.session.mode, elapsed)
    }

    pub fn status(&self, profile: &str) -> Option<Status> {
        let profile = &self
            .data
            .profiles
            .get(profile)
            .filter(|r| !r.deleted)?
            .value;
        let now = self.moment(0);
        let holds = self.holds(profile, now);
        let used_up_only = !holds.is_empty() && holds.iter().all(|h| h.timed.is_some());
        let locked_until = holds.iter().map(|h| h.until).max();
        let open = match self.live.pause.get(&profile.id) {
            _ if self.live.off.contains_key(&profile.id) => Some(Opened::Off),
            Some(pause) if now.run < pause.end => Some(Opened::Until(
                now.utc.saturating_add_unsigned(pause.end - now.run),
            )),
            _ if locked_until.is_none() && self.opened_until_next(profile, now) => {
                Some(Opened::UntilNextLock)
            }
            _ => None,
        };
        let run_to_utc = |run: u64| now.utc - (now.run.saturating_sub(run)).cast_signed();
        Some(Status {
            locked_since: locked_until.map(|_| {
                let since = self.live.since.get(&profile.id);
                since.map_or(now.utc, |&run| run_to_utc(run))
            }),
            emergency_back: self
                .data
                .emergency
                .get(&profile.id)
                .map(|used| used + EMERGENCY_EVERY_SECONDS)
                .filter(|&back| back > now.utc),
            locked_until,
            used_up_only,
            unlockable: self.is_unlockable(&profile.id),
            open,
            next_start: self.next_start(profile, now),
        })
    }

    /// Whether an interval or a used-up time of today was unlocked until the next lock.
    fn opened_until_next(&self, profile: &Profile, now: Moment) -> bool {
        let windows = self.live.windows.get(&profile.id);
        let interval = self.live.opened_windows.get(&profile.id).is_some_and(|o| {
            o.iter().any(|start| {
                windows
                    .and_then(|w| w.get(start))
                    .is_some_and(|w| w.end_utc > now.utc)
            })
        });
        let today = now.local.date();
        interval
            || self
                .live
                .opened_time
                .get(&profile.id)
                .is_some_and(|o| o.values().any(|&date| date == today))
    }

    /// shortcut: a change of daylight saving before the start is not counted.
    fn next_start(&self, profile: &Profile, now: Moment) -> Option<i64> {
        let weekly = profile.weekly.iter().flat_map(|interval| {
            // Today and the seven days after it hold every weekday.
            now.local
                .date()
                .iter_days()
                .take(8)
                .filter(|day| interval.days.contains(&day.weekday()))
                .map(|day| day.and_time(interval.from))
        });
        weekly
            .chain(profile.dated.iter().map(|d| d.from))
            .filter(|&start| start > now.local)
            .min()
            .map(|start| self.utc_of(start))
    }

    /// The wait asked for on a target that is locked.
    pub fn wait(&self, target: &Target) -> Option<Wait> {
        let (_, pending) = self.live.pending.iter().find(|(t, _)| t == target)?;
        let run = self.moment(0).run;
        if run < pending.ready {
            return Some(Wait::Waiting {
                left: pending.ready - run,
                emergency: pending.emergency,
            });
        }
        let gate = match target {
            Target::Profile(id) => &self.data.profiles.get(id)?.value.unlock.gate,
            Target::Session(id) => self.live.running.get(id)?.session.stop.as_ref()?,
        };
        match gate.confirm {
            Confirm::UntilLockEnds => Some(Wait::Ready { left: None }),
            Confirm::Within => (pending.ready + u64::from(gate.confirm_minutes) * 60)
                .checked_sub(run)
                .map(|left| Wait::Ready { left: Some(left) }),
        }
    }
}
