//! What the computer keeps: a SQLite database and a copy of it (S-DESK-003).

use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::error::Error;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use afe_lock_core::{Config, Core, Kind, Saved, Stored, Tick};
use rusqlite::{Connection, OpenFlags, params};

/// An id no other item has, here or on another device.
pub fn new_id() -> String {
    let random = RandomState::new().build_hasher().finish();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{nanos:x}-{random:x}")
}

pub type StoreError = Box<dyn Error + Send + Sync>;

/// What could not be read at start. The damaged files are kept under these names.
#[derive(Debug, PartialEq, Eq)]
pub enum Trouble {
    UsedCopy(Vec<PathBuf>),
    StartedEmpty(Vec<PathBuf>),
}

pub struct Store {
    folder: PathBuf,
    /// Choices of the window that are kept but that the core has no use for.
    pub settings: BTreeMap<String, String>,
    /// The pairing data, kept beside the settings and shown to nobody.
    pub sync: String,
    /// The uptime at the last save.
    saved_at: u64,
    /// The uptime when the disk was last seen to have all there is to keep.
    checked_at: u64,
    /// [`Core::content`] as last saved.
    written: Option<Saved>,
    /// The copy does not have the last change yet.
    copy_due: bool,
}

fn table(kind: Kind) -> &'static str {
    match kind {
        Kind::Profile => "profiles",
        Kind::Group => "groups",
        Kind::Session => "sessions",
        Kind::Key => "keys",
    }
}

fn read(path: &Path) -> Result<(Saved, BTreeMap<String, String>), StoreError> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let check: String = db.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    if check != "ok" {
        return Err(check.into());
    }
    let mut records = Vec::new();
    for kind in Kind::ALL {
        let mut rows = db.prepare(&format!(
            "SELECT id, changed, deleted, value FROM {} ORDER BY id",
            table(kind)
        ))?;
        let rows = rows.query_map([], |row| {
            Ok(Stored {
                kind,
                id: row.get(0)?,
                changed: row.get(1)?,
                deleted: row.get(2)?,
                value: row.get(3)?,
            })
        })?;
        for row in rows {
            records.push(row?);
        }
    }
    let state = db.query_row("SELECT value FROM state", [], |row| row.get(0))?;
    let mut rows = db.prepare("SELECT name, value FROM settings")?;
    let settings = rows
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok((Saved { records, state }, settings))
}

/// Replaces what the file holds, all at once or not at all.
fn write(
    path: &Path,
    saved: &Saved,
    settings: &BTreeMap<String, String>,
    sync: &str,
) -> Result<(), StoreError> {
    let mut db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(2))?;
    let change = db.transaction()?;
    for kind in Kind::ALL {
        change.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {0} (id TEXT PRIMARY KEY, changed INTEGER NOT NULL,
             deleted INTEGER NOT NULL, value TEXT NOT NULL);
             DELETE FROM {0};",
            table(kind)
        ))?;
    }
    change.execute_batch(
        "CREATE TABLE IF NOT EXISTS state (value TEXT NOT NULL);
         DELETE FROM state;
         CREATE TABLE IF NOT EXISTS settings (name TEXT PRIMARY KEY, value TEXT NOT NULL);
         DELETE FROM settings;",
    )?;
    for item in &saved.records {
        change.execute(
            &format!("INSERT INTO {} VALUES (?1, ?2, ?3, ?4)", table(item.kind)),
            params![item.id, item.changed, item.deleted, item.value],
        )?;
    }
    change.execute("INSERT INTO state VALUES (?1)", [&saved.state])?;
    for (name, value) in settings {
        change.execute("INSERT INTO settings VALUES (?1, ?2)", [name, value])?;
    }
    if !sync.is_empty() {
        change.execute(
            "INSERT OR REPLACE INTO settings VALUES (?1, ?2)",
            ["sync", sync],
        )?;
    }
    change.commit()?;
    Ok(())
}

/// Renames a file that cannot be read, so that no save writes over it. Its journal goes
/// with it: left behind, it would be applied to the next database of that name.
fn set_aside(path: &Path, at: i64) -> Option<PathBuf> {
    let named = |suffix: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };
    let kept = named(&format!(".damaged-{at}"));
    fs::rename(path, &kept).ok()?;
    // Usually there is none.
    let _ = fs::rename(named("-journal"), named(&format!(".damaged-{at}-journal")));
    Some(kept)
}

impl Store {
    pub const FILE: &str = "afe-lock.db";
    pub const COPY: &str = "afe-lock.copy.db";

    pub fn folder(&self) -> &Path {
        &self.folder
    }
    /// Seconds between two saves of the time being counted.
    const EVERY: u64 = 10;
    /// With nothing new, the seconds between two saves of the time last seen, which is taken
    /// as now if the clock reads earlier after a restart.
    const ALIVE: u64 = 60;

    /// Restores what `folder` holds: the database, else its copy, else nothing.
    pub fn open(folder: &Path, config: Config, tick: Tick) -> (Store, Core, Option<Trouble>) {
        // A folder that cannot be made shows as a failed save.
        let _ = fs::create_dir_all(folder);
        let mut store = Store {
            folder: folder.to_owned(),
            settings: BTreeMap::new(),
            sync: String::new(),
            saved_at: tick.mono,
            checked_at: tick.mono,
            written: None,
            copy_due: false,
        };
        let mut damaged = Vec::new();
        for name in [Store::FILE, Store::COPY] {
            let path = folder.join(name);
            if !path.exists() {
                continue;
            }
            let restored = read(&path).and_then(|(saved, settings)| {
                Ok((Core::load(config.clone(), &saved, tick)?, settings))
            });
            match restored {
                Ok((core, mut settings)) => {
                    store.sync = settings.remove("sync").unwrap_or_default();
                    store.settings = settings;
                    let trouble = (name == Store::COPY).then_some(Trouble::UsedCopy(damaged));
                    return (store, core, trouble);
                }
                Err(_) => damaged.extend(set_aside(&path, tick.utc)),
            }
        }
        let trouble = (!damaged.is_empty()).then_some(Trouble::StartedEmpty(damaged));
        (store, Core::new(config, tick), trouble)
    }

    /// After a change to what is set up or locked: saved at once, and copied.
    pub fn keep(&mut self, core: &Core, tick: Tick) -> Result<(), StoreError> {
        self.copy_due = true;
        self.save(core, tick)
    }

    /// Once a second: saves what is new within 10 seconds, else once a minute, and again
    /// after a failure.
    pub fn tick(&mut self, core: &Core, tick: Tick) -> Result<(), StoreError> {
        // The uptime starts over when the computer restarts.
        let recent = |at: u64, within| {
            tick.mono
                .checked_sub(at)
                .is_some_and(|since| since < within)
        };
        if !self.copy_due {
            if recent(self.checked_at, Store::EVERY) {
                return Ok(());
            }
            if recent(self.saved_at, Store::ALIVE) && self.written == Some(core.content()) {
                self.checked_at = tick.mono;
                return Ok(());
            }
        }
        self.save(core, tick)
    }

    fn save(&mut self, core: &Core, tick: Tick) -> Result<(), StoreError> {
        let saved = core.save();
        write(
            &self.folder.join(Store::FILE),
            &saved,
            &self.settings,
            &self.sync,
        )?;
        if self.copy_due {
            // Built beside the old copy, which stays whole until it is replaced.
            let new = self.folder.join("afe-lock.copy.new");
            let _ = fs::remove_file(&new);
            write(&new, &saved, &self.settings, &self.sync)?;
            fs::rename(&new, self.folder.join(Store::COPY))?;
            self.copy_due = false;
        }
        self.saved_at = tick.mono;
        self.checked_at = tick.mono;
        self.written = Some(core.content());
        Ok(())
    }
}
