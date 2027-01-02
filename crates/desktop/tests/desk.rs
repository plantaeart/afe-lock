//! What the desktop does with what it sees (S-DESK-001, S-DESK-002). Windows and processes are fakes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use afe_lock_core::*;
use afe_lock_desktop::*;

#[path = "common/system.rs"]
mod system;
use system::*;

struct Sim {
    desk: Desk<Fake>,
    clock: Tick,
}

impl Sim {
    /// Group `fun` holds `apps`, profile `p` uses it; nothing is locked yet.
    fn new(apps: &[&str], on_open: OnOpen, daily_minutes: Option<u32>) -> Sim {
        let clock = Tick {
            utc: 1_800_000_000,
            offset: 0,
            boot: 1,
            mono: 100,
            synced: false,
        };
        let core = Core::new(config("desktop"), clock);
        let fake = Fake {
            entries: [
                "game",
                "chat",
                "browser",
                "webapp",
                "steam",
                "org.gnome.Settings",
            ]
            .map(entry)
            .to_vec(),
            ..Fake::default()
        };
        let mut desk = Desk::new(core, fake);
        desk.core_mut()
            .save_group(Group {
                id: "fun".into(),
                name: "fun".into(),
                apps: apps
                    .iter()
                    .map(|a| App {
                        platform: Platform::Desktop,
                        id: (*a).into(),
                    })
                    .collect(),
                ..Group::default()
            })
            .unwrap();
        desk.save_profile(Profile {
            daily_days: daily_minutes.map_or_else(Vec::new, |_| afe_lock_core::EVERY_DAY.to_vec()),
            id: "p".into(),
            name: "p".into(),
            groups: BTreeMap::from([(
                "fun".to_owned(),
                Rule {
                    daily_minutes,
                    on_open,
                    ..Rule::default()
                },
            )]),
            message: Some("Back to work".into()),
            ..Profile::default()
        })
        .unwrap();
        Sim { desk, clock }
    }

    fn fake(&mut self) -> &mut Fake {
        self.desk.system_mut()
    }

    fn pass(&mut self, seconds: u64) -> Report {
        self.clock.mono += seconds;
        self.clock.utc += seconds as i64;
        self.desk.tick(self.clock)
    }

    fn lock(&mut self) {
        self.desk.lock_now("p", 30, false).unwrap();
    }

    /// Past the warning and the 10 seconds after the close request.
    fn force(&mut self) {
        self.pass(1);
        self.pass(60);
        self.pass(10);
    }
}

#[test]
fn test_t_desk_001_menu_apps_web_apps_and_menuless_windows_are_offered() {
    let mut s = Sim::new(&["game"], OnOpen::Close, None);
    s.fake().entries.push(Entry {
        id: "browser-webapp-abc".into(),
        name: "Chat on the web".into(),
        wm_class: Some("browser-chat.example__-Default".into()),
        icon: None,
        kind: None,
    });
    s.fake()
        .windows
        .push(window(1, 10, "browser-chat.example__-Default", "browser"));
    s.fake()
        .windows
        .push(window(2, 20, "A Menuless Game", "app404790"));
    // A game shortcut of Steam: the running game is that entry, whatever its window says.
    let shortcut =
        "[Desktop Entry]\nType=Application\nName=Nice\nExec=steam steam://rungameid/42\n";
    s.fake().entries.extend(Entry::parse("Nice", shortcut));
    s.fake()
        .windows
        .push(window(3, 30, "Nice Game Window", "app42"));
    let apps: BTreeSet<String> = s.desk.apps().into_iter().map(|a| a.id).collect();
    assert!(!apps.contains("Nice Game Window"), "{apps:?}");
    for id in ["game", "browser-webapp-abc", "A Menuless Game"] {
        assert!(apps.contains(id), "{id} is missing from {apps:?}");
    }
    // The web app's window is the web app, not a second entry named after its class.
    assert!(!apps.contains("browser-chat.example__-Default"));
}

#[test]
fn test_t_desk_002_a_started_app_is_seen_at_the_next_look() {
    let mut s = Sim::new(&["game"], OnOpen::Close, None);
    assert!(s.desk.observe().open.is_empty());
    run(s.fake(), "game", 10);
    assert!(s.desk.observe().open.contains("game"));
    // One look a second is how the 2 seconds are kept.
    assert!(LOOK_EVERY.as_secs() <= 2);
}

#[test]
fn test_t_desk_003_an_app_left_in_the_tray_is_open() {
    let mut s = Sim::new(&["chat"], OnOpen::Close, None);
    s.fake().processes.push(process(10, 1, "chat"));
    assert!(s.desk.observe().open.contains("chat"));
}

#[test]
fn test_t_desk_004_the_focused_app_is_in_front_and_none_on_a_locked_screen() {
    let mut s = Sim::new(&["game"], OnOpen::Close, None);
    run(s.fake(), "game", 10);
    run(s.fake(), "chat", 20);
    s.fake().windows[0].focused = true;
    assert_eq!(s.desk.observe().front, BTreeSet::from(["game".to_owned()]));
    s.fake().locked = true;
    assert!(s.desk.observe().front.is_empty());
}

#[test]
fn test_t_desk_005_no_new_lock_without_the_extension() {
    let mut s = Sim::new(&["game"], OnOpen::Close, None);
    s.fake().extension_off = true;
    let refused = s.desk.lock_now("p", 30, false).unwrap_err();
    assert_eq!(refused, DeskError::ExtensionOff);
    assert!(refused.to_string().contains("Window Calls"));
    assert!(s.desk.core().block("game").is_none());
}

#[test]
fn test_t_desk_006_without_the_extension_running_apps_are_still_seen() {
    let mut s = Sim::new(&["game"], OnOpen::Close, None);
    run(s.fake(), "game", 10);
    s.fake().extension_off = true;
    assert!(s.desk.observe().open.contains("game"));
}

#[test]
fn test_t_desk_007_without_the_extension_open_time_counts() {
    let mut s = Sim::new(&["game", "chat"], OnOpen::Close, Some(10));
    run(s.fake(), "game", 10);
    run(s.fake(), "chat", 20);
    s.fake().extension_off = true;
    s.pass(1);
    s.pass(60);
    // Two apps of the group, one minute gone.
    assert_eq!(s.desk.core().time_left("fun"), Some(9 * 60));
}

#[test]
fn test_t_desk_008_a_close_ends_every_process_without_asking() {
    let mut s = Sim::new(&["game"], OnOpen::Close, None);
    run(s.fake(), "game", 10);
    s.fake().processes.push(process(11, 10, "game"));
    s.fake().processes.push(process(12, 1, "game"));
    // A group named after a program only tells that it runs, not that another app owns it.
    let named = Scope {
        launcher: Some(NAMED_AFTER_PROGRAM.into()),
        app: "chat".into(),
    };
    s.fake().windows[0].scope = Some(named.clone());
    s.fake().processes.push(Process {
        pid: 13,
        parent: 10,
        scope: Some(named),
    });
    s.pass(1);
    s.lock();
    s.pass(1);
    s.pass(60);
    s.pass(1);
    let asked = [(10, false), (11, false), (12, false), (13, false)];
    assert_eq!(s.fake().ended, asked, "politely, and once");
    assert!(s.fake().closed.is_empty(), "a window could ask to be sure");
    s.pass(9);
    assert_eq!(
        s.fake().ended[4..],
        [(10, true), (11, true), (12, true), (13, true)]
    );
}

#[test]
fn test_t_desk_009_a_web_app_never_takes_its_browser_with_it() {
    let mut s = Sim::new(&["webapp"], OnOpen::Close, None);
    run(s.fake(), "browser", 10);
    // The web app lives in a process of the browser.
    s.fake().windows.push(window(2, 10, "webapp", "browser"));
    s.lock();
    s.force();
    assert!(s.fake().ended.is_empty(), "{:?}", s.fake().ended);
    assert_eq!(
        s.fake().closed,
        [2],
        "asked once, or it asks to be sure again"
    );
    assert!(s.fake().minimised.contains(&2));
    assert!(!s.fake().minimised.contains(&10));
}

#[test]
fn test_t_desk_010_fold_minimises_and_leaves_it_running() {
    let mut s = Sim::new(&["game"], OnOpen::Fold, None);
    run(s.fake(), "game", 10);
    s.fake().windows.push(window(11, 10, "game", "game"));
    s.lock();
    s.pass(1);
    assert_eq!(s.fake().minimised, [10, 11]);
    assert!(s.fake().closed.is_empty() && s.fake().ended.is_empty());
}

#[test]
fn test_t_desk_011_a_blocked_launcher_takes_its_games() {
    let mut s = Sim::new(&["steam"], OnOpen::Close, None);
    run(s.fake(), "steam", 10);
    // Started from the client: in its group of processes. From a shortcut: in its own.
    s.fake().windows.push(window(2, 20, "First Game", "steam"));
    s.fake().processes.push(process(20, 10, "steam"));
    let shortcut = Scope {
        launcher: Some("steam".into()),
        app: "app42".into(),
    };
    s.fake().windows.push(Window {
        scope: Some(shortcut.clone()),
        ..window(3, 30, "Second Game", "")
    });
    s.fake().processes.push(Process {
        pid: 30,
        parent: 1,
        scope: Some(shortcut),
    });
    s.lock();
    s.force();
    let ended: BTreeSet<u32> = s.fake().ended.iter().map(|e| e.0).collect();
    assert_eq!(ended, BTreeSet::from([10, 20, 30]));
}

#[test]
fn test_t_desk_012_one_warning_in_the_corner_names_each_profile() {
    let mut s = Sim::new(&["game", "steam"], OnOpen::Close, None);
    s.desk
        .core_mut()
        .save_group(Group {
            id: "more".into(),
            name: "more".into(),
            apps: [App {
                platform: Platform::Desktop,
                id: "chat".into(),
            }]
            .into(),
            ..Group::default()
        })
        .unwrap();
    s.desk
        .save_profile(Profile {
            id: "q".into(),
            name: "Evenings".into(),
            groups: BTreeMap::from([("more".to_owned(), Rule::default())]),
            ..Profile::default()
        })
        .unwrap();
    run(s.fake(), "game", 10);
    run(s.fake(), "chat", 20);
    run(s.fake(), "steam", 30);
    s.fake().windows[0].focused = true;
    s.pass(1);
    s.lock();
    s.desk.lock_now("q", 30, false).unwrap();
    // A new window takes the keyboard on its own.
    s.fake().windows[0].focused = false;
    s.fake().windows.push(Window {
        focused: true,
        ..window(77, OWN, WARNING_WINDOW, "")
    });
    let report = s.pass(1);
    let listed: Vec<_> = report
        .countdowns
        .iter()
        .map(|c| (c.name.as_str(), c.seconds))
        .collect();
    assert_eq!(listed, [("Evenings", 60), ("p", 60)]);
    assert_eq!(s.fake().cornered, [77]);
    assert_eq!(s.fake().activated, [10]);
    // Closing the warning changes nothing.
    s.fake().windows.retain(|w| w.id != 77);
    assert_eq!(s.pass(10).countdowns[0].seconds, 50);
}

const VIVALDI: &str = "com.vivaldi.Vivaldi";

/// A blocked browser that a web app is installed from.
fn browser_blocked() -> Sim {
    let mut s = Sim::new(&[VIVALDI], OnOpen::Close, None);
    s.fake().entries.push(entry(VIVALDI));
    s.fake().entries.push(Entry {
        wm_class: Some("vivaldi-web".into()),
        ..entry("com.vivaldi.Vivaldi.vivaldi-web")
    });
    s
}

/// A web app run apart from its browser: its own processes, in a group of the browser's name.
fn web_app_apart(s: &mut Sim) {
    s.fake().processes.push(process(20, 1, VIVALDI));
    s.fake().processes.push(process(21, 20, VIVALDI));
}

#[test]
fn test_t_desk_077_a_blocked_browser_leaves_a_web_app_run_apart() {
    let mut s = browser_blocked();
    run(s.fake(), VIVALDI, 10);
    s.fake().processes.push(process(11, 10, VIVALDI));
    web_app_apart(&mut s);
    s.fake().windows.push(window(2, 20, "vivaldi-web", VIVALDI));
    s.pass(1);
    s.lock();
    s.force();
    let ended: BTreeSet<u32> = s.fake().ended.iter().map(|e| e.0).collect();
    assert_eq!(ended, BTreeSet::from([10, 11]));
    assert!(s.fake().closed.is_empty() && s.fake().minimised.is_empty());
}

#[test]
fn test_t_desk_078_a_web_app_run_apart_opens_during_its_browsers_lock() {
    let mut s = browser_blocked();
    s.pass(1);
    s.lock();
    // Starting: its processes are there before its window.
    web_app_apart(&mut s);
    let starting = s.pass(1);
    assert!(starting.blocked.is_empty(), "{starting:?}");
    assert!(starting.countdowns.is_empty(), "{starting:?}");
    s.fake().windows.push(window(2, 20, "vivaldi-web", VIVALDI));
    assert!(s.pass(1).blocked.is_empty());
    s.force();
    assert!(s.fake().ended.is_empty(), "{:?}", s.fake().ended);
    assert!(s.fake().closed.is_empty() && s.fake().minimised.is_empty());
}

#[test]
fn test_t_desk_071_a_new_warning_window_is_cornered_without_waiting_for_a_look() {
    let mut s = Sim::new(&["game"], OnOpen::Close, None);
    assert!(!s.desk.corner_warning(), "no window yet");
    s.fake().windows.push(window(77, OWN, WARNING_WINDOW, ""));
    assert!(s.desk.corner_warning());
    assert_eq!(s.fake().cornered, [77]);
}

#[test]
fn test_t_desk_016_a_closed_warning_returns_only_near_the_end() {
    let locked_game = |warning_minutes| {
        let mut s = Sim::new(&["game"], OnOpen::Close, None);
        let mut profile = s.desk.core().profile("p").unwrap().value.clone();
        profile.groups.get_mut("fun").unwrap().warning_minutes = warning_minutes;
        s.desk.save_profile(profile).unwrap();
        run(s.fake(), "game", 10);
        s.pass(1);
        s.lock();
        assert!(s.pass(1).show_warning);
        s.desk.dismiss_warning();
        s
    };
    let mut long = locked_game(5);
    assert!(!long.pass(60).show_warning);
    assert!(!long.pass(179).show_warning);
    let back = long.pass(1);
    assert!(back.show_warning, "1:00 left");
    assert_eq!(back.warning_part, 0.2);
    long.desk.dismiss_warning();
    let after = long.pass(10);
    assert!(!after.show_warning);
    assert_eq!(after.countdowns[0].seconds, 50);

    let mut short = locked_game(1);
    assert!(!short.pass(49).show_warning);
    assert!(short.pass(1).show_warning, "0:10 left");
}

#[test]
fn test_t_desk_013_an_app_opened_during_a_lock_gets_the_block_screen() {
    let mut s = Sim::new(&["game"], OnOpen::Close, None);
    s.lock();
    assert!(s.pass(1).blocked.is_empty());
    run(s.fake(), "game", 10);
    let report = s.pass(1);
    let [blocked] = &report.blocked[..] else {
        panic!("one block screen, got {:?}", report.blocked);
    };
    assert_eq!(blocked.name, "game name");
    assert_eq!(blocked.messages, ["Back to work"]);
    assert_eq!(blocked.free_at, Some(1_800_000_000 + 30 * 60));
    // Shown once, not again every second.
    assert!(s.pass(1).blocked.is_empty());
}

#[test]
fn test_t_desk_014_without_the_extension_a_fold_app_is_quit() {
    let mut s = Sim::new(&["game"], OnOpen::Fold, None);
    run(s.fake(), "game", 10);
    s.pass(1);
    s.lock();
    s.fake().extension_off = true;
    s.pass(1);
    s.pass(60);
    assert_eq!(s.fake().ended, [(10, true)]);
}

#[test]
fn test_t_desk_015_protected_apps_and_afe_lock_are_never_touched() {
    let mut s = Sim::new(
        &["org.gnome.Settings", "afe-lock", "term"],
        OnOpen::Close,
        None,
    );
    run(s.fake(), "org.gnome.Settings", 10);
    run(s.fake(), "afe-lock", OWN);
    // A blocked terminal that afe-lock itself was started from.
    run(s.fake(), "term", 30);
    s.fake().processes.push(process(OWN, 30, ""));
    s.lock();
    s.force();
    assert!(s.fake().ended.is_empty(), "{:?}", s.fake().ended);
    assert!(s.fake().closed.iter().all(|&id| id == 30));
    assert!(s.fake().minimised.iter().all(|&id| id == 30));
}

#[test]
fn test_real_menu_entries_and_process_groups_are_read() {
    let parsed = |name: &str| Scope::parse(name).map(|s| (s.launcher, s.app));
    let got = |l: Option<&str>, a: &str| Some((l.map(str::to_owned), a.to_owned()));
    assert_eq!(parsed(r"app-my\x2dapp-123.scope"), got(None, "my-app"));
    assert_eq!(
        parsed("app-flatpak-com.vivaldi.Vivaldi-715763675.scope"),
        got(Some("flatpak"), "com.vivaldi.Vivaldi")
    );
    assert_eq!(
        parsed("app-steam-app404790-393800.scope"),
        got(Some("steam"), "app404790")
    );
    assert_eq!(
        parsed(r"app-gnome-Godot\x20Engine.scope"),
        got(Some("gnome"), "Godot Engine")
    );
    assert_eq!(
        parsed("app-gnome-chat@autostart.service"),
        got(Some("gnome"), "chat")
    );
    assert_eq!(parsed("run-p10240-i25124.scope"), None);

    let text = "[Desktop Entry]\nType=Application\nName=Chat\nName[fr]=Causette\n\
                StartupWMClass=chat-window\n[Desktop Action new]\nName=New window\n";
    let entry = Entry::parse("chat", text).unwrap();
    assert_eq!(entry.kind, None);
    assert_eq!(
        (entry.name.as_str(), entry.wm_class.as_deref()),
        ("Chat", Some("chat-window"))
    );
    assert!(
        Entry::parse(
            "x",
            "[Desktop Entry]\nType=Application\nName=X\nNoDisplay=true\n"
        )
        .is_none()
    );
}

#[test]
fn test_t_desk_066_a_menu_entry_of_a_game_is_of_the_games() {
    let text = "[Desktop Entry]\nType=Application\nName=Mines\nCategories=GNOME;Game;\n";
    let entry = Entry::parse("mines", text).unwrap();
    assert_eq!(entry.kind, Some(afe_lock_core::AppKind::Games));
}

#[test]
fn test_t_desk_031_a_listed_app_has_the_icon_of_its_menu_entry() {
    let folder = std::env::temp_dir().join(format!("afe-lock-icons-{}", std::process::id()));
    let write = |path: &str, text: &str| {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let menu = "[Desktop Entry]\nType=Application\nName=";
    write(
        "applications/game.desktop",
        &format!("{menu}Game\nIcon=joystick\n"),
    );
    write("applications/chat.desktop", &format!("{menu}Chat\n"));
    write(
        "applications/gone.desktop",
        &format!("{menu}Gone\nIcon=nowhere\n"),
    );
    write("icons/hicolor/48x48/apps/joystick.png", "small");
    write("icons/hicolor/scalable/apps/joystick.svg", "<svg/>");

    let mut listed = Entry::read(std::slice::from_ref(&folder));
    listed.sort_by(|a, b| a.id.cmp(&b.id));
    let icons: Vec<_> = listed.into_iter().map(|e| (e.id, e.icon)).collect();
    fs::remove_dir_all(&folder).unwrap();

    let sharp = folder.join("icons/hicolor/scalable/apps/joystick.svg");
    assert_eq!(
        icons,
        [
            ("chat".to_owned(), None),
            ("game".to_owned(), Some(sharp)),
            ("gone".to_owned(), None),
        ]
    );
}

#[test]
fn test_t_desk_035_the_windows_shell_and_settings_are_never_touched() {
    let apps = [
        "explorer.exe",
        "systemsettings.exe",
        "applicationframehost.exe",
    ];
    let mut s = Sim::new(&apps, OnOpen::Close, None);
    for (at, app) in apps.iter().enumerate() {
        run(s.fake(), app, 10 + at as u32);
    }
    s.lock();
    s.force();
    assert!(s.fake().ended.is_empty(), "{:?}", s.fake().ended);
    assert!(s.fake().closed.is_empty() && s.fake().minimised.is_empty());
}
