//! Installing and uninstalling on Windows, in folders of the test's own (S-DESK-005).

#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use afe_lock_desktop::install_windows::{Places, install, uninstall};
use afe_lock_desktop::{System as _, Windows, new_id};

#[test]
fn test_t_desk_039_uninstalling_removes_what_was_added_and_keeps_the_data() {
    // A space, as a user name may have.
    let root = std::env::temp_dir().join(format!("afe-lock install {}", new_id()));
    let places = Places::under(&root.join("Roaming"), &root.join("Local"));
    fs::create_dir_all(&root).unwrap();
    let program = root.join("built.exe");
    fs::write(&program, "program").unwrap();
    let data = places.data_folder().join("afe-lock.db");
    fs::create_dir_all(places.data_folder()).unwrap();
    fs::write(&data, "kept").unwrap();

    install(&places, &program).unwrap();
    // Again, over an installed one.
    install(&places, &program).unwrap();
    assert_eq!(fs::read_to_string(places.program()).unwrap(), "program");
    assert!(places.shortcut().is_file());

    uninstall(&places).unwrap();
    assert!(!places.program().exists() && !places.shortcut().exists());
    assert_eq!(fs::read_to_string(&data).unwrap(), "kept");
    uninstall(&places).unwrap();
    let _ = fs::remove_dir_all(root);
}

#[test]
fn test_t_desk_040_a_start_menu_shortcut_offers_its_program() {
    let root = std::env::temp_dir().join(format!("afe-lock menu {}", new_id()));
    let places = Places::under(&root.join("Roaming"), &root.join("Local"));
    fs::create_dir_all(&root).unwrap();
    let program = root.join("built.exe");
    fs::write(&program, "program").unwrap();
    install(&places, &program).unwrap();

    let menu = places.shortcut().parent().unwrap().to_owned();
    let entries = Windows::reading(vec![menu]).entries();
    let offered: Vec<(&str, &str)> = entries
        .iter()
        .map(|e| (e.id.as_str(), e.name.as_str()))
        .collect();
    assert_eq!(offered, [("afe-lock.exe", "afe-lock")]);
    let _ = fs::remove_dir_all(root);
}
