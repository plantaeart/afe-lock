//! S-SYNC-001 and S-SYNC-002: two services pairing and sharing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

use afe_lock_core::*;
use afe_lock_desktop::*;
use serde_json::json;

#[path = "common/system.rs"]
mod system;
use system::*;

fn at(seconds: u64) -> Tick {
    Tick {
        utc: 1_800_000_000 + seconds as i64,
        offset: 0,
        boot: 1,
        mono: 100 + seconds,
        synced: false,
    }
}

fn system(phone: bool) -> Fake {
    Fake {
        entries: vec![entry(if phone { "play" } else { "game" })],
        phone,
        ..Fake::default()
    }
}

/// A service with a data folder of its own and an identity, as the network would give it.
struct Device {
    folder: PathBuf,
    service: Service<Fake>,
    key: &'static str,
    seconds: u64,
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Device {
    fn new(key: &'static str) -> Device {
        let folder = std::env::temp_dir().join(format!("afe-lock-share-{}", new_id()));
        let mut service = Service::open(&folder, system(key.starts_with("phone")), at(0));
        service.set_identity(format!("secret-of-{key}"), key.into());
        service.set_address(json!("here"));
        Device {
            folder,
            service,
            key,
            seconds: 0,
        }
    }

    fn reopen(&mut self) {
        let phone = self.key.starts_with("phone");
        self.service = Service::open(&self.folder, system(phone), at(self.seconds));
        self.service.set_address(json!("here"));
    }

    fn pass(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.seconds += 1;
            self.service.tick(at(self.seconds));
        }
    }

    fn ok(&mut self, request: Request) {
        self.service.handle(request).unwrap();
    }

    fn state(&mut self) -> State {
        match self.service.handle(Request::State).unwrap() {
            Response::State(state) => *state,
            Response::Done(_) => panic!("a state"),
        }
    }

    fn devices(&mut self) -> Vec<String> {
        self.state().devices.into_iter().map(|d| d.name).collect()
    }

    fn groups(&mut self) -> usize {
        self.state().groups.len()
    }

    fn code(&mut self) -> String {
        self.ok(Request::Pair);
        self.state().code.unwrap()
    }

    fn save_group(&mut self, id: &str, app: &str) {
        let platform = self.state().platform;
        self.ok(Request::SaveGroup(Group {
            id: id.into(),
            name: id.into(),
            apps: [App {
                platform,
                id: app.into(),
            }]
            .into(),
            ..Group::default()
        }));
    }

    fn lock(&mut self) {
        self.save_group("fun", "game");
        self.ok(Request::SaveProfile(Profile {
            id: "p".into(),
            name: "Work".into(),
            groups: [("fun".to_owned(), Rule::default())].into(),
            ..Profile::default()
        }));
        self.ok(Request::LockNow {
            profile: "p".into(),
            minutes: 30,
        });
    }

    fn locked(&mut self) -> bool {
        let state = self.state();
        state
            .profiles
            .iter()
            .any(|p| p.status.locked_until.is_some())
    }
}

/// Every call `from` has to make, answered by `to`.
fn call(from: &mut Device, to: &mut Device) {
    for due in from.service.calls() {
        let message = from.service.message(&due.peer);
        let reply = to.service.answer(from.key, message);
        from.service.heard(&due.peer, reply);
    }
}

fn paired() -> (Device, Device) {
    let (mut laptop, mut phone) = (Device::new("laptop-key"), Device::new("phone-key"));
    let code = laptop.code();
    phone.ok(Request::Join(code));
    call(&mut phone, &mut laptop);
    (laptop, phone)
}

#[test]
fn test_t_desk_043_a_phone_that_scans_the_code_is_paired() {
    let (mut laptop, mut phone) = paired();
    assert_eq!(laptop.devices(), ["Phone"]);
    assert_eq!(phone.devices(), ["Laptop"]);
    assert_eq!(laptop.state().code, None, "good once");
}

#[test]
fn test_t_desk_044_an_old_used_or_foreign_code_pairs_nothing() {
    let (mut laptop, mut phone) = (Device::new("laptop-key"), Device::new("phone-key"));
    let old = laptop.code();
    laptop.pass(301);
    assert_eq!(laptop.state().code, None);
    phone.ok(Request::Join(old));
    call(&mut phone, &mut laptop);
    assert!(phone.devices().is_empty() && laptop.devices().is_empty());
    assert!(phone.state().problems[0].contains("no longer works"));

    let used = laptop.code();
    phone.ok(Request::Join(used.clone()));
    call(&mut phone, &mut laptop);
    let mut other = Device::new("phone-two");
    other.ok(Request::Join(used));
    call(&mut other, &mut laptop);
    assert!(other.devices().is_empty());
    assert_eq!(laptop.devices(), ["Phone"]);

    let refused = other.service.handle(Request::Join("hello".into()));
    assert_eq!(refused.unwrap_err(), "This is not a code from afe-lock");
}

#[test]
fn test_t_desk_045_a_device_that_is_not_paired_gets_nothing() {
    let (mut laptop, mut stranger) = (Device::new("laptop-key"), Device::new("phone-key"));
    laptop.save_group("fun", "game");
    stranger.save_group("theirs", "play");
    let asked = stranger.service.message("laptop-key");
    let reply = laptop.service.answer("phone-key", asked);
    assert!(reply.refused() && !reply.carries());
    assert_eq!(laptop.groups(), 1);
}

#[test]
fn test_t_desk_046_a_removed_device_gets_no_more_and_no_lock_is_lifted() {
    let (mut laptop, mut phone) = paired();
    laptop.lock();
    call(&mut phone, &mut laptop);
    assert!(phone.locked());

    laptop.ok(Request::Unpair("phone-key".into()));
    laptop.save_group("later", "game");
    call(&mut phone, &mut laptop);
    assert!(phone.devices().is_empty() && phone.service.calls().is_empty());
    assert_eq!(phone.groups(), 1);
    assert!(phone.locked() && laptop.locked());

    // Removed on the side that calls: the other is told at the next call.
    let code = laptop.code();
    phone.ok(Request::Join(code));
    call(&mut phone, &mut laptop);
    phone.ok(Request::Unpair("laptop-key".into()));
    assert!(phone.devices().is_empty());
    call(&mut phone, &mut laptop);
    assert!(laptop.devices().is_empty() && phone.service.calls().is_empty());
}

#[test]
fn test_t_desk_047_pairing_is_kept_and_stays_out_of_backups() {
    let (mut laptop, mut phone) = paired();
    laptop.reopen();
    phone.reopen();
    assert_eq!(laptop.devices(), ["Phone"]);
    laptop.save_group("fun", "game");
    call(&mut phone, &mut laptop);
    assert_eq!(phone.groups(), 1);
    let Ok(Response::Done(Some(backup))) = laptop.service.handle(Request::Export) else {
        panic!("a backup");
    };
    assert!(!backup.contains("secret-of") && !backup.contains("phone-key"));
    assert!(!laptop.state().settings.contains_key("sync"));
}

#[test]
fn test_t_desk_049_changes_reach_the_other_and_nothing_is_sent_twice() {
    let (mut laptop, mut phone) = paired();
    call(&mut phone, &mut laptop);
    assert!(!phone.service.message("laptop-key").carries());
    let asked = phone.service.message("laptop-key");
    assert!(!laptop.service.answer("phone-key", asked).carries());

    laptop.save_group("fun", "game");
    call(&mut phone, &mut laptop);
    assert_eq!(phone.groups(), 1);
    let others = phone.state().others;
    assert_eq!(
        (others[0].id.as_str(), others[0].device.as_str()),
        ("game", "Laptop")
    );
    let asked = phone.service.message("laptop-key");
    assert!(!laptop.service.answer("phone-key", asked).carries());
}

#[test]
fn test_t_desk_050_the_network_is_used_only_to_pair_or_share() {
    let (mut laptop, mut phone) = (Device::new("laptop-key"), Device::new("phone-key"));
    assert!(!laptop.service.wants_network() && !phone.service.wants_network());
    let code = laptop.code();
    assert!(laptop.service.wants_network());
    laptop.ok(Request::CancelPair);
    assert!(!laptop.service.wants_network());
    phone.ok(Request::Join(code));
    assert!(phone.service.wants_network());
    let (laptop, phone) = paired();
    assert!(laptop.service.wants_network() && phone.service.wants_network());
}

/// Waits for what the network does in its own time.
fn within(seconds: u64, what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..seconds * 10 {
        if done() {
            return;
        }
        sleep(Duration::from_millis(100));
    }
    panic!("{what}");
}

fn service(folder: &std::path::Path, phone: bool) -> Arc<Mutex<Service<Fake>>> {
    Arc::new(Mutex::new(Service::open(folder, system(phone), at(0))))
}

#[test]
fn test_t_desk_048_two_devices_find_each_other_over_the_network() {
    let folders = ["laptop", "phone"]
        .map(|name| std::env::temp_dir().join(format!("afe-lock-net-{name}-{}", new_id())));
    let laptop = service(&folders[0], false);
    let phone = service(&folders[1], true);
    let nodes = [
        Node::start(laptop.clone(), Reach::Local).unwrap(),
        Node::start(phone.clone(), Reach::Local).unwrap(),
    ];
    let state = |service: &Arc<Mutex<Service<Fake>>>| match service
        .lock()
        .unwrap()
        .handle(Request::State)
    {
        Ok(Response::State(state)) => *state,
        _ => panic!("a state"),
    };
    laptop
        .lock()
        .unwrap()
        .handle(Request::SaveGroup(Group {
            id: "fun".into(),
            name: "Fun".into(),
            apps: [App {
                platform: Platform::Desktop,
                id: "game".into(),
            }]
            .into(),
            ..Group::default()
        }))
        .unwrap();
    within(10, "no code", || {
        let _ = laptop.lock().unwrap().handle(Request::Pair);
        state(&laptop).code.is_some()
    });
    let code = state(&laptop).code.unwrap();
    phone.lock().unwrap().handle(Request::Join(code)).unwrap();
    within(20, "not paired", || state(&phone).groups.len() == 1);
    assert_eq!(state(&laptop).devices.len(), 1);
    drop(nodes);
    for folder in folders {
        let _ = fs::remove_dir_all(folder);
    }
}
