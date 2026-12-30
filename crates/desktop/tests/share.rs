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
        let app = App {
            platform,
            id: app.into(),
        };
        self.save_apps(id, &[app]);
    }

    fn save_apps(&mut self, id: &str, apps: &[App]) {
        self.ok(Request::SaveGroup(Group {
            id: id.into(),
            name: id.into(),
            apps: apps.iter().cloned().collect(),
            ..Group::default()
        }));
    }

    fn group_ids(&mut self) -> Vec<String> {
        let mut ids: Vec<String> = self.state().groups.into_iter().map(|g| g.id).collect();
        ids.sort();
        ids
    }

    fn apps_of(&mut self, group: &str) -> Vec<App> {
        let groups = self.state().groups;
        let group = groups.into_iter().find(|g| g.id == group).unwrap();
        group.apps.into_iter().collect()
    }

    fn lock_group(&mut self, group: &str) {
        self.ok(Request::SaveProfile(Profile {
            id: "p".into(),
            name: "Work".into(),
            groups: [(group.to_owned(), Rule::default())].into(),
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

/// Paired, the phone's one app having this file as its icon.
fn paired_with_icon(file: &[u8]) -> (Device, Device) {
    let (mut laptop, mut phone) = (Device::new("laptop-key"), Device::new("phone-key"));
    let icon = phone.folder.join("play.png");
    fs::write(&icon, file).unwrap();
    phone.service.system_mut().entries[0].icon = Some(icon);
    phone.pass(61);
    let code = laptop.code();
    phone.ok(Request::Join(code));
    call(&mut phone, &mut laptop);
    (laptop, phone)
}

fn computer(id: &str) -> App {
    App {
        platform: Platform::Desktop,
        id: id.into(),
    }
}

fn mobile(id: &str) -> App {
    App {
        platform: Platform::Phone,
        id: id.into(),
    }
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
    assert_eq!(refused.unwrap_err(), "This is not a code from AFE lock");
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
    laptop.save_apps("fun", &[computer("game"), mobile("play")]);
    laptop.lock_group("fun");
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
fn test_t_desk_052_only_one_phone_and_one_computer_are_paired() {
    let (mut laptop, mut phone) = paired();
    let refused = laptop.service.handle(Request::Pair).unwrap_err();
    assert_eq!(refused, "Remove Phone first: one phone is paired at a time");

    let mut tablet = Device::new("laptop-two");
    let code = tablet.code();
    let refused = phone.service.handle(Request::Join(code)).unwrap_err();
    assert_eq!(
        refused,
        "Remove Laptop first: one computer is paired at a time"
    );
    assert_eq!(phone.devices(), ["Laptop"]);
}

#[test]
fn test_t_desk_053_pairing_again_works_when_the_other_was_never_told() {
    let (mut laptop, mut phone) = paired();
    // Removed on the phone while the computer is away, then on the computer.
    phone.ok(Request::Unpair("laptop-key".into()));
    laptop.ok(Request::Unpair("phone-key".into()));
    let code = laptop.code();
    phone.ok(Request::Join(code));
    call(&mut phone, &mut laptop);
    call(&mut phone, &mut laptop);
    assert_eq!(laptop.devices(), ["Phone"]);
    assert_eq!(phone.devices(), ["Laptop"]);
    assert!(phone.state().problems.is_empty());
}

#[test]
fn test_t_desk_054_unpairing_removes_the_others_apps_whichever_side_removes() {
    for from_phone in [false, true] {
        let (mut laptop, mut phone) = paired();
        laptop.save_apps("mine", &[computer("game")]);
        phone.save_apps("theirs", &[mobile("play")]);
        phone.save_apps("both", &[computer("game"), mobile("play")]);
        call(&mut phone, &mut laptop);
        call(&mut phone, &mut laptop);
        assert_eq!(laptop.group_ids(), ["both", "mine", "theirs"]);
        assert_eq!(laptop.state().unpairing, ["theirs"]);

        if from_phone {
            phone.ok(Request::Unpair("laptop-key".into()));
        } else {
            laptop.ok(Request::Unpair("phone-key".into()));
        }
        call(&mut phone, &mut laptop);
        assert_eq!(laptop.group_ids(), ["both", "mine"]);
        assert_eq!(phone.group_ids(), ["both", "theirs"]);
        assert_eq!(laptop.apps_of("both"), [computer("game")]);
        assert_eq!(phone.apps_of("both"), [mobile("play")]);

        // Paired again, nothing is lost.
        let code = laptop.code();
        phone.ok(Request::Join(code));
        call(&mut phone, &mut laptop);
        call(&mut phone, &mut laptop);
        for device in [&mut laptop, &mut phone] {
            assert_eq!(device.group_ids(), ["both", "mine", "theirs"]);
            assert_eq!(device.apps_of("both").len(), 2);
        }
    }
}

#[test]
fn test_t_desk_055_a_paired_device_is_described_and_can_be_renamed() {
    let (mut laptop, mut phone) = paired();
    let seen = laptop.state().devices.remove(0);
    assert_eq!(
        (
            seen.brand.as_str(),
            seen.model.as_str(),
            seen.version.as_str()
        ),
        ("Maker", "Model", env!("CARGO_PKG_VERSION"))
    );
    laptop.ok(Request::Rename {
        id: "phone-key".into(),
        name: "Pocket".into(),
    });
    call(&mut phone, &mut laptop);
    assert_eq!(laptop.devices(), ["Pocket"]);
    assert_eq!(phone.devices(), ["Laptop"], "only what this one shows");
    laptop.reopen();
    assert_eq!(laptop.devices(), ["Pocket"]);
    laptop.ok(Request::Rename {
        id: "phone-key".into(),
        name: " ".into(),
    });
    assert_eq!(laptop.devices(), ["Phone"]);
}

#[test]
fn test_t_desk_068_an_updated_device_is_seen_at_its_next_call() {
    let (mut laptop, mut phone) = paired();
    for _ in 0..2 {
        call(&mut phone, &mut laptop);
    }
    // The same data, said by a newer version.
    let mut said = serde_json::to_value(phone.service.message("laptop-key")).unwrap();
    assert!(said["content"].is_null(), "nothing new to share");
    said["version"] = json!("9.9.9");
    laptop
        .service
        .answer("phone-key", serde_json::from_value(said).unwrap());

    assert_eq!(laptop.state().devices.remove(0).version, "9.9.9");
    laptop.reopen();
    assert_eq!(laptop.state().devices.remove(0).version, "9.9.9");
}

#[test]
fn test_t_desk_056_app_icons_are_sent_once_and_removed_with_the_device() {
    let png = [b"\x89PNG\r\n\x1a\n".as_slice(), b"picture"].concat();
    let (mut laptop, mut phone) = paired_with_icon(&png);
    for _ in 0..3 {
        call(&mut phone, &mut laptop);
    }
    let kept = laptop.state().others[0].icon.clone().unwrap();
    assert_eq!(fs::read(&kept).unwrap(), png);
    let asked = phone.service.message("laptop-key");
    assert!(!asked.carries_icons());
    assert!(!laptop.service.answer("phone-key", asked).carries_icons());

    laptop.ok(Request::Unpair("phone-key".into()));
    assert!(!kept.exists());
}

#[test]
fn test_t_desk_057_a_file_that_is_too_big_or_no_picture_is_not_taken() {
    let big = [b"\x89PNG\r\n\x1a\n".as_slice(), &vec![0; 300_000]].concat();
    for file in [big.as_slice(), b"not a picture"] {
        let (mut laptop, mut phone) = paired_with_icon(file);
        for _ in 0..3 {
            call(&mut phone, &mut laptop);
        }
        assert_eq!(laptop.state().others[0].icon, None);
    }
}

/// The bytes of icon data in one message.
fn carried(message: &Message) -> (usize, usize) {
    let sent = serde_json::to_value(message).unwrap();
    let icons = sent["icons"].as_array().unwrap();
    let data = icons.iter().map(|i| i["data"].as_str().unwrap().len());
    (icons.len(), data.sum())
}

#[test]
fn test_t_desk_058_large_icons_go_a_few_at_a_time_and_all_arrive() {
    const CAP: usize = 64 << 10;
    for sizes in [vec![100_000; 8], vec![256 << 10]] {
        let (mut laptop, mut phone) = (Device::new("laptop-key"), Device::new("phone-key"));
        let entries = sizes.iter().enumerate().map(|(n, &size)| {
            let mut file = vec![n as u8; size];
            file[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
            let path = phone.folder.join(format!("{n}.png"));
            fs::write(&path, file).unwrap();
            let mut app = entry(&format!("app{n}"));
            app.icon = Some(path);
            app
        });
        let entries: Vec<_> = entries.collect();
        phone.service.system_mut().entries = entries;
        phone.pass(61);
        let code = laptop.code();
        phone.ok(Request::Join(code));
        call(&mut phone, &mut laptop);
        for _ in 0..sizes.len() + 2 {
            let message = phone.service.message("laptop-key");
            let (icons, bytes) = carried(&message);
            let largest = sizes[0].div_ceil(3) * 4;
            assert!(bytes < CAP + largest, "{icons} icons, {bytes} bytes");
            let reply = laptop.service.answer("phone-key", message);
            phone.service.heard("laptop-key", reply);
        }
        let others = laptop.state().others;
        assert_eq!(others.len(), sizes.len());
        assert!(others.iter().all(|app| app.icon.is_some()));
    }
}

#[test]
fn test_t_desk_059_a_called_devices_new_address_replaces_the_old_one() {
    let (mut laptop, mut phone) = paired();
    let new = json!({"id": "laptop-key", "addrs": ["new-port"]});
    laptop.service.set_address(new.clone());
    call(&mut phone, &mut laptop);
    assert_eq!(phone.service.calls()[0].addr, new);
    assert!(
        laptop.service.calls().is_empty(),
        "only who calls keeps one"
    );

    laptop.service.set_address(json!({"id": "another-key"}));
    call(&mut phone, &mut laptop);
    assert_eq!(phone.service.calls()[0].addr, new);

    phone.reopen();
    assert_eq!(phone.service.calls()[0].addr, new);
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

/// Paired, the computer having eight icons for the phone to fetch two at a time.
fn fetching() -> (Device, Device) {
    let (mut laptop, mut phone) = (Device::new("laptop-key"), Device::new("phone-key"));
    let entries: Vec<_> = (0..8u8)
        .map(|n| {
            let mut file = vec![n; 30_000];
            file[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
            let path = laptop.folder.join(format!("{n}.png"));
            fs::write(&path, file).unwrap();
            let mut app = entry(&format!("app{n}"));
            app.icon = Some(path);
            app
        })
        .collect();
    laptop.service.system_mut().entries = entries;
    laptop.pass(61);
    let code = laptop.code();
    phone.ok(Request::Join(code));
    call(&mut phone, &mut laptop);
    (laptop, phone)
}

/// How many apps of the other device are drawn as on their way.
fn coming(device: &mut Device) -> usize {
    device
        .state()
        .others
        .iter()
        .filter(|app| app.coming)
        .count()
}

#[test]
fn test_t_desk_062_icons_to_come_are_fetched_without_waiting_and_counted() {
    let (mut laptop, mut phone) = fetching();
    let at = |phone: &mut Device| phone.state().sync.map(|s| (s.got, s.total, s.waiting));
    assert!(phone.service.hurry());
    assert_eq!(
        (at(&mut phone), coming(&mut phone)),
        (Some((0, 8, false)), 8)
    );
    call(&mut phone, &mut laptop);
    assert!(phone.service.hurry());
    assert_eq!(
        (at(&mut phone), coming(&mut phone)),
        (Some((2, 8, false)), 6)
    );
    for _ in 0..3 {
        call(&mut phone, &mut laptop);
    }
    assert!(!phone.service.hurry());
    assert_eq!(coming(&mut phone), 0);
}

#[test]
fn test_t_desk_065_the_last_icon_is_said_to_have_arrived() {
    let (mut laptop, mut phone) = fetching();
    let at = |phone: &mut Device| phone.state().sync.map(|s| (s.got, s.total, s.waiting));
    for _ in 0..4 {
        call(&mut phone, &mut laptop);
    }
    assert_eq!(at(&mut phone), Some((8, 8, false)));
    phone.pass(7);
    assert_eq!(at(&mut phone), None);
}

#[test]
fn test_t_desk_063_a_device_that_went_quiet_is_waited_for() {
    let (_laptop, mut phone) = fetching();
    phone.pass(31);
    let sync = phone.state().sync.unwrap();
    assert!(sync.waiting && sync.device == "Laptop");
    assert_eq!(coming(&mut phone), 0, "nothing spins for ever");
    assert!(!phone.service.hurry());
}

#[test]
fn test_t_desk_064_an_answer_that_brings_nothing_is_not_hurried_after() {
    let (mut laptop, mut phone) = fetching();
    let message = phone.service.message("laptop-key");
    let reply = laptop.service.answer("phone-key", message);
    let mut reply = serde_json::to_value(reply).unwrap();
    reply["icons"] = json!([]);
    phone
        .service
        .heard("laptop-key", serde_json::from_value(reply).unwrap());
    assert!(!phone.service.hurry());
    assert!(phone.state().sync.is_none());
    assert_eq!(coming(&mut phone), 0);
}
