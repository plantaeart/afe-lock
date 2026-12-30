//! What paired devices give each other, and how it is taken in (S-SYNC-002).

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::core::{Core, Data, Running, length};
use crate::edit::stricter;
use crate::model::*;
use crate::saved::{Stored, stored};
use crate::unlock::EMERGENCY_EVERY_SECONDS;

/// How long an action is passed on, at least: longer than a device is likely away.
const KEPT: u64 = EMERGENCY_EVERY_SECONDS as u64;
/// Seconds two devices may see the same lock begin apart.
const SLACK: u64 = 5;

/// Something done to a lock on a device, to be done once on the others.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum What {
    LockNow {
        profile: Id,
        seconds: u64,
    },
    Start {
        session: Session,
    },
    Stop {
        session: Id,
    },
    /// A way out taken (`choice` absent), or what was then chosen.
    Open {
        profile: Id,
        #[serde(default)]
        choice: Option<Choice>,
        emergency: bool,
        /// The way out as it was set on the device that took it.
        unlock: Unlock,
    },
    Relock {
        profile: Id,
    },
}

impl What {
    /// How long after it was done it still matters.
    fn span(&self) -> u64 {
        match self {
            Self::LockNow { seconds, .. } => (*seconds).max(KEPT),
            Self::Start { session } => length(&session.mode).map_or(u64::MAX, |s| s.max(KEPT)),
            Self::Stop { .. } | Self::Open { .. } | Self::Relock { .. } => KEPT,
        }
    }
}

/// An action as a device keeps it: who did it (empty: this one), and when.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Deed {
    by: Id,
    n: u64,
    /// The run second here.
    at: u64,
    what: What,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Told {
    by: Id,
    n: u64,
    /// Seconds since it was done: no clock reading travels.
    age: u64,
    what: What,
}

/// Seconds used today on a daily time, by the device that tells it.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Used {
    key: Id,
    date: NaiveDate,
    seconds: u64,
}

/// All a device gives another.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bundle {
    records: Vec<Stored>,
    usage: Vec<Used>,
    emergency: BTreeMap<Id, i64>,
    deeds: Vec<Told>,
}

impl Bundle {
    /// The same until there is something new to tell, however much time passes.
    pub fn digest(&self) -> String {
        let deeds: Vec<_> = self.deeds.iter().map(|d| (&d.by, d.n)).collect();
        // Plain data with string keys: serializing cannot fail.
        let text = serde_json::to_vec(&(&self.records, &self.usage, &self.emergency, deeds))
            .unwrap_or_default();
        Sha256::digest(text)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

impl Core {
    /// Remembers an action of this device, for the others.
    pub(crate) fn did(&mut self, what: What) {
        self.live.count += 1;
        let deed = Deed {
            by: Id::new(),
            n: self.live.count,
            at: self.clock.run,
            what,
        };
        self.live.deeds.push(deed);
        let run = self.clock.run;
        self.live
            .deeds
            .retain(|d| run.saturating_sub(d.at) < d.what.span());
    }

    /// Everything to give a paired device; `me` is this one's id among them.
    pub fn share(&self, me: &str) -> Bundle {
        let run = self.clock.run;
        let usage = self.data.usage.iter().filter_map(|(key, usage)| {
            Some(Used {
                key: key.clone(),
                date: usage.date,
                seconds: *usage.by_device.get(&self.config.device)?,
            })
        });
        let deeds = self.live.deeds.iter().filter_map(|deed| {
            let age = run.saturating_sub(deed.at);
            (age < deed.what.span()).then(|| Told {
                by: if deed.by.is_empty() {
                    me.into()
                } else {
                    deed.by.clone()
                },
                n: deed.n,
                age,
                what: deed.what.clone(),
            })
        });
        Bundle {
            records: stored(&self.data),
            usage: usage.collect(),
            emergency: self.data.emergency.clone(),
            deeds: deeds.collect(),
        }
    }

    /// Takes in what the device `from` gives. `false`: a lock running here holds some of
    /// its changes back, so it is to give them again later.
    ///
    /// `first`: the first exchange after pairing, which removes nothing: apps and groups
    /// of an item both have are put together, and a deletion of one still here is ignored.
    pub fn receive(&mut self, me: &str, from: &str, bundle: &Bundle, first: bool) -> bool {
        self.take_records(&bundle.records, first);
        for used in &bundle.usage {
            self.add_usage(&used.key, from, used.date, used.seconds);
        }
        for (profile, &last) in &bundle.emergency {
            let own = self.data.emergency.entry(profile.clone()).or_insert(last);
            *own = (*own).max(last);
        }
        let mut new: Vec<&Told> = bundle
            .deeds
            .iter()
            .filter(|told| told.by != me && told.age < told.what.span())
            .filter(|told| {
                let known = |d: &Deed| d.by == told.by && d.n == told.n;
                !self.live.deeds.iter().any(known)
            })
            .collect();
        // In the order they were done.
        new.sort_by_key(|told| (std::cmp::Reverse(told.age), told.n));
        for told in new {
            self.redo(told);
            self.live.deeds.push(Deed {
                by: told.by.clone(),
                n: told.n,
                at: self.clock.run.saturating_sub(told.age),
                what: told.what.clone(),
            });
        }
        // Once more: what was just unlocked holds nothing back.
        let all = self.take_records(&bundle.records, first);
        self.settle();
        all
    }

    /// Does here what another device did `told.age` seconds ago.
    fn redo(&mut self, told: &Told) {
        let age = told.age;
        let run = self.clock.run;
        match &told.what {
            What::LockNow { profile, seconds } => {
                if self.data.profiles.get(profile).is_none_or(|p| p.deleted) {
                    return;
                }
                let opened_after = self.live.deeds.iter().any(|d| {
                    matches!(&d.what, What::Open { profile: p, .. } if p == profile)
                        && run.saturating_sub(d.at) < age
                });
                if !opened_after {
                    self.lock_again(profile);
                }
                let left = seconds.saturating_sub(age);
                if left == 0 {
                    return;
                }
                let end = self.live.lock_now.entry(profile.clone()).or_default();
                *end = (*end).max(run + left);
                let since = self.live.since.entry(profile.clone()).or_insert(run);
                *since = (*since).min(run.saturating_sub(age));
            }
            What::Start { session } => {
                let over = length(&session.mode).is_some_and(|length| age >= length);
                let stopped_after = self.live.deeds.iter().any(|d| {
                    matches!(&d.what, What::Stop { session: id } if *id == session.id)
                        && run.saturating_sub(d.at) < age
                });
                let guarded = self.guarded_sessions().any(|s| s.id == session.id);
                if !over && !stopped_after && !guarded {
                    self.live.running.insert(
                        session.id.clone(),
                        Running {
                            session: session.clone(),
                            origin: told.by.clone(),
                            started: run.saturating_sub(age),
                        },
                    );
                }
            }
            What::Stop { session } => {
                let before = |r: &Running| r.started <= run.saturating_sub(age) + SLACK;
                if self.live.running.get(session).is_some_and(before) {
                    self.live.running.remove(session);
                }
            }
            What::Open {
                profile,
                choice,
                emergency: false,
                unlock,
            } => self.unlock_as(profile, *choice, unlock, age),
            What::Open {
                profile, unlock, ..
            } => self.emergency_as(profile, unlock, age),
            What::Relock { profile } => self.lock_again(profile),
        }
    }

    /// Takes a way out, or a choice, as another device did, unless the way out is set
    /// otherwise here or the profile was locked again since.
    fn unlock_as(&mut self, id: &str, choice: Option<Choice>, unlock: &Unlock, age: u64) {
        let profile = self.data.profiles.get(id).filter(|p| !p.deleted);
        if profile.is_none_or(|p| &p.value.unlock != unlock) {
            return;
        }
        let run = self.clock.run;
        let locked_since = self.live.deeds.iter().any(|d| {
            matches!(&d.what, What::LockNow { profile, .. } | What::Relock { profile } if profile == id)
                && run.saturating_sub(d.at) < age
        });
        if locked_since {
            return;
        }
        match choice {
            Some(choice) => self.choose(id, choice, age),
            None => {
                self.live.unlocked.insert(id.into());
            }
        }
    }

    /// Opens a lock as another device's emergency unlock did, unless it is locked
    /// otherwise here: another way out, or a lock that began after that unlock.
    fn emergency_as(&mut self, id: &str, unlock: &Unlock, age: u64) {
        let now = self.moment(0);
        let Some(profile) = self.data.profiles.get(id).filter(|p| !p.deleted) else {
            return;
        };
        if &profile.value.unlock != unlock || self.holds(&profile.value, now).is_empty() {
            return;
        }
        let newer_interval = self
            .intervals(&profile.value, now)
            .iter()
            .any(|(start, _)| {
                let running = u64::try_from(now.utc - self.utc_of(*start)).unwrap_or(0);
                running + SLACK < age
            });
        let newer_lock_now = self.live.deeds.iter().any(|d| {
            matches!(&d.what, What::LockNow { profile, .. } if profile == id)
                && now.run.saturating_sub(d.at) + SLACK < age
        });
        if newer_interval || newer_lock_now {
            return;
        }
        let used = now.utc.saturating_sub_unsigned(age);
        let last = self.data.emergency.entry(id.into()).or_insert(used);
        *last = (*last).max(used);
        self.open_for_emergency(id, age);
    }

    /// Keeps the newer of each record, unless it would loosen a lock running here.
    fn take_records(&mut self, records: &[Stored], first: bool) -> bool {
        let mut given = Data::default();
        for record in records {
            // One that cannot be read is left out.
            let _ = record.put_in(&mut given);
        }
        if first {
            keep_both(&mut given.groups, &self.data.groups, |into, other| {
                let before = into.apps.len();
                into.apps.extend(other.apps.iter().cloned());
                into.apps.len() > before
            });
            keep_both(&mut given.profiles, &self.data.profiles, join_profiles);
            keep_both(&mut given.sessions, &self.data.sessions, |into, other| {
                let before = into.groups.len();
                into.groups.extend(other.groups.iter().cloned());
                into.groups.len() > before
            });
            keep_both(&mut given.keys, &self.data.keys, |_, _| false);
        }
        let mut all = true;
        // Groups come first for the profiles that use them, and go last.
        let (gone, groups): (Vec<_>, Vec<_>) =
            given.groups.into_iter().partition(|(_, r)| r.deleted);
        for (id, record) in groups {
            all &= self.take_group(id, record);
        }
        for (id, record) in given.profiles {
            all &= self.take_profile(id, record);
        }
        for (id, record) in gone {
            all &= self.take_group(id, record);
        }
        for (id, record) in given.sessions {
            if newer(&record, self.data.sessions.get(&id)) {
                self.data.sessions.insert(id, record);
            }
        }
        for (method, record) in given.keys {
            if newer(&record, self.data.keys.get(&method)) {
                if self.anything_locked() {
                    all = false;
                } else {
                    self.data.keys.insert(method, record);
                }
            }
        }
        all
    }

    fn take_group(&mut self, id: Id, record: Record<Group>) -> bool {
        if !newer(&record, self.data.groups.get(&id)) {
            return true;
        }
        if let Some(own) = self.live_group(&id) {
            let fewer = record.deleted || !record.value.apps.is_superset(&own.apps);
            let used = record.deleted && self.profiles().any(|p| p.groups.contains_key(&id));
            if used || fewer && self.group_locked(&id) {
                return false;
            }
        }
        let previous = self.data.groups.insert(id.clone(), record);
        let free = self.check_free_hour(&self.data).is_ok();
        if !free {
            match previous {
                Some(previous) => self.data.groups.insert(id, previous),
                None => self.data.groups.remove(&id),
            };
        }
        free
    }

    fn take_profile(&mut self, id: Id, record: Record<Profile>) -> bool {
        if !newer(&record, self.data.profiles.get(&id)) {
            return true;
        }
        let locked = self.profile_locked(&id);
        let loosens = locked
            && self
                .data
                .profiles
                .get(&id)
                .is_some_and(|own| record.deleted || !stricter(&own.value, &record.value));
        let value = (!record.deleted).then_some(&record.value);
        if loosens || self.raises_a_locked_time(&id, value) {
            return false;
        }
        let previous = self.data.profiles.insert(id.clone(), record);
        if self.check_free_hour(&self.data).is_err() {
            match previous {
                Some(previous) => self.data.profiles.insert(id, previous),
                None => self.data.profiles.remove(&id),
            };
            return false;
        }
        if !locked {
            self.live.windows.remove(&id);
        }
        true
    }
}

fn newer<T>(given: &Record<T>, own: Option<&Record<T>>) -> bool {
    own.is_none_or(|own| given.changed > own.changed)
}

/// Turns each given record into what both devices hold after their first exchange: nothing
/// removed, the other fields from the newer. `union` adds to the first what only the second
/// has, and says whether it did. Both devices compute the same record and change time, and
/// it is newer than a side that must take it.
fn keep_both<K: Ord, T: Clone + Eq + Serialize>(
    given: &mut BTreeMap<K, Record<T>>,
    own: &BTreeMap<K, Record<T>>,
    union: impl Fn(&mut T, &T) -> bool,
) {
    for (key, given) in given {
        let Some(own) = own.get(key) else { continue };
        let latest = given.changed.max(own.changed);
        match (given.deleted, own.deleted) {
            (true, true) => {}
            // The deletion is ignored.
            (true, false) | (false, true) => {
                let (live, dead) = if given.deleted {
                    (own.changed, given.changed)
                } else {
                    (given.changed, own.changed)
                };
                if given.deleted {
                    given.value = own.value.clone();
                    given.deleted = false;
                }
                given.changed = if live > dead {
                    live
                } else {
                    dead.saturating_add(1)
                };
            }
            (false, false) => {
                let same = given.value == own.value;
                let tie = given.changed == own.changed;
                // Equal times are settled the same way on both sides.
                let text = |value: &T| serde_json::to_string(value).unwrap_or_default();
                let given_wins =
                    given.changed > own.changed || tie && text(&given.value) > text(&own.value);
                let added = if given_wins {
                    union(&mut given.value, &own.value)
                } else {
                    let mut value = own.value.clone();
                    let added = union(&mut value, &given.value);
                    given.value = value;
                    added
                };
                given.changed = if same || !tie && !added {
                    latest
                } else {
                    latest.saturating_add(1)
                };
            }
        }
    }
}

fn join_profiles(into: &mut Profile, other: &Profile) -> bool {
    let mut added = false;
    for (group, rule) in &other.groups {
        match into.groups.entry(group.clone()) {
            Entry::Vacant(free) => {
                free.insert(rule.clone());
                added = true;
            }
            Entry::Occupied(mut own) => {
                for (app, &minutes) in &rule.app_minutes {
                    if let Entry::Vacant(free) = own.get_mut().app_minutes.entry(app.clone()) {
                        free.insert(minutes);
                        added = true;
                    }
                }
            }
        }
    }
    added
}
