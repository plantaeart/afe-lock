//! Which app each process of a Windows computer belongs to (S-DESK-005).

use afe_lock_desktop::{Running, family};

fn running(pid: u32, parent: u32, program: &str, started: u64) -> Running {
    Running {
        pid,
        parent,
        program: program.into(),
        started,
    }
}

#[test]
fn test_t_desk_034_a_game_is_part_of_the_launcher_that_started_it() {
    let found = family(&[
        running(10, 1, "steam.exe", 100),
        running(11, 10, "steamwebhelper.exe", 101),
        running(12, 11, "game.exe", 102),
        running(20, 1, "notepad.exe", 103),
    ]);
    let scope = |pid: u32| {
        let process = found.iter().find(|p| p.pid == pid).unwrap();
        process.scope.clone().unwrap()
    };
    assert_eq!(scope(12).app, "game.exe");
    assert_eq!(scope(12).launcher.as_deref(), Some("steam.exe"));
    assert_eq!(scope(10).app, "steam.exe");
    assert_eq!(scope(20).launcher, None);
}

#[test]
fn test_t_desk_038_a_reused_parent_id_makes_nobody_its_child() {
    // Pid 10 was given to a launcher started after the process that names it as parent.
    let found = family(&[
        running(10, 1, "steam.exe", 500),
        running(12, 10, "editor.exe", 100),
        // Nothing says when this one started: not taken for anyone's.
        running(13, 10, "elevated.exe", 0),
    ]);
    for process in &found[1..] {
        assert_eq!(process.parent, 0, "{}", process.pid);
        assert_eq!(process.scope.as_ref().unwrap().launcher, None);
    }
}
