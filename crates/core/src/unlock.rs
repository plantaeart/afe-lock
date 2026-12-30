//! The ways out of a lock (S-CORE-003).

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

use crate::core::{Core, Off, Pause, Pending};
use crate::model::*;
use crate::share::What;

/// How long a key just read can still be presented.
pub const CONFIRM_SECONDS: u64 = 5 * 60;
const EMERGENCY_WAIT_SECONDS: u64 = 3600;
pub(crate) const EMERGENCY_EVERY_SECONDS: i64 = 7 * 86_400;

pub(crate) fn fingerprint(code: &str) -> String {
    Sha256::digest(code.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Core {
    /// The friction in front of a target that is locked now.
    fn gate(&self, target: &Target) -> Result<&Gate, Refusal> {
        if !self.is_locked(target) {
            return Err(Refusal::NotLocked);
        }
        match target {
            // Used-up time alone: only the emergency unlock is left.
            Target::Profile(id) if self.status(id).is_some_and(|s| s.used_up_only) => {
                return Err(Refusal::UsedUp);
            }
            Target::Profile(id) => self.data.profiles.get(id).map(|p| &p.value.unlock.gate),
            Target::Session(id) => {
                let running = self.live.running.get(id).ok_or(Refusal::NotLocked)?;
                running.session.stop.as_ref()
            }
        }
        .ok_or(Refusal::MethodNotAllowed)
    }

    /// Starts the wait of the wait method, or of the emergency unlock.
    pub fn request(&mut self, target: &Target, emergency: bool) -> Result<(), Refusal> {
        if !self.is_locked(target) {
            return Err(Refusal::NotLocked);
        }
        let wait = if emergency {
            let Target::Profile(id) = target else {
                return Err(Refusal::MethodNotAllowed);
            };
            if !self
                .data
                .profiles
                .get(id)
                .is_some_and(|p| p.value.unlock.emergency)
            {
                return Err(Refusal::MethodNotAllowed);
            }
            if self
                .data
                .emergency
                .get(id)
                .is_some_and(|last| self.clock.utc - last < EMERGENCY_EVERY_SECONDS)
            {
                return Err(Refusal::EmergencyAlreadyUsed);
            }
            EMERGENCY_WAIT_SECONDS
        } else {
            let gate = self.gate(target)?;
            if !gate.methods.contains(&Method::Wait) {
                return Err(Refusal::MethodNotAllowed);
            }
            u64::from(gate.wait_minutes) * 60
        };
        let pending = Pending {
            ready: self.clock.run + wait,
            emergency,
        };
        self.live.pending.retain(|(t, _)| t != target);
        self.live.pending.push((target.clone(), pending));
        Ok(())
    }

    /// Confirms a wait that is over: a profile becomes unlockable, a session stops. The
    /// emergency unlock opens every lock until the next one.
    pub fn confirm(&mut self, target: &Target) -> Result<(), Refusal> {
        if !self.is_locked(target) {
            return Err(Refusal::NotLocked);
        }
        let &(_, pending) = self
            .live
            .pending
            .iter()
            .find(|(t, _)| t == target)
            .ok_or(Refusal::NotYet)?;
        if self.clock.run < pending.ready {
            return Err(Refusal::NotYet);
        }
        let gate = match target {
            Target::Profile(id) => {
                let profile = self.data.profiles.get(id).ok_or(Refusal::Unknown)?;
                &profile.value.unlock.gate
            }
            Target::Session(_) => self.gate(target)?,
        };
        if gate.confirm == Confirm::Within
            && self.clock.run > pending.ready + u64::from(gate.confirm_minutes) * 60
        {
            return Err(Refusal::TooLate);
        }
        self.live.pending.retain(|(t, _)| t != target);
        match target {
            Target::Session(id) => self.stop_unlocked(id),
            Target::Profile(id) => {
                if pending.emergency {
                    self.data.emergency.insert(id.clone(), self.clock.utc);
                    self.open_until_next_lock(id);
                } else {
                    self.live.unlocked.insert(id.clone());
                }
                self.did_unlock(id, None, pending.emergency);
            }
        }
        Ok(())
    }

    /// Opens an unlockable profile for some minutes, or turns it off.
    pub fn open(&mut self, profile: &str, choice: Choice) -> Result<(), Refusal> {
        if self.data.profiles.get(profile).is_none_or(|p| p.deleted) {
            return Err(Refusal::Unknown);
        }
        if let Choice::Minutes(minutes) = choice
            && !OPEN_MINUTES.contains(&minutes)
        {
            return Err(Refusal::MethodNotAllowed);
        }
        if !self.is_unlockable(profile) {
            return Err(Refusal::Locked);
        }
        self.choose(profile, choice, 0);
        self.did_unlock(profile, Some(choice), false);
        Ok(())
    }

    /// Locks a profile again: its next unlock waits again.
    pub fn relock(&mut self, profile: &str) -> Result<(), Refusal> {
        if self.data.profiles.get(profile).is_none_or(|p| p.deleted) {
            return Err(Refusal::Unknown);
        }
        self.lock_again(profile);
        self.drop_wait(profile);
        self.did(What::Relock {
            profile: profile.to_owned(),
        });
        Ok(())
    }

    pub(crate) fn is_unlockable(&self, profile: &str) -> bool {
        self.live.unlocked.contains(profile)
            && !self.live.off.contains_key(profile)
            && self
                .live
                .pause
                .get(profile)
                .is_none_or(|p| p.end <= self.clock.run)
    }

    /// Takes back the way out: no longer unlockable, open or off.
    pub(crate) fn lock_again(&mut self, profile: &str) {
        self.live.unlocked.remove(profile);
        self.live.off.remove(profile);
        self.live.pause.remove(profile);
    }

    /// The wait method's wait, not the emergency one.
    fn drop_wait(&mut self, profile: &str) {
        self.live
            .pending
            .retain(|(t, p)| p.emergency || !matches!(t, Target::Profile(id) if id == profile));
    }

    /// Applies a choice made `age` seconds ago.
    pub(crate) fn choose(&mut self, id: &str, choice: Choice, age: u64) {
        let Some(profile) = self.data.profiles.get(id).map(|p| &p.value) else {
            return;
        };
        match choice {
            Choice::Minutes(minutes) => {
                // What a paired device says is checked too.
                if !OPEN_MINUTES.contains(&minutes) {
                    return;
                }
                self.live.off.remove(id);
                let left = (u64::from(minutes) * 60).saturating_sub(age);
                if left > 0 {
                    let end = self.clock.run + left;
                    self.live.pause.insert(id.into(), Pause { end });
                } else {
                    self.live.pause.remove(id);
                }
            }
            Choice::Off => {
                let now = self.moment(0);
                let used_up = self
                    .holds(profile, now)
                    .iter()
                    .filter_map(|h| h.timed.map(|t| t.key().into_owned()))
                    .collect();
                let off = Off {
                    date: now.local.date(),
                    used_up,
                };
                self.live.pause.remove(id);
                self.live.off.insert(id.into(), off);
            }
        }
        self.live.unlocked.insert(id.into());
    }

    fn stop_unlocked(&mut self, session: &str) {
        self.live.running.remove(session);
        self.did(What::Stop {
            session: session.to_owned(),
        });
    }

    fn did_unlock(&mut self, profile: &str, choice: Option<Choice>, emergency: bool) {
        let Some(record) = self.data.profiles.get(profile) else {
            return;
        };
        let unlock = record.value.unlock.clone();
        self.did(What::Open {
            profile: profile.to_owned(),
            choice,
            emergency,
            unlock,
        });
    }

    /// The methods whose object is registered.
    pub fn keys(&self) -> BTreeSet<Method> {
        let registered = self.data.keys.iter().filter(|(_, key)| !key.deleted);
        registered.map(|(&method, _)| method).collect()
    }

    /// Whether this code would open the target now; [`Core::present`] does it.
    pub fn check_key(&self, target: &Target, method: Method, code: &str) -> Result<(), Refusal> {
        if method == Method::Wait || !self.gate(target)?.methods.contains(&method) {
            return Err(Refusal::MethodNotAllowed);
        }
        let registered = self.data.keys.get(&method).filter(|k| !k.deleted);
        if registered.is_none_or(|k| k.value != fingerprint(code)) {
            return Err(Refusal::WrongKey);
        }
        Ok(())
    }

    /// Whether a lock with this gate can be left before its end. Objects are read by a
    /// phone only.
    pub(crate) fn way_out(&self, gate: &Gate) -> bool {
        gate.methods.iter().any(|method| {
            *method == Method::Wait
                || self.config.platform == Platform::Phone
                    && self.data.keys.get(method).is_some_and(|k| !k.deleted)
        })
    }

    /// Presents a scanned or typed code: a profile becomes unlockable, a session stops.
    pub fn present(&mut self, target: &Target, method: Method, code: &str) -> Result<(), Refusal> {
        self.check_key(target, method, code)?;
        match target {
            Target::Session(id) => self.stop_unlocked(id),
            Target::Profile(id) => {
                self.drop_wait(id);
                self.live.unlocked.insert(id.clone());
                self.did_unlock(id, None, false);
            }
        }
        Ok(())
    }

    /// The emergency unlock: every lock of the profile, used-up times included.
    pub(crate) fn open_until_next_lock(&mut self, id: &str) {
        let Some(profile) = self.data.profiles.get(id).map(|p| &p.value) else {
            return;
        };
        let now = self.moment(0);
        let intervals: Vec<_> = self.intervals(profile, now);
        let used_up: Vec<String> = self
            .holds(profile, now)
            .iter()
            .filter_map(|h| h.timed.map(|t| t.key().into_owned()))
            .collect();
        self.remember_windows();
        self.live
            .opened_windows
            .entry(id.into())
            .or_default()
            .extend(intervals.into_iter().map(|(start, _)| start));
        let opened = self.live.opened_time.entry(id.into()).or_default();
        for timed in used_up {
            opened.insert(timed, now.local.date());
        }
        self.live.lock_now.remove(id);
        self.live.pause.remove(id);
    }
}
