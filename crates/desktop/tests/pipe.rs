//! The service over a local pipe, which is how Windows does it (S-DESK-005 R6). The pipe
//! exists on Linux too, so it is tried on both.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;

use afe_lock_core::{Group, Platform, Tick};
use afe_lock_desktop::*;

#[path = "common/system.rs"]
mod system;
use system::*;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        Folder(std::env::temp_dir().join(format!("afe-lock-pipe-{}", new_id())))
    }

    fn service(&self) -> Service<Fake> {
        let tick = Tick {
            utc: 1_800_000_000,
            offset: 0,
            boot: 1,
            mono: 100,
            synced: false,
        };
        Service::open(&self.0, Fake::default(), tick)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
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
fn test_t_desk_036_one_service_answers_on_the_pipe_and_a_second_ends() {
    let pipe = format!("afe-lock-test-{}", new_id());
    let mut client = PipeClient::new(&pipe);
    assert!(client.call(&Request::State).is_none(), "nothing listens");

    let folder = Folder::new();
    let _served = serve_pipe(&pipe, || folder.service()).unwrap().unwrap();
    let opened = || -> Service<Fake> { panic!("a second service must not open the data") };
    assert!(serve_pipe(&pipe, opened).unwrap().is_none());

    client.call(&save("Fun")).unwrap().unwrap();
    let refused = client.call(&save("")).unwrap().unwrap_err();
    assert_eq!(refused, "Give the group a name");
    let Ok(Response::State(state)) = client.call(&Request::State).unwrap() else {
        panic!("a state");
    };
    assert_eq!(state.groups[0].name, "Fun");
}
