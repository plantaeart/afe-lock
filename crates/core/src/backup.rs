//! Everything kept for good, to one file and back (S-CORE-006).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::core::{Core, Data};
use crate::model::*;

const FORMAT: &str = "afe-lock-backup";
const VERSION: u32 = 1;

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct File<T> {
    format: String,
    version: u32,
    data: T,
}

/// Keeps the newer change of each record.
fn merge<K: Ord, T>(into: &mut BTreeMap<K, Record<T>>, from: BTreeMap<K, Record<T>>) {
    for (key, record) in from {
        if into
            .get(&key)
            .is_none_or(|own| record.changed > own.changed)
        {
            into.insert(key, record);
        }
    }
}

impl Core {
    pub fn export(&self) -> String {
        // Maps with string keys and plain values: serializing cannot fail.
        serde_json::to_string(&File {
            format: FORMAT.to_owned(),
            version: VERSION,
            data: &self.data,
        })
        .unwrap_or_default()
    }

    /// Restores a backup. Locks now and sessions are not part of it.
    pub fn import(&mut self, backup: &str) -> Result<(), Refusal> {
        if self.anything_locked() {
            return Err(Refusal::Locked);
        }
        let header: Header = serde_json::from_str(backup).map_err(|_| Refusal::NotABackup)?;
        if header.format != FORMAT {
            return Err(Refusal::NotABackup);
        }
        if header.version > VERSION {
            return Err(Refusal::NewerBackup);
        }
        let file: File<Data> = serde_json::from_str(backup).map_err(|_| Refusal::NotABackup)?;

        // Merged apart, so that a refusal leaves the data as it was.
        let mut data = self.data.clone();
        let mut new = file.data;
        new.profiles.values_mut().for_each(|r| r.value.settle());
        merge(&mut data.profiles, new.profiles);
        merge(&mut data.groups, new.groups);
        merge(&mut data.sessions, new.sessions);
        merge(&mut data.keys, new.keys);
        for (group, usage) in new.usage {
            let own = data.usage.entry(group).or_default();
            if usage.date > own.date {
                *own = usage;
            } else if usage.date == own.date {
                for (device, seconds) in usage.by_device {
                    let total = own.by_device.entry(device).or_default();
                    *total = (*total).max(seconds);
                }
            }
        }
        for (profile, last) in new.emergency {
            let own = data.emergency.entry(profile).or_insert(last);
            *own = (*own).max(last);
        }
        self.check_free_hour(&data)?;
        self.data = data;
        let profiles: Vec<Id> = self.data.profiles.keys().cloned().collect();
        for profile in profiles {
            self.live.windows.remove(&profile);
        }
        Ok(())
    }
}
