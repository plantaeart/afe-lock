//! The ways out of a lock (S-CORE-003).

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

use crate::core::{Core, Pause, Pending};
use crate::model::*;

/// How long a finished wait, or a key just presented, can be confirmed.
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

    /// Confirms a wait that is over.
    pub fn confirm(&mut self, target: &Target, until: Until) -> Result<(), Refusal> {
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
        let confirm = match target {
            Target::Profile(id) => self
                .data
                .profiles
                .get(id)
                .map(|p| p.value.unlock.gate.confirm),
            Target::Session(_) => Some(self.gate(target)?.confirm),
        };
        if confirm == Some(Confirm::WithinFiveMinutes)
            && self.clock.run > pending.ready + CONFIRM_SECONDS
        {
            return Err(Refusal::TooLate);
        }
        self.live.pending.retain(|(t, _)| t != target);
        if pending.emergency
            && let Target::Profile(id) = target
        {
            self.data.emergency.insert(id.clone(), self.clock.utc);
        }
        self.open_lock(target, until, pending.emergency);
        self.opened(target, until, pending.emergency);
        Ok(())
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

    /// Presents a scanned or typed code.
    pub fn present(
        &mut self,
        target: &Target,
        method: Method,
        code: &str,
        until: Until,
    ) -> Result<(), Refusal> {
        self.check_key(target, method, code)?;
        self.open_lock(target, until, false);
        self.opened(target, until, false);
        Ok(())
    }

    pub(crate) fn open_lock(&mut self, target: &Target, until: Until, emergency: bool) {
        let id = match target {
            Target::Session(id) => {
                self.live.running.remove(id);
                return;
            }
            Target::Profile(id) => id,
        };
        let Some(profile) = self.data.profiles.get(id).map(|p| &p.value) else {
            return;
        };
        match until {
            Until::Minutes => {
                let pause = Pause {
                    end: self.clock.run + u64::from(profile.unlock.minutes) * 60,
                    emergency,
                };
                self.live.pause.insert(id.clone(), pause);
            }
            Until::NextPeriod => {
                let now = self.moment(0);
                let intervals: Vec<_> = self.intervals(profile, now);
                // A used-up time stays shut unless this is the emergency unlock.
                let used_up: Vec<String> = self
                    .holds(profile, now)
                    .iter()
                    .filter(|_| emergency)
                    .filter_map(|h| h.timed.map(|t| t.key().into_owned()))
                    .collect();
                self.remember_windows();
                self.live
                    .opened_windows
                    .entry(id.clone())
                    .or_default()
                    .extend(intervals.into_iter().map(|(start, _)| start));
                let opened = self.live.opened_time.entry(id.clone()).or_default();
                for timed in used_up {
                    opened.insert(timed, now.local.date());
                }
                self.live.lock_now.remove(id);
                self.live.pause.remove(id);
            }
        }
    }
}
