//! The service over the session bus (S-DESK-004), on a bus of the test's own.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::{BufRead as _, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use afe_lock_core::{Group, Platform, Tick};
use afe_lock_desktop::*;
use zbus::blocking::connection::Builder;

#[path = "common/system.rs"]
mod system;
use system::*;

/// Some systems ship no configuration the daemon can start from.
const CONFIG: &str = r#"<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <policy context="default">
    <allow send_destination="*"/>
    <allow receive_sender="*"/>
    <allow own="*"/>
  </policy>
</busconfig>"#;

struct Bus {
    daemon: Child,
    address: String,
}

impl Bus {
    fn start() -> Bus {
        let config = std::env::temp_dir().join(format!("afe-lock-bus-{}.conf", new_id()));
        fs::write(&config, CONFIG).unwrap();
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        // Read by now: it has given its address.
        let _ = fs::remove_file(&config);
        Bus {
            daemon,
            address: address.trim().to_owned(),
        }
    }

    fn builder(&self) -> Builder<'_> {
        Builder::address(self.address.as_str()).unwrap()
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn service() -> (Folder, Arc<Mutex<Service<Fake>>>) {
    let folder = Folder(std::env::temp_dir().join(format!("afe-lock-bus-{}", new_id())));
    let tick = Tick {
        utc: 1_800_000_000,
        offset: 0,
        boot: 1,
        mono: 100,
        synced: false,
    };
    let service = Service::open(&folder.0, Fake::default(), tick);
    (folder, Arc::new(Mutex::new(service)))
}

fn groups(client: &mut Client) -> Vec<String> {
    match client.call(&Request::State).unwrap().unwrap() {
        Response::State(state) => state.groups.into_iter().map(|g| g.name).collect(),
        Response::Done(_) => panic!("a state"),
    }
}

fn save(name: &str) -> Request {
    Request::SaveGroup(Group {
        id: new_id(),
        name: name.into(),
        apps: [afe_lock_core::App {
            platform: Platform::Desktop,
            id: "game".into(),
        }]
        .into(),
        ..Group::default()
    })
}

#[test]
fn test_t_desk_027_a_second_service_ends_and_the_first_keeps_running() {
    let bus = Bus::start();
    let (_first_folder, first) = service();
    let (_second_folder, second) = service();
    let _serving = serve(bus.builder(), first).unwrap().unwrap();
    assert!(serve(bus.builder(), second).unwrap().is_none());

    let mut client = Client::new(bus.builder()).unwrap();
    client.call(&save("Fun")).unwrap().unwrap();
    assert_eq!(groups(&mut client), ["Fun"]);
}

#[test]
fn a_request_and_its_refusal_cross_the_bus_and_silence_means_no_service() {
    let bus = Bus::start();
    let mut client = Client::new(bus.builder()).unwrap();
    assert!(client.call(&Request::State).is_none());

    let (_folder, service) = service();
    let serving = serve(bus.builder(), service).unwrap().unwrap();
    let refused = client.call(&save("")).unwrap().unwrap_err();
    assert_eq!(refused, "Give the group a name");

    drop(serving);
    assert!(client.call(&Request::State).is_none());
}
