//! The try-out copy beside the one in use (S-DESK-004 R10). Alone in its file: what makes
//! a program the copy holds for the whole process.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use afe_lock_desktop::install_linux::{Home, install, uninstall};
use afe_lock_desktop::{new_id, try_out};

/// Every file under `folder`, with what it holds.
fn files(folder: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, found);
        } else {
            found.insert(path.clone(), fs::read(&path).unwrap());
        }
    }
}

fn read(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    files(root, &mut found);
    found
}

#[test]
fn test_t_desk_072_a_try_out_copy_touches_nothing_of_the_one_in_use() {
    let root = std::env::temp_dir().join(format!("afe-lock-try-{}", new_id()));
    fs::create_dir_all(&root).unwrap();
    let program = root.join("built");
    fs::write(&program, "in use").unwrap();
    install(&Home::under(&root), &program, &[]).unwrap();
    let used_data = Home::under(&root).data_folder();
    let used = read(&root);

    try_out();
    let copy = Home::under(&root);
    fs::write(&program, "tried").unwrap();
    let kept = |root: &Path| {
        let now = read(root);
        used.iter()
            .filter(|(path, _)| **path != program)
            .all(|(path, contents)| now.get(path) == Some(contents))
    };
    install(&copy, &program, &[]).unwrap();
    assert!(kept(&root), "installing the copy changed the app in use");
    let entry = root.join(".local/share/applications/afe-lock-test.desktop");
    assert!(
        fs::read_to_string(entry)
            .unwrap()
            .contains("Name=AFE lock TEST")
    );
    assert_ne!(copy.data_folder(), used_data);
    uninstall(&copy).unwrap();
    assert!(kept(&root), "removing the copy changed the app in use");
    let _ = fs::remove_dir_all(&root);
}
