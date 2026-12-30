//! The items as the platform keeps them, one table per kind (S-DESK-003).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::core::Data;
use crate::model::{Profile, Record};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Profile,
    Group,
    Session,
    Key,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Profile, Kind::Group, Kind::Session, Kind::Key];
}

/// One item, with what replication needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    pub kind: Kind,
    pub id: String,
    pub changed: i64,
    pub deleted: bool,
    pub value: String,
}

/// Everything a device keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub records: Vec<Stored>,
    /// Running locks and time spent: not an item.
    pub state: String,
}

fn row<T: Serialize>(kind: Kind, id: String, record: &Record<T>) -> Stored {
    Stored {
        kind,
        id,
        changed: record.changed,
        deleted: record.deleted,
        // Maps with string keys and plain values: serializing cannot fail.
        value: serde_json::to_string(&record.value).unwrap_or_default(),
    }
}

pub(crate) fn stored(data: &Data) -> Vec<Stored> {
    let profiles = data
        .profiles
        .iter()
        .map(|(id, r)| row(Kind::Profile, id.clone(), r));
    let groups = data
        .groups
        .iter()
        .map(|(id, r)| row(Kind::Group, id.clone(), r));
    let sessions = data
        .sessions
        .iter()
        .map(|(id, r)| row(Kind::Session, id.clone(), r));
    let keys = data.keys.iter().map(|(method, r)| {
        let id = serde_json::to_string(method).unwrap_or_default();
        row(Kind::Key, id, r)
    });
    profiles.chain(groups).chain(sessions).chain(keys).collect()
}

impl Stored {
    fn record<T: DeserializeOwned>(&self) -> Option<Record<T>> {
        Some(Record {
            changed: self.changed,
            deleted: self.deleted,
            value: serde_json::from_str(&self.value).ok()?,
        })
    }

    /// `None`: it cannot be read.
    pub(crate) fn put_in(&self, data: &mut Data) -> Option<()> {
        // A profile is given its type as it is read.
        let settled = |mut record: Record<Profile>| {
            record.value.settle();
            record
        };
        let id = self.id.clone();
        match self.kind {
            Kind::Profile => {
                data.profiles.insert(id, settled(self.record()?));
            }
            Kind::Group => {
                data.groups.insert(id, self.record()?);
            }
            Kind::Session => {
                data.sessions.insert(id, self.record()?);
            }
            Kind::Key => {
                let method = serde_json::from_str(&self.id).ok()?;
                data.keys.insert(method, self.record()?);
            }
        }
        Some(())
    }
}
