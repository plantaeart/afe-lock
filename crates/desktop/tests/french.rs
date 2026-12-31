//! What the computer says in French (S-UI-006). Apart from the other tests: the language is
//! the whole program's.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "common/system.rs"]
mod system;

use std::fs;

use afe_lock_core::Tick;
use afe_lock_desktop::{Request, Service, new_id, tray_label};
use system::Fake;

#[test]
fn test_t_desk_074_the_tray_menu_is_french_once_french_is_chosen() {
    let folder = std::env::temp_dir().join(format!("afe-lock-french-{}", new_id()));
    let tick = Tick {
        utc: 1_800_000_000,
        offset: 0,
        boot: 1,
        mono: 100,
        synced: false,
    };
    let mut service = Service::open(&folder, Fake::default(), tick);
    assert!(tray_label().starts_with("Open "));
    let french = Request::Set {
        name: "language".into(),
        value: "fr".into(),
    };
    service.handle(french).unwrap();
    assert!(tray_label().starts_with("Ouvrir "));
    let _ = fs::remove_dir_all(&folder);
}
