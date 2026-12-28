//! What a window is told about the locks, without any rule of its own (S-UI-003).

use chrono::Datelike;

use crate::core::{Core, Moment};
use crate::model::*;
use crate::unlock::CONFIRM_SECONDS;

/// A profile as it stands now. Times are UTC seconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// When what holds it now ends; `None` when nothing does.
    pub locked_until: Option<i64>,
    /// It is unlocked for now.
    pub open: Option<Opened>,
    /// When its next interval starts.
    pub next_start: Option<i64>,
}

/// Until when an unlocked profile stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    Until(i64),
    UntilNextLock,
}

/// Where the wait asked for to unlock a profile or stop a session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// Seconds before it can be confirmed.
    Waiting { left: u64, emergency: bool },
    /// Can be confirmed for `left` seconds; `None` until the lock ends.
    Ready { left: Option<u64> },
}

impl Core {
    pub fn status(&self, profile: &str) -> Option<Status> {
        let profile = &self
            .data
            .profiles
            .get(profile)
            .filter(|r| !r.deleted)?
            .value;
        let now = self.moment(0);
        let locked_until = self.holds(profile, now).iter().map(|h| h.until).max();
        let open = match self.live.pause.get(&profile.id) {
            Some(pause) if locked_until.is_some() && now.run < pause.end => Some(Opened::Until(
                now.utc.saturating_add_unsigned(pause.end - now.run),
            )),
            _ if locked_until.is_none() && self.opened_until_next(profile, now) => {
                Some(Opened::UntilNextLock)
            }
            _ => None,
        };
        Some(Status {
            locked_until,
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
        let confirm = match target {
            Target::Profile(id) => self.data.profiles.get(id)?.value.unlock.gate.confirm,
            Target::Session(id) => self.live.running.get(id)?.session.stop.as_ref()?.confirm,
        };
        match confirm {
            Confirm::UntilLockEnds => Some(Wait::Ready { left: None }),
            Confirm::WithinFiveMinutes => (pending.ready + CONFIRM_SECONDS)
                .checked_sub(run)
                .map(|left| Wait::Ready { left: Some(left) }),
        }
    }
}
