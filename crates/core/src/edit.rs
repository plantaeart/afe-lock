//! What the user sets up and starts, and what is refused (S-CORE-001, S-CORE-004, S-SAFE-001).

use std::collections::{BTreeMap, BTreeSet};

use chrono::Timelike;

use crate::core::{Core, Data, Running, length};
use crate::model::*;
use crate::share::What;

const DAY_MINUTES: usize = 24 * 60;
const WEEK_MINUTES: usize = 7 * DAY_MINUTES;
const FREE_MINUTES: usize = 60;
/// Longer than this needs the user's confirmation.
const LONG_SECONDS: u64 = 24 * 3600;
const MAX_WARNING_MINUTES: u32 = 10;

/// Which minutes of the week the weekly intervals lock, from Monday 00:00.
fn week(intervals: &[Weekly]) -> Vec<bool> {
    let mut locked = vec![false; WEEK_MINUTES];
    for interval in intervals {
        let minute = |t: chrono::NaiveTime| (t.hour() * 60 + t.minute()) as usize;
        let (from, to) = (minute(interval.from), minute(interval.to));
        let length = if to < from {
            DAY_MINUTES - from + to
        } else {
            to - from
        };
        for day in &interval.days {
            let start = day.num_days_from_monday() as usize * DAY_MINUTES + from;
            for i in start..start + length {
                locked[i % WEEK_MINUTES] = true;
            }
        }
    }
    locked
}

fn has_free_hour(locked: &[bool]) -> bool {
    let mut free = 0;
    // Round the end of the week into its beginning.
    (0..WEEK_MINUTES + FREE_MINUTES).any(|i| {
        free = if locked[i % WEEK_MINUTES] {
            0
        } else {
            free + 1
        };
        free >= FREE_MINUTES
    })
}

/// Whether `new` locks at least all that `old` locks, with the same way out.
pub(crate) fn stricter(old: &Profile, new: &Profile) -> bool {
    let covered = week(&new.weekly);
    // The type stays, and a Daily time profile keeps its days.
    let same_type = old.is_daily() == new.is_daily()
        && old.daily_days.iter().all(|d| new.daily_days.contains(d));
    same_type
        && old.groups.iter().all(|(group, was)| {
            new.groups
                .get(group)
                .is_some_and(|is| rule_stricter(was, is))
        })
        && week(&old.weekly)
            .iter()
            .zip(covered)
            .all(|(&was, is)| !was || is)
        && old
            .dated
            .iter()
            .all(|o| new.dated.iter().any(|n| n.from <= o.from && n.to >= o.to))
        && new.strength >= old.strength
        && new.unlock == old.unlock
}

/// A typed daily time: as [`parse_minutes`], within a day.
pub fn parse_daily_minutes(text: &str) -> Result<u32, Refusal> {
    match parse_minutes(text) {
        Ok(minutes) if DAILY_MINUTES.contains(&minutes) => Ok(minutes),
        Err(Refusal::UnreadableTime) => Err(Refusal::UnreadableTime),
        _ => Err(Refusal::DailyTimeOutOfRange),
    }
}

/// A typed time, such as `2h45`, `90m` or `45` (minutes).
pub fn parse_minutes(text: &str) -> Result<u32, Refusal> {
    fn number(digits: &str) -> Result<u64, Refusal> {
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Refusal::UnreadableTime);
        }
        // Too long for a number is too long for a day.
        Ok(digits.parse().unwrap_or(u64::MAX))
    }
    let text: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let (hours, rest) = match text.split_once('h') {
        Some((hours, rest)) => (Some(number(hours)?), rest),
        None => (None, text.as_str()),
    };
    let minutes = if rest.is_empty() && hours.is_some() {
        0
    } else {
        number(rest.strip_suffix('m').unwrap_or(rest))?
    };
    let total = hours
        .unwrap_or(0)
        .saturating_mul(60)
        .saturating_add(minutes);
    match u32::try_from(total) {
        Ok(0) => Err(Refusal::NoDuration),
        Ok(minutes) => Ok(minutes),
        // Far longer than any lock: the longest there is.
        Err(_) => Ok(u32::MAX),
    }
}

/// "Group 1", "Profile 2"...: `kind` with the first number not in use.
pub fn next_name<'a>(kind: &str, taken: impl IntoIterator<Item = &'a str>) -> String {
    let taken: BTreeSet<&str> = taken.into_iter().collect();
    (1u32..)
        .map(|n| format!("{kind} {n}"))
        .find(|name| !taken.contains(name.as_str()))
        .unwrap_or_default()
}

/// Whether `new` locks a group at least as hard as `old`: all a locked profile accepts.
pub fn rule_stricter(old: &Rule, new: &Rule) -> bool {
    (old.on_open == new.on_open || new.on_open == OnOpen::Close)
        && new.warning_minutes <= old.warning_minutes
        && old
            .daily_minutes
            .is_none_or(|was| new.daily_minutes.is_some_and(|is| is <= was))
        && old
            .app_minutes
            .iter()
            .all(|(app, was)| new.app_minutes.get(app).is_some_and(|is| is <= was))
}

fn check_icon(icon: &str) -> Result<(), Refusal> {
    if ICONS.contains(&icon) {
        Ok(())
    } else {
        Err(Refusal::UnknownIcon)
    }
}

fn check_session(mode: &Mode) -> Result<(), Refusal> {
    let empty = match *mode {
        Mode::Timer { minutes } => minutes == 0,
        Mode::Pomodoro { work, rounds, .. } => work == 0 || rounds == 0,
        Mode::Stopwatch => false,
    };
    if empty {
        Err(Refusal::NoDuration)
    } else {
        Ok(())
    }
}

impl Core {
    /// The change time of a record after `old`: later than it whatever the clock says, so
    /// that paired devices take it as the newer one.
    fn changed_after<T>(&self, old: Option<&Record<T>>) -> i64 {
        let after = old.map_or(i64::MIN, |old| old.changed.saturating_add(1));
        self.clock.utc.max(after)
    }

    fn record<T>(&self, value: T, old: Option<&Record<T>>) -> Record<T> {
        Record {
            changed: self.changed_after(old),
            deleted: false,
            value,
        }
    }

    /// Every app must keep a free hour a week, all weekly intervals together.
    pub(crate) fn check_free_hour(&self, data: &Data) -> Result<(), Refusal> {
        let mut apps: BTreeMap<&App, Vec<bool>> = BTreeMap::new();
        for profile in data.profiles.values().filter(|p| !p.deleted) {
            let locked = week(&profile.value.weekly);
            let held = profile
                .value
                .groups
                .keys()
                .filter_map(|id| data.groups.get(id).filter(|g| !g.deleted))
                .flat_map(|g| &g.value.apps)
                .filter(|a| !self.config.protected.contains(&a.id))
                .collect::<BTreeSet<_>>();
            for app in held {
                let all = apps.entry(app).or_insert_with(|| vec![false; WEEK_MINUTES]);
                all.iter_mut().zip(&locked).for_each(|(a, &b)| *a |= b);
            }
        }
        if apps.values().all(|locked| has_free_hour(locked)) {
            Ok(())
        } else {
            Err(Refusal::NoFreeHour)
        }
    }

    /// Whether saving profile `id` as `new`, or deleting it, would raise a daily time that
    /// another locked profile counts on: the lowest of all applies.
    pub(crate) fn raises_a_locked_time(&self, id: &str, new: Option<&Profile>) -> bool {
        self.profiles()
            .filter(|p| p.id != id && self.profile_locked(&p.id))
            .any(|locked| {
                self.data.times(locked).any(|(timed, ..)| {
                    locked.daily_days.iter().any(|&day| {
                        let after = self
                            .profiles()
                            .filter(|p| p.id != id)
                            .chain(new)
                            .filter(|p| p.daily_days.contains(&day))
                            .flat_map(|p| self.data.times(p))
                            .filter(|(t, ..)| *t == timed)
                            .map(|(.., minutes)| minutes)
                            .min();
                        after > self.data.daily_limit(timed, day)
                    })
                })
            })
    }

    /// Frozen by a locked profile or by a session that needs a method to stop.
    pub(crate) fn group_locked(&self, id: &str) -> bool {
        self.profiles()
            .any(|p| p.groups.contains_key(id) && self.profile_locked(&p.id))
            || self.guarded_sessions().any(|s| s.groups.contains(id))
    }

    /// A locked profile, or a session that needs a method to stop: nothing may hand out a way round.
    pub(crate) fn anything_locked(&self) -> bool {
        self.any_profile_locked() || self.guarded_sessions().next().is_some()
    }

    pub(crate) fn guarded_sessions(&self) -> impl Iterator<Item = &Session> {
        self.live
            .running
            .values()
            .map(|r| &r.session)
            .filter(|s| s.stop.is_some() && s.mode != Mode::Stopwatch)
    }

    pub fn save_group(&mut self, group: Group) -> Result<(), Refusal> {
        if group.apps.is_empty() {
            return Err(Refusal::NoApp);
        }
        check_icon(&group.icon)?;
        if let Some(old) = self.live_group(&group.id)
            && !group.apps.is_superset(&old.apps)
            && self.group_locked(&group.id)
        {
            return Err(Refusal::Locked);
        }
        let id = group.id.clone();
        let record = self.record(group, self.data.groups.get(&id));
        let previous = self.data.groups.insert(id.clone(), record);
        if let Err(refusal) = self.check_free_hour(&self.data) {
            match previous {
                Some(previous) => self.data.groups.insert(id, previous),
                None => self.data.groups.remove(&id),
            };
            return Err(refusal);
        }
        Ok(())
    }

    pub fn delete_group(&mut self, id: &str) -> Result<(), Refusal> {
        if self.live_group(id).is_none() {
            return Err(Refusal::Unknown);
        }
        if self.profiles().any(|p| p.groups.contains_key(id)) {
            return Err(Refusal::GroupInUse);
        }
        if self.group_locked(id) {
            return Err(Refusal::Locked);
        }
        let now = self.changed_after(self.data.groups.get(id));
        if let Some(record) = self.data.groups.get_mut(id) {
            record.changed = now;
            record.deleted = true;
        }
        Ok(())
    }

    fn check_groups<'a>(&self, groups: impl Iterator<Item = &'a Id>) -> Result<(), Refusal> {
        let mut groups = groups.peekable();
        if groups.peek().is_none() {
            return Err(Refusal::NoGroup);
        }
        if groups.any(|id| self.live_group(id).is_none()) {
            return Err(Refusal::Unknown);
        }
        Ok(())
    }

    pub fn save_profile(&mut self, profile: Profile) -> Result<Vec<Warning>, Refusal> {
        self.check_groups(profile.groups.keys())?;
        check_icon(&profile.icon)?;
        for rule in profile.groups.values() {
            let mut times = rule.daily_minutes.iter().chain(rule.app_minutes.values());
            if times.any(|minutes| !DAILY_MINUTES.contains(minutes)) {
                return Err(Refusal::DailyTimeOutOfRange);
            }
            if rule.warning_minutes > MAX_WARNING_MINUTES {
                return Err(Refusal::WarningTooLong);
            }
        }
        if profile.dated.iter().any(|d| d.to <= d.from) {
            return Err(Refusal::IntervalHasNoEnd);
        }
        let locked = self.profile_locked(&profile.id);
        if locked
            && let Some(old) = self.data.profiles.get(&profile.id)
            && !stricter(&old.value, &profile)
        {
            return Err(Refusal::Locked);
        }
        if self.raises_a_locked_time(&profile.id, Some(&profile)) {
            return Err(Refusal::Locked);
        }
        // After the lock: "no looser while locked" says more than what the type lacks.
        if !profile.is_daily() {
            if profile.groups.values().any(Rule::is_timed) {
                return Err(Refusal::DailyTimeInSchedule);
            }
        } else if !profile.weekly.is_empty() || !profile.dated.is_empty() {
            return Err(Refusal::HoursInDailyProfile);
        } else if !profile.groups.values().all(Rule::is_timed) {
            return Err(Refusal::GroupWithoutDailyTime);
        }
        let warnings = if profile
            .unlock
            .gate
            .methods
            .iter()
            .any(|&m| m != Method::Wait)
        {
            vec![Warning::LosingTheObjectCanStopUnlocking]
        } else {
            Vec::new()
        };
        let id = profile.id.clone();
        let record = self.record(profile, self.data.profiles.get(&id));
        let previous = self.data.profiles.insert(id.clone(), record);
        if let Err(refusal) = self.check_free_hour(&self.data) {
            match previous {
                Some(previous) => self.data.profiles.insert(id, previous),
                None => self.data.profiles.remove(&id),
            };
            return Err(refusal);
        }
        if !locked {
            self.forget_windows(&id);
        }
        Ok(warnings)
    }

    /// Drops the recorded intervals of an edited profile, except those already unlocked.
    pub(crate) fn forget_windows(&mut self, profile: &str) {
        let opened = self.live.opened_windows.get(profile);
        if let Some(windows) = self.live.windows.get_mut(profile) {
            windows.retain(|start, _| opened.is_some_and(|o| o.contains(start)));
        }
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<(), Refusal> {
        if self.data.profiles.get(id).is_none_or(|p| p.deleted) {
            return Err(Refusal::Unknown);
        }
        if self.profile_locked(id) || self.raises_a_locked_time(id, None) {
            return Err(Refusal::Locked);
        }
        let now = self.changed_after(self.data.profiles.get(id));
        if let Some(record) = self.data.profiles.get_mut(id) {
            record.changed = now;
            record.deleted = true;
        }
        self.live.windows.remove(id);
        Ok(())
    }

    /// Registers the code of an object; only its fingerprint is kept.
    pub fn register_key(&mut self, method: Method, code: &str) -> Result<(), Refusal> {
        if method == Method::Wait {
            return Err(Refusal::MethodNotAllowed);
        }
        // A 4 byte number starting with 08 is drawn anew at each reading (ISO 14443-3).
        if method == Method::Nfc && code.len() == 8 && code.starts_with("08") {
            return Err(Refusal::RandomTag);
        }
        if self.anything_locked() {
            return Err(Refusal::Locked);
        }
        let fingerprint = crate::unlock::fingerprint(code);
        let record = self.record(fingerprint, self.data.keys.get(&method));
        self.data.keys.insert(method, record);
        Ok(())
    }

    pub fn remove_key(&mut self, method: Method) -> Result<(), Refusal> {
        if self.anything_locked() {
            return Err(Refusal::Locked);
        }
        let now = self.changed_after(self.data.keys.get(&method));
        let record = self.data.keys.get_mut(&method).ok_or(Refusal::Unknown)?;
        record.changed = now;
        record.deleted = true;
        record.value.clear();
        Ok(())
    }

    pub fn lock_now(
        &mut self,
        profile: &str,
        minutes: u32,
        confirmed: bool,
    ) -> Result<(), Refusal> {
        if self.data.profiles.get(profile).is_none_or(|p| p.deleted) {
            return Err(Refusal::Unknown);
        }
        if minutes == 0 {
            return Err(Refusal::NoDuration);
        }
        let seconds = u64::from(minutes) * 60;
        if seconds > LONG_SECONDS && !confirmed {
            return Err(Refusal::NeedsConfirmation);
        }
        let end = self.clock.run + seconds;
        if self
            .live
            .lock_now
            .get(profile)
            .is_some_and(|&running| end < running)
        {
            return Err(Refusal::Locked);
        }
        self.live.lock_now.insert(profile.to_owned(), end);
        // Asked to lock: an unlock taken before is over.
        self.lock_again(profile);
        self.did(What::LockNow {
            profile: profile.to_owned(),
            seconds,
        });
        Ok(())
    }

    pub fn save_session(&mut self, session: Session) -> Result<(), Refusal> {
        self.check_groups(session.groups.iter())?;
        check_session(&session.mode)?;
        check_icon(&session.icon)?;
        let old = self.data.sessions.get(&session.id);
        let record = self.record(session, old);
        self.data.sessions.insert(record.value.id.clone(), record);
        Ok(())
    }

    pub fn delete_session(&mut self, id: &str) -> Result<(), Refusal> {
        let now = self.changed_after(self.data.sessions.get(id));
        let record = self.data.sessions.get_mut(id).filter(|r| !r.deleted);
        let record = record.ok_or(Refusal::Unknown)?;
        record.changed = now;
        record.deleted = true;
        Ok(())
    }

    /// The groups, profiles and saved sessions that have apps of `platform` and no other.
    fn only_of(&self, platform: Platform) -> (BTreeSet<Id>, BTreeSet<Id>, BTreeSet<Id>) {
        let groups: BTreeSet<Id> = self
            .groups()
            .filter(|g| !g.apps.is_empty() && g.apps.iter().all(|a| a.platform == platform))
            .map(|g| g.id.clone())
            .collect();
        let profiles = self
            .profiles()
            .filter(|p| !p.groups.is_empty() && p.groups.keys().all(|g| groups.contains(g)))
            .map(|p| p.id.clone())
            .collect();
        let sessions = self
            .saved_sessions()
            .filter(|s| !s.groups.is_empty() && s.groups.is_subset(&groups))
            .map(|s| s.id.clone())
            .collect();
        (groups, profiles, sessions)
    }

    /// The names of what [`Core::forget`] would remove: groups, profiles, then saved Focus.
    pub fn would_forget(&self, platform: Platform) -> Vec<String> {
        let (groups, profiles, sessions) = self.only_of(platform);
        let groups = groups.iter().filter_map(|id| self.data.groups.get(id));
        let profiles = profiles.iter().filter_map(|id| self.data.profiles.get(id));
        let sessions = sessions.iter().filter_map(|id| self.data.sessions.get(id));
        groups
            .map(|r| r.value.name.clone())
            .chain(profiles.map(|r| r.value.name.clone()))
            .chain(sessions.map(|r| r.value.name.clone()))
            .collect()
    }

    /// Removes what belongs only to apps of a device no longer paired. No deletion is
    /// recorded: pairing again brings it back, and nothing is deleted on that device.
    pub fn forget(&mut self, platform: Platform) {
        let (groups, profiles, sessions) = self.only_of(platform);
        let own_times = format!("app:{platform:?}:");
        for id in &groups {
            self.data.groups.remove(id);
        }
        self.data.profiles.retain(|id, _| !profiles.contains(id));
        self.data.sessions.retain(|id, _| !sessions.contains(id));
        for record in self.data.groups.values_mut().filter(|r| !r.deleted) {
            record.value.apps.retain(|a| a.platform != platform);
        }
        for record in self.data.profiles.values_mut() {
            record.value.groups.retain(|g, _| !groups.contains(g));
            for rule in record.value.groups.values_mut() {
                rule.app_minutes.retain(|a, _| a.platform != platform);
            }
        }
        for record in self.data.sessions.values_mut() {
            record.value.groups.retain(|g| !groups.contains(g));
        }
        let gone = |key: &Id| groups.contains(key) || key.starts_with(&own_times);
        self.data.usage.retain(|key, _| !gone(key));
        for opened in self.live.opened_time.values_mut() {
            opened.retain(|key, _| !gone(key));
        }
        let mut stopped = BTreeSet::new();
        self.live.running.retain(|id, running| {
            let held = &mut running.session.groups;
            let had = !held.is_empty();
            held.retain(|g| !groups.contains(g));
            let keep = !had || !held.is_empty();
            if !keep {
                stopped.insert(id.clone());
            }
            keep
        });
        for id in &profiles {
            self.lock_again(id);
            self.data.emergency.remove(id);
            self.live.lock_now.remove(id);
            self.live.windows.remove(id);
            self.live.opened_windows.remove(id);
            self.live.opened_time.remove(id);
        }
        self.live.pending.retain(|(target, _)| match target {
            Target::Profile(id) => !profiles.contains(id),
            Target::Session(id) => !stopped.contains(id),
        });
        self.settle();
    }

    pub fn start_session(&mut self, session: Session, confirmed: bool) -> Result<(), Refusal> {
        self.check_groups(session.groups.iter())?;
        check_session(&session.mode)?;
        if length(&session.mode).is_some_and(|l| l > LONG_SECONDS) && !confirmed {
            return Err(Refusal::NeedsConfirmation);
        }
        // Starting it again over itself would be a way to shorten it.
        if self.guarded_sessions().any(|s| s.id == session.id) {
            return Err(Refusal::Locked);
        }
        let shared = (session.devices != Devices::This).then(|| session.clone());
        self.live.running.insert(
            session.id.clone(),
            Running {
                session,
                origin: self.config.device.clone(),
                started: self.clock.run,
            },
        );
        if let Some(session) = shared {
            self.did(What::Start { session });
        }
        Ok(())
    }

    /// Stops a session that stops freely; a stopwatch always does.
    pub fn stop_session(&mut self, id: &str) -> Result<(), Refusal> {
        if !self.live.running.contains_key(id) {
            return Err(Refusal::NotLocked);
        }
        if self.guarded_sessions().any(|s| s.id == id) {
            return Err(Refusal::MethodNotAllowed);
        }
        self.live.running.remove(id);
        self.did(What::Stop {
            session: id.to_owned(),
        });
        Ok(())
    }
}
