//! Which locks hold at a given moment (S-CORE-002, S-CORE-005).

use chrono::{Datelike, NaiveDateTime, TimeDelta};

use crate::core::{Core, Moment, Running, Window, finished};
use crate::model::*;

/// One lock of a profile: on all its groups, or on the one whose time is used up.
pub(crate) struct Hold<'a> {
    pub group: Option<&'a Id>,
    pub until: i64,
}

/// One lock on one app.
pub(crate) struct Blocker<'a> {
    pub until: Option<i64>,
    pub on_open: OnOpen,
    /// Seconds an open app is warned first.
    pub warning: u64,
    pub message: Option<&'a str>,
}

pub(crate) fn strictest(a: OnOpen, b: OnOpen) -> OnOpen {
    if a == OnOpen::Close { a } else { b }
}

/// The intervals of a profile that contain a local moment, as (start, end).
fn scheduled(profile: &Profile, at: NaiveDateTime) -> Vec<(NaiveDateTime, NaiveDateTime)> {
    let today = at.date();
    let weekly = profile.weekly.iter().flat_map(|interval| {
        // Today's interval, or yesterday's if it runs past midnight.
        [Some(today), today.pred_opt()]
            .into_iter()
            .flatten()
            .filter(|day| interval.days.contains(&day.weekday()))
            .map(|day| {
                let start = day.and_time(interval.from);
                let mut end = day.and_time(interval.to);
                if interval.to < interval.from {
                    end += TimeDelta::days(1);
                }
                (start, end)
            })
    });
    let dated = profile.dated.iter().map(|d| (d.from, d.to));
    weekly
        .chain(dated)
        .filter(|&(start, end)| start <= at && at < end)
        .collect()
}

impl Core {
    pub(crate) fn live_profiles(&self) -> impl Iterator<Item = &Profile> {
        self.data
            .profiles
            .values()
            .filter(|r| !r.deleted)
            .map(|r| &r.value)
    }

    pub(crate) fn live_group(&self, id: &str) -> Option<&Group> {
        self.data
            .groups
            .get(id)
            .filter(|r| !r.deleted)
            .map(|r| &r.value)
    }

    pub(crate) fn used(&self, group: &str, at: Moment) -> u64 {
        self.data.usage.get(group).map_or(0, |usage| {
            if at.local.date() > usage.date {
                0
            } else {
                usage.by_device.values().sum()
            }
        })
    }

    /// Records the intervals running now, so that they keep their end.
    pub(crate) fn remember_windows(&mut self) {
        let now = self.moment(0);
        let running: Vec<_> = self
            .live_profiles()
            .flat_map(|p| {
                scheduled(p, now.local)
                    .into_iter()
                    .map(|(start, end)| (p.id.clone(), start, end))
            })
            .collect();
        for (profile, start, end) in running {
            let end_utc = self.utc_of(end);
            let window = self
                .live
                .windows
                .entry(profile)
                .or_default()
                .entry(start)
                .or_insert(Window {
                    end_local: end,
                    end_utc,
                });
            // A longer interval extends the running one.
            if end > window.end_local {
                window.end_utc += (end - window.end_local).num_seconds();
                window.end_local = end;
            }
        }
        // Old ones are kept a while so that a time zone change cannot run them twice.
        for windows in self.live.windows.values_mut() {
            windows.retain(|_, w| w.end_utc > now.utc - 2 * 86_400);
        }
        for (profile, opened) in &mut self.live.opened_windows {
            let windows = self.live.windows.get(profile);
            opened.retain(|start| windows.is_some_and(|w| w.contains_key(start)));
        }
    }

    /// The running intervals of a profile, as (start, end in UTC).
    pub(crate) fn intervals(&self, profile: &Profile, at: Moment) -> Vec<(NaiveDateTime, i64)> {
        let known = self.live.windows.get(&profile.id);
        let begun = known
            .into_iter()
            .flatten()
            .filter(|(_, w)| w.end_utc > at.utc)
            .map(|(start, w)| (*start, w.end_utc));
        let coming = scheduled(profile, at.local)
            .into_iter()
            .filter(|(start, _)| !known.is_some_and(|k| k.contains_key(start)))
            .map(|(start, end)| (start, self.utc_of(end)));
        let opened = self.live.opened_windows.get(&profile.id);
        begun
            .chain(coming)
            .filter(|(start, _)| !opened.is_some_and(|o| o.contains(start)))
            .collect()
    }

    /// The locks of a profile, temporary unlocks aside: what makes it "locked".
    pub(crate) fn holds<'a>(&'a self, profile: &'a Profile, at: Moment) -> Vec<Hold<'a>> {
        let mut holds: Vec<Hold> = self
            .intervals(profile, at)
            .into_iter()
            .map(|(_, until)| Hold { group: None, until })
            .collect();
        if let Some(&end) = self.live.lock_now.get(&profile.id)
            && at.run < end
        {
            holds.push(Hold {
                group: None,
                until: at.utc.saturating_add_unsigned(end - at.run),
            });
        }
        let today = at.local.date();
        let midnight = self.utc_of(
            today
                .succ_opt()
                .unwrap_or(today)
                .and_time(Default::default()),
        );
        let opened = self.live.opened_time.get(&profile.id);
        for id in &profile.groups {
            let Some(group) = self.live_group(id) else {
                continue;
            };
            let Some(limit) = group.daily_minutes else {
                continue;
            };
            // For the warning: the app in front goes on using today's time.
            let soon = at.ahead <= u64::from(group.warning_minutes) * 60
                && today == self.moment(0).local.date();
            let in_front = soon && self.live.front.iter().any(|app| self.contains(id, app));
            let extra = if in_front { at.ahead } else { 0 };
            if self.used(id, at) + extra >= u64::from(limit) * 60
                && opened.and_then(|o| o.get(id)) != Some(&today)
            {
                holds.push(Hold {
                    group: Some(id),
                    until: midnight,
                });
            }
        }
        holds
    }

    pub(crate) fn contains(&self, group: &str, app: &str) -> bool {
        self.live_group(group).is_some_and(|g| {
            g.apps
                .iter()
                .any(|a| a.platform == self.config.platform && a.id == app)
        })
    }

    /// How those of `groups` that hold the app deal with it: close before fold, shortest warning.
    fn handling<'a>(
        &self,
        groups: impl Iterator<Item = &'a Id>,
        app: &str,
    ) -> Option<(OnOpen, u64)> {
        groups
            .filter(|id| self.contains(id, app))
            .filter_map(|id| self.live_group(id))
            .map(|g| (g.on_open, u64::from(g.warning_minutes) * 60))
            .reduce(|a, b| (strictest(a.0, b.0), a.1.min(b.1)))
    }

    pub(crate) fn is_locked(&self, target: &Target) -> bool {
        match target {
            Target::Profile(id) => self.profile_locked(id),
            Target::Session(id) => self.live.running.contains_key(id),
        }
    }

    pub(crate) fn profile_locked(&self, id: &str) -> bool {
        let now = self.moment(0);
        self.data
            .profiles
            .get(id)
            .is_some_and(|r| !r.deleted && !self.holds(&r.value, now).is_empty())
    }

    pub(crate) fn any_profile_locked(&self) -> bool {
        let now = self.moment(0);
        self.live_profiles().any(|p| !self.holds(p, now).is_empty())
    }

    pub(crate) fn blockers<'a>(&'a self, app: &str, at: Moment) -> Vec<Blocker<'a>> {
        let mut blockers = Vec::new();
        if self.config.protected.contains(app) {
            return blockers;
        }
        for profile in self.live_profiles() {
            let pause = self.live.pause.get(&profile.id).filter(|p| at.run < p.end);
            for hold in self.holds(profile, at) {
                let kept = pause.is_none_or(|p| {
                    hold.group.is_some() && profile.unlock.used_time_final && !p.emergency
                });
                let handling = match hold.group {
                    Some(group) => self.handling(std::iter::once(group), app),
                    None => self.handling(profile.groups.iter(), app),
                };
                if let Some((on_open, warning)) = handling.filter(|_| kept) {
                    blockers.push(Blocker {
                        until: Some(hold.until),
                        on_open,
                        warning,
                        message: profile.message.as_deref(),
                    });
                }
            }
        }
        for running in self.live.running.values() {
            if !self.applies_here(running) {
                continue;
            }
            let Some((on_open, warning)) = self.handling(running.session.groups.iter(), app) else {
                continue;
            };
            if let Some(left) = work_left(&running.session.mode, at.run - running.started) {
                blockers.push(Blocker {
                    until: left.map(|seconds| at.utc.saturating_add_unsigned(seconds)),
                    on_open,
                    warning,
                    message: None,
                });
            }
        }
        blockers
    }

    fn applies_here(&self, running: &Running) -> bool {
        let here = running.origin == self.config.device;
        match running.session.devices {
            Devices::This => here,
            Devices::Other => !here,
            Devices::Both => true,
        }
    }
}

/// `None` outside a work period; otherwise the seconds of work left, unknown for a stopwatch.
fn work_left(mode: &Mode, mut elapsed: u64) -> Option<Option<u64>> {
    if finished(mode, elapsed) {
        return None;
    }
    match *mode {
        Mode::Stopwatch => Some(None),
        Mode::Timer { minutes } => Some(Some(u64::from(minutes) * 60 - elapsed)),
        Mode::Pomodoro {
            work,
            short_break,
            long_break,
            rounds,
        } => {
            let work = u64::from(work) * 60;
            for round in 1..=rounds {
                if elapsed < work {
                    return Some(Some(work - elapsed));
                }
                elapsed -= work;
                let rest = if round % 4 == 0 {
                    long_break
                } else {
                    short_break
                };
                let rest = u64::from(rest) * 60;
                if elapsed < rest {
                    return None;
                }
                elapsed -= rest;
            }
            None
        }
    }
}
