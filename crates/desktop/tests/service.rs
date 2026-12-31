//! What the service does for the window and on its own (S-DESK-003, S-DESK-004).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;

use afe_lock_core::*;
use afe_lock_desktop::*;

#[path = "common/system.rs"]
mod system;
use system::*;

/// A service on a pretend desktop with one game running, and a data folder of its own.
struct Sim {
    folder: PathBuf,
    service: Service<Fake>,
    seconds: u64,
}

impl Drop for Sim {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn at(seconds: u64) -> Tick {
    Tick {
        utc: 1_800_000_000 + seconds as i64,
        offset: 0,
        boot: 1,
        mono: 100 + seconds,
        synced: false,
    }
}

fn desktop() -> Fake {
    let mut fake = Fake {
        entries: vec![entry("game"), entry("chat")],
        ..Fake::default()
    };
    run(&mut fake, "game", 10);
    fake
}

impl Sim {
    fn new() -> Sim {
        let folder = std::env::temp_dir().join(format!("afe-lock-service-{}", new_id()));
        let service = Service::open(&folder, desktop(), at(0));
        Sim {
            folder,
            service,
            seconds: 0,
        }
    }

    fn pass(&mut self, seconds: u64) -> Vec<Report> {
        (0..seconds)
            .map(|_| {
                self.seconds += 1;
                self.service.tick(at(self.seconds))
            })
            .collect()
    }

    fn ok(&mut self, request: Request) -> Option<String> {
        match self.service.handle(request).unwrap() {
            Response::Done(said) => said,
            Response::State(_) => panic!("not a state"),
        }
    }

    fn state(&mut self) -> State {
        match self.service.handle(Request::State).unwrap() {
            Response::State(state) => *state,
            Response::Done(_) => panic!("a state"),
        }
    }

    /// Group `fun` with the game, in profile `p`.
    fn set_up(&mut self) {
        self.ok(Request::SaveGroup(Group {
            id: "fun".into(),
            name: "Fun".into(),
            apps: [App {
                platform: Platform::Desktop,
                id: "game".into(),
            }]
            .into(),
            ..Group::default()
        }));
        self.ok(Request::SaveProfile(Profile {
            id: "p".into(),
            name: "Work".into(),
            groups: [("fun".to_owned(), Rule::default())].into(),
            ..Profile::default()
        }));
    }

    fn lock(&mut self) {
        self.ok(Request::LockNow {
            profile: "p".into(),
            minutes: 30,
        });
    }
}

#[test]
fn test_t_desk_070_the_top_bar_brings_the_window_forward_or_asks_for_one() {
    let mut sim = Sim::new();
    let window = |id: u32, class: &str| Window {
        id,
        pid: 100 + id,
        class: class.into(),
        focused: false,
        scope: None,
    };
    // Its own warning is not the app's window.
    sim.service.system_mut().windows = vec![window(1, WARNING_WINDOW), window(2, "game")];
    assert!(
        !sim.service.show_window(),
        "none open: one is to be started"
    );
    sim.service.system_mut().windows.push(window(3, APP_WINDOW));
    assert!(sim.service.show_window());
    assert_eq!(sim.service.system_mut().activated, [3]);
}

#[test]
fn test_t_desk_026_a_locked_app_is_closed_and_blocked_with_no_window() {
    let mut sim = Sim::new();
    sim.set_up();
    sim.pass(1);
    sim.lock();
    let warned = sim.pass(1);
    assert!(warned[0].show_warning);
    sim.pass(75);
    assert!(!sim.service.system_mut().ended.is_empty(), "closed");

    // Opened again during the lock.
    sim.service.system_mut().windows.clear();
    sim.service.system_mut().processes.clear();
    sim.pass(1);
    run(sim.service.system_mut(), "game", 11);
    let reports = sim.pass(2);
    let blocked: Vec<&str> = reports
        .iter()
        .flat_map(|r| &r.blocked)
        .map(|b| b.name.as_str())
        .collect();
    assert_eq!(blocked, ["game name"]);
}

#[test]
fn what_is_asked_is_saved_before_the_answer() {
    let mut sim = Sim::new();
    sim.set_up();
    sim.lock();
    // Killed at once: opened again from the same folder.
    let folder = sim.folder.clone();
    let mut again = Sim::new();
    again.service = Service::open(&folder, desktop(), at(1));
    let state = again.state();
    assert_eq!(state.groups.len(), 1);
    assert!(state.profiles[0].status.locked_until.is_some());
}

#[test]
fn the_state_lists_apps_with_what_is_open() {
    let mut sim = Sim::new();
    sim.pass(1);
    let apps = sim.state().apps;
    let open: Vec<(&str, bool)> = apps.iter().map(|a| (a.id.as_str(), a.open)).collect();
    assert_eq!(open, [("game", true), ("chat", false)]);
}

#[test]
fn a_lock_is_refused_while_windows_cannot_be_seen_and_it_is_said() {
    let mut sim = Sim::new();
    sim.set_up();
    sim.service.system_mut().extension_off = true;
    let refused = sim.service.handle(Request::LockNow {
        profile: "p".into(),
        minutes: 30,
    });
    assert!(refused.unwrap_err().contains("Window Calls"));
    sim.pass(1);
    assert!(sim.state().problems[0].contains("Window Calls"));
}

#[test]
fn a_group_in_use_names_the_profiles() {
    let mut sim = Sim::new();
    sim.set_up();
    let refused = sim.service.handle(Request::DeleteGroup("fun".into()));
    assert_eq!(refused.unwrap_err(), "Used by the profile Work");
}

#[test]
fn a_failed_save_is_said_and_stops_being_said_once_saved() {
    let mut sim = Sim::new();
    sim.set_up();
    let database = sim.folder.join(Store::FILE);
    fs::remove_file(&database).unwrap();
    fs::create_dir(&database).unwrap();
    let said = sim.service.handle(Request::LockNow {
        profile: "p".into(),
        minutes: 30,
    });
    assert!(said.is_ok(), "it holds even if it is not saved");
    assert!(sim.state().problems[0].contains("could not be saved"));
    assert!(sim.state().profiles[0].status.locked_until.is_some());

    fs::remove_dir(&database).unwrap();
    sim.pass(1);
    assert!(sim.state().problems.is_empty());
}

#[test]
fn a_backup_leaves_and_comes_back() {
    let mut sim = Sim::new();
    sim.set_up();
    let backup = sim.ok(Request::Export).unwrap();
    let mut other = Sim::new();
    other.ok(Request::Import(backup));
    assert_eq!(other.state().groups[0].name, "Fun");
}

#[test]
fn a_setting_is_kept() {
    let mut sim = Sim::new();
    sim.ok(Request::Set {
        name: "palette".into(),
        value: "ocean".into(),
    });
    let folder = sim.folder.clone();
    let mut again = Sim::new();
    again.service = Service::open(&folder, desktop(), at(1));
    assert_eq!(again.state().settings["palette"], "ocean");
}

#[test]
fn test_t_desk_060_a_backup_brings_back_the_colours_and_the_clock() {
    let set = |name: &str, value: &str| Request::Set {
        name: name.into(),
        value: value.into(),
    };
    let chosen = [("hours", "12"), ("mode", "dark"), ("palette", "ocean")];
    let mut sim = Sim::new();
    sim.set_up();
    for (name, value) in chosen.into_iter().chain([("view", "list")]) {
        sim.ok(set(name, value));
    }
    let backup = sim.ok(Request::Export).unwrap();

    let mut other = Sim::new();
    other.ok(Request::Import(backup.clone()));
    let folder = other.folder.clone();
    other.service = Service::open(&folder, desktop(), at(1));
    let restored = other.state().settings;
    let restored: Vec<(&str, &str)> = restored
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()))
        .collect();
    assert_eq!(restored, chosen);

    let mut locked = Sim::new();
    locked.set_up();
    locked.lock();
    assert!(
        locked
            .service
            .handle(Request::Import(backup.clone()))
            .is_err()
    );
    assert!(locked.state().settings.is_empty());

    // Made before settings were part of it.
    let mut old: serde_json::Value = serde_json::from_str(&backup).unwrap();
    old.as_object_mut().unwrap().remove("settings");
    let mut fresh = Sim::new();
    fresh.ok(Request::Import(old.to_string()));
    assert_eq!(fresh.state().groups[0].name, "Fun");
    assert!(fresh.state().settings.is_empty());
}

#[test]
fn test_t_desk_061_a_backup_names_the_apps_of_its_groups() {
    use base64::Engine as _;
    use sha2::Digest as _;
    let png = b"\x89PNG\r\n\x1a\nicon";
    let digest = sha2::Sha256::digest(png);
    let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    let data = base64::engine::general_purpose::STANDARD.encode(png);

    let mut sim = Sim::new();
    sim.set_up();
    let backup = sim.ok(Request::Export).unwrap();
    let mut backup: serde_json::Value = serde_json::from_str(&backup).unwrap();
    assert_eq!(backup["apps"][0]["id"], "game");
    assert!(backup["apps"][0]["name"].is_string());

    // A phone's app as another backup writes it, then entries that are not sound.
    backup["apps"] = serde_json::json!([
        { "platform": "Phone", "id": "com.discord", "name": "Discord",
          "icon": { "digest": digest, "data": data } },
        { "platform": "Phone", "id": "com.long", "name": "x".repeat(500),
          "icon": { "digest": "0".repeat(64), "data": data } },
        { "platform": "Toaster" },
    ]);
    let mut other = Sim::new();
    other.ok(Request::Import(backup.to_string()));
    other.service = Service::open(&other.folder.clone(), desktop(), at(1));
    let known = other.state().known;
    assert_eq!(known.len(), 2);
    assert_eq!(known[0].name, "Discord");
    assert_eq!(fs::read(known[0].icon.as_ref().unwrap()).unwrap(), png);
    assert_eq!(known[1].name.len(), 100);
    assert!(known[1].icon.is_none(), "not what its digest says");
}

#[test]
fn test_t_desk_076_each_change_is_answered_with_what_was_done() {
    let mut sim = Sim::new();
    sim.set_up();
    let session = Session {
        id: "f".into(),
        name: "Deep".into(),
        icon: "star".into(),
        groups: ["fun".to_owned()].into(),
        mode: Mode::Timer { minutes: 25 },
        stop: None,
        devices: Devices::This,
        on_open: OnOpen::Close,
    };
    let set = |name: &str, value: &str| Request::Set {
        name: name.into(),
        value: value.into(),
    };
    for (request, said) in [
        (Request::Save(session.clone()), "Focus saved"),
        (Request::Start(session.clone()), "Focus started"),
        (Request::Stop("f".into()), "Stopped"),
        (Request::Forget("f".into()), "Focus deleted"),
        (
            Request::LockNow {
                profile: "p".into(),
                minutes: 30,
            },
            "Locked",
        ),
        (set("hours", "12"), "Clock changed"),
        (set("mode", "dark"), "Colours changed"),
        (set("language", "en"), "Language changed"),
    ] {
        assert_eq!(sim.ok(request).as_deref(), Some(said));
    }
    assert_eq!(sim.ok(set("view", "grid")), None, "the page shows it");
    sim.pass(31 * 60);
    assert_eq!(
        sim.ok(Request::DeleteProfile("p".into())).as_deref(),
        Some("Profile deleted")
    );
    assert_eq!(
        sim.ok(Request::DeleteGroup("fun".into())).as_deref(),
        Some("Group deleted")
    );
}
