//! What is kept on disk and comes back (S-DESK-003).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use afe_lock_core::*;
use afe_lock_desktop::{Store, Trouble, new_id};

/// A data folder of its own, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        Folder(std::env::temp_dir().join(format!("afe-lock-store-{}", new_id())))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn open(&self, seconds: u64) -> (Store, Core, Option<Trouble>) {
        let config = Config {
            device: "desktop".into(),
            platform: Platform::Desktop,
            protected: Default::default(),
        };
        Store::open(&self.0, config, at(seconds))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `seconds` after the start of a test, on a device that has not restarted.
fn at(seconds: u64) -> Tick {
    Tick {
        utc: 1_800_000_000 + seconds as i64,
        offset: 0,
        boot: 1,
        mono: 1000 + seconds,
        synced: false,
    }
}

fn group(id: &str) -> Group {
    Group {
        id: id.into(),
        name: id.into(),
        apps: [App {
            platform: Platform::Desktop,
            id: "game".into(),
        }]
        .into(),
        ..Group::default()
    }
}

/// A group of one app and the profile "work" that locks it, with a daily hour.
fn set_up(core: &mut Core) {
    core.save_group(group("games")).unwrap();
    let rule = Rule {
        daily_minutes: Some(60),
        ..Rule::default()
    };
    let mut profile = Profile {
        id: "work".into(),
        name: "Work".into(),
        daily_days: afe_lock_core::EVERY_DAY.to_vec(),
        groups: BTreeMap::from([("games".into(), rule)]),
        ..Profile::default()
    };
    profile.unlock.gate.methods.insert(Method::Wait);
    profile.unlock.gate.wait_minutes = 5;
    core.save_profile(profile).unwrap();
}

fn locked(core: &Core) -> bool {
    core.block("game").is_some()
}

#[test]
fn test_t_desk_017_everything_is_back_after_a_restart() {
    let folder = Folder::new();
    let (mut store, mut core, trouble) = folder.open(0);
    assert_eq!(trouble, None, "nothing to read is not a trouble");
    set_up(&mut core);
    core.lock_now("work", 30, false).unwrap();
    core.request(&Target::Profile("work".into()), false)
        .unwrap();
    store.settings.insert("theme".into(), "paper".into());
    store.keep(&core, at(0)).unwrap();
    drop(store);

    let (store, core, trouble) = folder.open(60);
    assert_eq!(trouble, None);
    assert!(core.group("games").is_some());
    assert!(core.profile("work").is_some());
    assert!(locked(&core));
    // The wait asked for goes on from where it was.
    assert!(matches!(
        core.wait(&Target::Profile("work".into())),
        Some(Wait::Waiting { left: 240, .. })
    ));
    assert_eq!(store.settings["theme"], "paper");
}

#[test]
fn test_t_desk_018_a_lock_is_on_disk_as_soon_as_it_is_done() {
    let folder = Folder::new();
    let (mut store, mut core, _) = folder.open(0);
    set_up(&mut core);
    store.keep(&core, at(0)).unwrap();
    core.lock_now("work", 30, false).unwrap();
    store.keep(&core, at(1)).unwrap();
    // Killed: nothing else is called.
    std::mem::forget(store);

    assert!(locked(&folder.open(2).1));
}

#[test]
fn test_t_desk_019_at_most_ten_seconds_of_counted_time_are_lost() {
    let folder = Folder::new();
    let (mut store, mut core, _) = folder.open(0);
    set_up(&mut core);
    store.keep(&core, at(0)).unwrap();
    let screen = Screen {
        open: ["game".to_owned()].into(),
        front: ["game".to_owned()].into(),
        locked: false,
    };
    for second in 0..=45 {
        core.tick(at(second), &screen);
        store.tick(&core, at(second)).unwrap();
    }
    std::mem::forget(store);

    let left = folder.open(45).1.time_left("games").unwrap();
    assert!((3555..=3565).contains(&left), "45 s used, {left} s left");
}

#[test]
fn test_t_desk_020_a_damaged_database_is_replaced_by_its_copy() {
    let folder = Folder::new();
    let (mut store, mut core, _) = folder.open(0);
    set_up(&mut core);
    core.lock_now("work", 30, false).unwrap();
    store.keep(&core, at(0)).unwrap();
    fs::write(folder.file(Store::FILE), b"not a database").unwrap();

    let (_, core, trouble) = folder.open(1);
    assert!(locked(&core));
    let Some(Trouble::UsedCopy(damaged)) = trouble else {
        panic!("{trouble:?}");
    };
    assert_eq!(fs::read(&damaged[0]).unwrap(), b"not a database");
}

#[test]
fn test_t_desk_021_two_damaged_files_are_both_kept() {
    let folder = Folder::new();
    let (mut store, mut core, _) = folder.open(0);
    set_up(&mut core);
    store.keep(&core, at(0)).unwrap();
    for name in [Store::FILE, Store::COPY] {
        fs::write(folder.file(name), name).unwrap();
    }

    let (mut store, core, trouble) = folder.open(1);
    assert!(core.profile("work").is_none() && !locked(&core));
    let Some(Trouble::StartedEmpty(damaged)) = trouble else {
        panic!("{trouble:?}");
    };
    // Saving again leaves them as they are.
    store.keep(&core, at(2)).unwrap();
    let kept: Vec<_> = damaged.iter().map(|f| fs::read(f).unwrap()).collect();
    assert_eq!(kept, [Store::FILE.as_bytes(), Store::COPY.as_bytes()]);
}

#[test]
fn test_t_desk_022_a_failed_save_is_reported_and_tried_again() {
    let folder = Folder::new();
    let (mut store, mut core, _) = folder.open(0);
    set_up(&mut core);
    core.lock_now("work", 30, false).unwrap();
    store.keep(&core, at(0)).unwrap();
    // A folder where the database was: nothing can be written there.
    let database = folder.file(Store::FILE);
    fs::remove_file(&database).unwrap();
    fs::create_dir(&database).unwrap();

    core.save_group(group("later")).unwrap();
    assert!(store.keep(&core, at(1)).is_err());
    assert!(store.tick(&core, at(2)).is_err(), "tried again at once");
    assert!(locked(&core));

    fs::remove_dir(&database).unwrap();
    store.tick(&core, at(3)).unwrap();
    assert!(folder.open(4).1.group("later").is_some());
}

#[test]
fn test_t_desk_042_with_nothing_new_it_is_written_once_a_minute() {
    let folder = Folder::new();
    let (mut store, mut core, _) = folder.open(0);
    set_up(&mut core);
    core.lock_now("work", 30, false).unwrap();
    store.keep(&core, at(0)).unwrap();
    let database = folder.file(Store::FILE);
    let idle = Screen {
        open: [].into(),
        front: [].into(),
        locked: false,
    };
    let mut writes = 0;
    for second in 1..=180 {
        // Taken away each time: it is back only if it was written.
        let aside = folder.file("aside");
        fs::rename(&database, &aside).unwrap();
        core.tick(at(second), &idle);
        store.tick(&core, at(second)).unwrap();
        if database.exists() {
            writes += 1;
        } else {
            fs::rename(&aside, &database).unwrap();
        }
    }

    assert!((3..=4).contains(&writes), "written {writes} times");
    assert!(locked(&folder.open(181).1));
}

/// Makes the next saves fail halfway, after the items and before the running state.
fn cut_short(database: &Path) {
    rusqlite::Connection::open(database)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER cut BEFORE INSERT ON state BEGIN SELECT RAISE(ABORT, 'cut'); END",
        )
        .unwrap();
}

#[test]
fn test_t_desk_023_a_save_cut_short_leaves_the_data_as_before() {
    let folder = Folder::new();
    let (mut store, mut core, _) = folder.open(0);
    set_up(&mut core);
    store.keep(&core, at(0)).unwrap();
    cut_short(&folder.file(Store::FILE));

    core.save_group(group("half")).unwrap();
    assert!(store.keep(&core, at(1)).is_err());

    let (_, core, trouble) = folder.open(2);
    assert_eq!(trouble, None);
    assert!(core.group("games").is_some() && core.group("half").is_none());
}

#[test]
fn test_t_desk_032_an_item_made_after_a_restart_replaces_none() {
    let folder = Folder::new();
    for start in [0, 60] {
        let (mut store, mut core, _) = folder.open(start);
        core.save_group(group(&new_id())).unwrap();
        store.keep(&core, at(start)).unwrap();
    }
    assert_eq!(folder.open(120).1.groups().count(), 2);
}
