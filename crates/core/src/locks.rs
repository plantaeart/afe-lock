//! Which locks hold at a given moment (S-CORE-002, S-CORE-005).

use chrono::{Datelike, NaiveDateTime, TimeDelta};

use crate::core::{Core, Moment, Running, Timed, Window, finished};
use crate::model::*;
use crate::status::Phase;

/// Seconds an open app is warned by a focus session.
pub(crate) const SESSION_WARNING: u64 = 60;

/// One lock of a profile: on all its groups, or on what has its daily time used up.
pub(crate) struct Hold<'a> {
    pub timed: Option<Timed<'a>>,
    pub until: i64,
}

/// One lock on one app.
pub(crate) struct Blocker<'a> {
    pub until: Option<i64>,
    pub on_open: OnOpen,
    /// Seconds an open app is warned first.
    pub warning: u64,
    pub message: Option<&'a str>,
    pub way_out: bool,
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
            .profiles()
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
            .map(|(_, until)| Hold { timed: None, until })
            .collect();
        if let Some(&end) = self.live.lock_now.get(&profile.id)
            && at.run < end
        {
            holds.push(Hold {
                timed: None,
                until: at.utc.saturating_add_unsigned(end - at.run),
            });
        }
        let today = at.local.date();
        let weekday = today.weekday();
        let midnight = self.utc_of(
            today
                .succ_opt()
                .unwrap_or(today)
                .and_time(Default::default()),
        );
        let opened = self.live.opened_time.get(&profile.id);
        let timed_today = profile.daily_days.contains(&weekday);
        for (timed, rule, _) in self.data.times(profile).filter(|_| timed_today) {
            let Some(limit) = self.data.daily_limit(timed, weekday) else {
                continue;
            };
            // For the warning: the app in front goes on using today's time.
            let soon = at.ahead <= u64::from(rule.warning_minutes) * 60
                && today == self.moment(0).local.date();
            let in_front = soon
                && self.live.front.iter().any(|app| match timed {
                    Timed::Group(id) => self.contains(id, app),
                    Timed::App(own) => self.is_here(own, app),
                });
            let extra = if in_front { at.ahead } else { 0 };
            let key = timed.key();
            if self.used(&key, at) + extra >= u64::from(limit) * 60
                && opened.and_then(|o| o.get(key.as_ref())) != Some(&today)
            {
                holds.push(Hold {
                    timed: Some(timed),
                    until: midnight,
                });
            }
        }
        if let Some(off) = self.live.off.get(&profile.id) {
            holds.retain(|h| {
                off.date == today
                    && h.timed
                        .is_some_and(|t| off.used_up.contains(t.key().as_ref()))
            });
        }
        holds
    }

    pub(crate) fn contains(&self, group: &str, app: &str) -> bool {
        self.live_group(group)
            .is_some_and(|g| g.apps.iter().any(|a| self.is_here(a, app)))
    }

    /// Whether `own` is the app `id` of this device.
    fn is_here(&self, own: &App, id: &str) -> bool {
        own.platform == self.config.platform && own.id == id
    }

    /// How those of `rules` whose group holds the app deal with it: close before fold,
    /// shortest warning.
    fn handling<'a>(
        &self,
        rules: impl Iterator<Item = (&'a Id, &'a Rule)>,
        app: &str,
    ) -> Option<(OnOpen, u64)> {
        rules
            .filter(|(group, _)| self.contains(group, app))
            .map(|(_, r)| (r.on_open, u64::from(r.warning_minutes) * 60))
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
        self.profiles().any(|p| !self.holds(p, now).is_empty())
    }

    pub(crate) fn blockers<'a>(&'a self, app: &str, at: Moment) -> Vec<Blocker<'a>> {
        let mut blockers = Vec::new();
        if self.config.protected.contains(app) {
            return blockers;
        }
        for profile in self.profiles() {
            let pause = self.live.pause.get(&profile.id).filter(|p| at.run < p.end);
            for hold in self.holds(profile, at) {
                // Only the emergency unlock opens a used-up time.
                let kept = pause.is_none() || hold.timed.is_some();
                let handling = match hold.timed {
                    Some(Timed::Group(group)) => {
                        self.handling(profile.groups.get_key_value(group).into_iter(), app)
                    }
                    // An app's own time holds that app alone.
                    Some(Timed::App(own)) if !self.is_here(own, app) => None,
                    _ => self.handling(profile.groups.iter(), app),
                };
                if let Some((on_open, warning)) = handling.filter(|_| kept) {
                    blockers.push(Blocker {
                        until: Some(hold.until),
                        on_open,
                        warning,
                        message: profile.message.as_deref(),
                        way_out: profile.unlock.emergency
                            || hold.timed.is_none() && self.way_out(&profile.unlock.gate),
                    });
                }
            }
        }
        for running in self.live.running.values() {
            if !self.applies_here(running) {
                continue;
            }
            if !running.session.groups.iter().any(|g| self.contains(g, app)) {
                continue;
            }
            if let Some(left) = work_left(&running.session.mode, at.run - running.started) {
                blockers.push(Blocker {
                    until: left.map(|seconds| at.utc.saturating_add_unsigned(seconds)),
                    on_open: running.session.on_open,
                    warning: SESSION_WARNING,
                    message: None,
                    // One that stops freely is the easiest way out there is.
                    way_out: running
                        .session
                        .stop
                        .as_ref()
                        .is_none_or(|gate| self.way_out(gate)),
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
fn work_left(mode: &Mode, elapsed: u64) -> Option<Option<u64>> {
    let phase = phase(mode, elapsed)?;
    (!phase.resting).then(|| phase.length.map(|_| phase.seconds))
}

/// Where a session is after `elapsed` seconds; `None` once it is over.
pub(crate) fn phase(mode: &Mode, mut elapsed: u64) -> Option<Phase> {
    if finished(mode, elapsed) {
        return None;
    }
    let part = |length: u64, elapsed: u64, round, resting| Phase {
        seconds: length - elapsed,
        length: Some(length),
        round,
        resting,
    };
    match *mode {
        Mode::Stopwatch => Some(Phase {
            seconds: elapsed,
            length: None,
            round: None,
            resting: false,
        }),
        Mode::Timer { minutes } => Some(part(u64::from(minutes) * 60, elapsed, None, false)),
        Mode::Pomodoro {
            work,
            short_break,
            long_break,
            rounds,
        } => {
            let work = u64::from(work) * 60;
            for round in 1..=rounds {
                let at = Some((round, rounds));
                if elapsed < work {
                    return Some(part(work, elapsed, at, false));
                }
                elapsed -= work;
                let rest = if round % 4 == 0 {
                    long_break
                } else {
                    short_break
                };
                let rest = u64::from(rest) * 60;
                if elapsed < rest {
                    return Some(part(rest, elapsed, at, true));
                }
                elapsed -= rest;
            }
            None
        }
    }
}
