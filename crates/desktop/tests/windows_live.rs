//! The Windows layer on a real desktop, or under Wine. It opens a Notepad of its own and
//! closes it, so it only runs when asked for:
//! `cargo test -p afe-lock-desktop --test windows_live -- --ignored --nocapture`

#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use afe_lock_desktop::{System as _, Window, Windows, now};

/// Looks until `found` says yes, for up to 15 seconds.
fn until(system: &mut Windows, mut found: impl FnMut(&[Window]) -> bool) -> bool {
    for _ in 0..150 {
        if found(&system.windows().expect("windows are listed")) {
            return true;
        }
        sleep(Duration::from_millis(100));
    }
    false
}

#[test]
#[ignore = "opens and closes a window on the desktop"]
fn test_t_desk_041_a_notepad_is_seen_folded_and_closed() {
    let tick = now();
    println!(
        "boot {} mono {} offset {}",
        tick.boot, tick.mono, tick.offset
    );
    assert!(tick.mono > 0);

    let mut system = Windows::new();
    let own = system.own_pid();
    let me = system.processes().into_iter().find(|p| p.pid == own);
    let program = me
        .and_then(|p| p.scope)
        .expect("this test is a process")
        .app;
    assert!(program.starts_with("windows_live"), "{program}");

    let notepads = |windows: &[Window]| -> BTreeSet<u32> {
        let notepad = windows.iter().filter(|w| w.class == "notepad.exe");
        notepad.map(|w| w.id).collect()
    };
    let before = notepads(&system.windows().unwrap());
    let mut started = Command::new("notepad.exe").spawn().unwrap();
    let mut new = None;
    let seen = until(&mut system, |windows| {
        new = windows
            .iter()
            .find(|w| w.class == "notepad.exe" && !before.contains(&w.id))
            .cloned();
        new.is_some()
    });
    assert!(seen, "the new Notepad is listed: {:?}", system.windows());
    let window = new.unwrap();
    println!("seen: {window:?}");
    let running = system.background();
    assert!(running.iter().any(|scope| scope.app == "notepad.exe"));

    system.minimise(window.id);
    system.pin_top_right(window.id);
    system.close(window.id);
    let closed = until(&mut system, |windows| {
        !notepads(windows).contains(&window.id)
    });
    // Ended for good even when the window did not answer.
    system.end(window.pid, true);
    let _ = started.kill();
    let _ = started.wait();
    assert!(closed, "asked to close, it closed");
}

#[test]
#[ignore = "reads this computer's Start menu"]
fn the_start_menu_lists_programs() {
    let entries = Windows::new().entries();
    for entry in &entries {
        println!(
            "{} ({}) icon: {}",
            entry.name,
            entry.id,
            entry.icon.is_some()
        );
    }
    assert!(entries.iter().all(|e| e.id.ends_with(".exe")));
}
