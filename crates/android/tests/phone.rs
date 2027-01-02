//! What the phone reports and is told (S-AND-001 to S-AND-003).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;

use afe_lock_android::Trouble;
use afe_lock_android::*;
use afe_lock_core::*;
use afe_lock_desktop::*;

const GAME: &str = "com.example.game";
const CHAT: &str = "com.example.chat";
const DIALER: &str = "com.example.dialer";
const SETTINGS: &str = "com.android.settings";
const ITSELF: &str = "io.github.plantaeart.afelock";

fn at(seconds: u64) -> Tick {
    Tick {
        utc: 1_800_000_000 + seconds as i64,
        offset: 0,
        boot: 1,
        mono: 100 + seconds,
        synced: false,
    }
}

fn app(id: &str) -> Entry {
    Entry {
        id: id.into(),
        name: id.rsplit('.').next().unwrap().into(),
        wm_class: None,
        icon: None,
        kind: None,
    }
}

/// A phone with a few apps and a data folder of its own.
struct Sim {
    folder: PathBuf,
    service: Service<Phone>,
    seen: Seen,
    seconds: u64,
}

impl Drop for Sim {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn phone() -> Phone {
    Phone::new(
        [GAME, CHAT, DIALER, SETTINGS, ITSELF].map(app).into(),
        [DIALER, SETTINGS, ITSELF].map(String::from).into(),
    )
}

impl Sim {
    fn new() -> Sim {
        let folder = std::env::temp_dir().join(format!("afe-lock-phone-{}", new_id()));
        let mut sim = Sim {
            service: Service::open(&folder, phone(), at(0)),
            folder,
            seen: Seen {
                front: None,
                screen_off: false,
                seeing: true,
                windowed: Vec::new(),
            },
            seconds: 0,
        };
        sim.look();
        sim
    }

    fn look(&mut self) -> Orders {
        look(&mut self.service, self.seen.clone(), at(self.seconds))
    }

    /// Lets time pass, one look a second; what was ordered at each.
    fn pass(&mut self, seconds: u64) -> Vec<Orders> {
        (0..seconds)
            .map(|_| {
                self.seconds += 1;
                self.look()
            })
            .collect()
    }

    fn front(&mut self, id: &str) -> Orders {
        self.seen.front = Some(id.into());
        self.look()
    }

    fn state(&mut self) -> State {
        match self.service.handle(Request::State).unwrap() {
            Response::State(state) => *state,
            Response::Done(_) => panic!("a state"),
        }
    }

    fn ok(&mut self, request: Request) {
        self.service.handle(request).unwrap();
    }

    /// A group of these apps in profile `p`, with this rule.
    fn set_up(&mut self, apps: &[&str], rule: Rule) {
        self.ok(Request::SaveGroup(Group {
            id: "fun".into(),
            name: "Fun".into(),
            apps: apps
                .iter()
                .map(|&id| App {
                    platform: Platform::Phone,
                    id: id.into(),
                })
                .collect(),
            ..Group::default()
        }));
        self.ok(Request::SaveProfile(Profile {
            daily_days: if rule.is_timed() {
                afe_lock_core::EVERY_DAY.to_vec()
            } else {
                Vec::new()
            },
            id: "p".into(),
            name: "Work".into(),
            message: Some("Back to work".into()),
            groups: [("fun".into(), rule)].into(),
            ..Profile::default()
        }));
    }

    /// The face and title the notification would show for these orders.
    fn notice(&self, orders: &Orders) -> (String, String) {
        let open = orders.open_until.map(|_| "15:20");
        let words = notice(
            &orders.profiles,
            orders
                .soon
                .as_ref()
                .map(|soon| (soon.name.as_str(), "08:02")),
            "free at 15:00",
            orders.focus.as_deref(),
            open,
        );
        let word = |key| words[key].as_str().unwrap().to_owned();
        (word("face"), word("title"))
    }

    fn lock(&mut self) {
        self.ok(Request::LockNow {
            profile: "p".into(),
            minutes: 30,
        });
    }
}

fn at_once() -> Rule {
    Rule {
        warning_minutes: 0,
        ..Rule::default()
    }
}

fn left(orders: &Orders) -> Option<&str> {
    orders.leave.as_deref()
}

#[test]
fn t_and_001_the_launcher_apps_are_offered() {
    let mut sim = Sim::new();
    sim.front("com.android.systemui");
    let mut offered: Vec<_> = sim.state().apps.into_iter().map(|a| a.id).collect();
    offered.sort();
    assert_eq!(offered, [SETTINGS, CHAT, DIALER, GAME, ITSELF]);
    assert_eq!(sim.state().platform, Platform::Phone);
}

#[test]
fn t_and_002_the_app_in_front_is_seen_at_the_next_look() {
    let mut sim = Sim::new();
    sim.front(GAME);
    let open: Vec<_> = sim.state().apps.into_iter().filter(|a| a.open).collect();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].id, GAME);
}

#[test]
fn t_and_003_nothing_counts_while_the_screen_is_off() {
    let mut sim = Sim::new();
    sim.set_up(
        &[GAME],
        Rule {
            daily_minutes: Some(10),
            ..Rule::default()
        },
    );
    sim.front(GAME);
    sim.pass(60);
    sim.seen.screen_off = true;
    sim.pass(600);
    assert_eq!(sim.state().daily[0].left, 9 * 60);
}

#[test]
fn t_and_004_without_the_permission_no_lock_starts() {
    let mut sim = Sim::new();
    sim.set_up(&[GAME], at_once());
    sim.seen.seeing = false;
    sim.pass(1);
    let refusal = sim
        .service
        .handle(Request::LockNow {
            profile: "p".into(),
            minutes: 30,
        })
        .unwrap_err();
    assert!(refusal.contains("accessibility"), "{refusal}");
    assert!(
        sim.state()
            .problems
            .iter()
            .any(|p| p.contains("accessibility"))
    );
}

#[test]
fn t_and_005_a_locked_app_is_left_and_another_stays() {
    let mut sim = Sim::new();
    sim.set_up(&[GAME], at_once());
    sim.lock();
    assert_eq!(left(&sim.front(CHAT)), None);
    assert_eq!(left(&sim.front(GAME)), Some(GAME));
    assert_eq!(left(&sim.front(CHAT)), None);
}

#[test]
fn t_and_006_the_block_screen_names_the_app_the_time_and_the_message() {
    let mut sim = Sim::new();
    sim.set_up(&[GAME], at_once());
    sim.lock();
    let blocked = sim.front(GAME).blocked.unwrap();
    assert_eq!(blocked.name, "game");
    assert_eq!(blocked.free_at, Some(1_800_000_000 + 30 * 60));
    assert_eq!(blocked.messages, ["Back to work"]);
}

#[test]
fn t_and_007_a_countdown_comes_before_the_app_is_left() {
    let mut sim = Sim::new();
    sim.set_up(&[GAME], Rule::default());
    sim.front(GAME);
    sim.lock();
    let during = sim.pass(59);
    assert!(during.iter().all(|o| left(o).is_none()), "left too soon");
    let countdown = during[0].countdown.as_ref().unwrap();
    assert_eq!(countdown.name, "Work");
    assert!((58..=60).contains(&countdown.seconds), "{countdown:?}");
    let after = sim.pass(3);
    assert!(after.iter().any(|o| left(o) == Some(GAME)));
    assert!(
        after.iter().any(|o| o.blocked.is_some()),
        "no block screen after the warning"
    );
}

#[test]
fn t_and_027_the_face_in_the_countdown_grows_angrier() {
    let mut sim = Sim::new();
    sim.set_up(&[GAME], Rule::default());
    sim.front(GAME);
    sim.lock();
    let shown: Vec<(u64, &str)> = sim
        .pass(59)
        .iter()
        .filter_map(|o| o.countdown.as_ref())
        .map(|c| (c.seconds, c.face))
        .collect();
    let face = |left| {
        shown
            .iter()
            .find(|(seconds, _)| *seconds == left)
            .unwrap()
            .1
    };
    assert_eq!(face(31), "suspicious");
    assert_eq!(face(30), "glare");
    assert_eq!(face(11), "glare");
    assert_eq!(face(10), "red");
}

#[test]
fn t_and_023_a_closed_countdown_stays_closed_until_the_last_minute() {
    let mut sim = Sim::new();
    let rule = Rule {
        warning_minutes: 5,
        ..Rule::default()
    };
    sim.set_up(&[GAME], rule);
    sim.front(GAME);
    sim.lock();
    assert!(sim.pass(5).last().unwrap().countdown.is_some());

    sim.service.dismiss_warning();
    let closed = sim.pass(230);
    assert!(
        closed.iter().all(|o| o.countdown.is_none()),
        "shown again too soon"
    );
    let last = sim.pass(10);
    let countdown = last.last().unwrap().countdown.as_ref().unwrap();
    assert!(countdown.seconds <= 60, "{countdown:?}");
}

#[test]
fn t_and_008_a_fold_group_is_left_like_any_other() {
    let mut sim = Sim::new();
    sim.set_up(
        &[GAME],
        Rule {
            on_open: OnOpen::Fold,
            ..at_once()
        },
    );
    sim.lock();
    assert_eq!(left(&sim.front(GAME)), Some(GAME));
}

#[test]
fn t_and_009_protected_apps_are_never_touched() {
    let mut sim = Sim::new();
    sim.set_up(&[GAME, DIALER, SETTINGS, ITSELF], at_once());
    sim.lock();
    for id in [DIALER, SETTINGS, ITSELF] {
        let orders = sim.front(id);
        assert_eq!(left(&orders), None, "{id}");
        assert!(orders.blocked.is_none(), "{id}");
    }
}

#[test]
fn t_and_011_a_killed_process_finds_everything_again() {
    let mut sim = Sim::new();
    sim.set_up(&[GAME], at_once());
    sim.lock();
    sim.pass(5);
    // Nothing is told to the old service: it is gone, its folder stays.
    sim.service = Service::open(&sim.folder, phone(), at(6));
    sim.seconds = 6;
    assert_eq!(left(&sim.front(GAME)), Some(GAME));
    let state = sim.state();
    assert_eq!(state.groups.len(), 1);
    assert_eq!(state.profiles.len(), 1);
}

impl Sim {
    /// As what reading the object gave.
    fn read(&mut self, method: Method, target: Option<Target>, read: Read) -> Option<String> {
        take_key(&mut self.service, method, target, read)
    }

    /// The game locked by a profile with these ways out.
    fn locked_with(&mut self, method: Method) {
        self.set_up(&[GAME], at_once());
        let mut profile = self.state().profiles[0].profile.clone();
        profile.unlock.gate.methods = [method].into();
        self.ok(Request::SaveProfile(profile));
        self.lock();
    }

    fn unlock(&mut self) -> Result<Response, String> {
        self.service.handle(Request::Confirm {
            target: Target::Profile("p".into()),
        })
    }

    /// Opens the unlockable profile for a while.
    fn open(&mut self) {
        self.ok(Request::Open {
            profile: "p".into(),
            choice: Choice::Minutes(15),
        });
    }

    fn is_locked(&mut self) -> bool {
        self.front(CHAT);
        left(&self.front(GAME)).is_some()
    }
}

fn code(text: &str) -> Read {
    Read::Code(text.into())
}

fn work() -> Option<Target> {
    Some(Target::Profile("p".into()))
}

#[test]
fn t_and_013_objects_are_kept_as_fingerprints_and_not_replaced_during_a_lock() {
    let mut sim = Sim::new();
    sim.read(Method::Barcode, None, code("3017620422003"));
    sim.read(Method::Nfc, None, code("04a1b2c3d4e5f6"));
    assert_eq!(sim.state().keys, [Method::Barcode, Method::Nfc].into());
    let folder = sim.folder.clone();
    let saved = fs::read_dir(&folder)
        .unwrap()
        .map(|file| String::from_utf8_lossy(&fs::read(file.unwrap().path()).unwrap()).into_owned())
        .collect::<String>();
    assert!(!saved.contains("3017620422003") && !saved.contains("04a1b2c3d4e5f6"));

    sim.locked_with(Method::Barcode);
    let said = sim.read(Method::Barcode, None, code("other")).unwrap();
    assert!(said.contains("lock"), "{said}");
    let refused = sim.service.handle(Request::RemoveKey(Method::Barcode));
    assert!(refused.is_err());
}

#[test]
fn t_and_015_only_the_registered_barcode_opens() {
    let mut sim = Sim::new();
    sim.read(Method::Barcode, None, code("milk"));
    sim.locked_with(Method::Barcode);
    let blocked = sim.front(GAME).blocked.unwrap();
    assert!(blocked.unlockable, "the block screen offers the way out");

    sim.read(Method::Barcode, work(), code("bread"));
    assert!(sim.unlock().is_err(), "another barcode opens nothing");
    assert!(sim.is_locked());

    sim.read(Method::Barcode, work(), code("milk"));
    let ready = sim.state().profiles[0].wait;
    assert!(matches!(ready, Some(Wait::Ready { .. })), "{ready:?}");
    sim.unlock().unwrap();
    assert!(sim.is_locked(), "unlockable is still locked");
    sim.open();
    assert!(!sim.is_locked());
}

#[test]
fn t_and_016_the_registered_tag_opens_and_nfc_that_is_off_is_said() {
    let mut sim = Sim::new();
    sim.read(Method::Nfc, None, code("04a1b2c3d4e5f6"));
    sim.locked_with(Method::Nfc);
    let said = sim.read(Method::Nfc, work(), Read::Trouble(Trouble::NfcOff));
    assert!(said.unwrap().contains("NFC"));
    assert!(sim.is_locked());

    sim.read(Method::Nfc, work(), code("04a1b2c3d4e5f6"));
    sim.unlock().unwrap();
    sim.open();
    assert!(!sim.is_locked());
}

#[test]
fn t_and_035_each_look_says_what_is_locked_and_until_when() {
    let mut sim = Sim::new();
    let free = sim.front(CHAT);
    assert!(free.locked.is_empty() && free.free_at.is_none(), "{free:?}");

    sim.set_up(&[GAME], at_once());
    sim.lock();
    let locked = sim.look();
    assert_eq!(locked.locked, ["game"]);
    assert_eq!(locked.profiles, ["Work"]);
    assert_eq!(locked.free_at, Some(at(0).utc + 30 * 60));

    let after = sim.pass(30 * 60).pop().unwrap();
    assert!(
        after.locked.is_empty() && after.profiles.is_empty(),
        "{after:?}"
    );

    // Only two are named: the title has no room for more.
    let names = ["Work", "Sleep", "Study", "Calm"].map(String::from);
    assert_eq!(
        notice(&names, None, "", None, None)["title"],
        "Locked: Work, Sleep +2"
    );
}

#[test]
fn t_and_017_a_tag_with_a_random_number_is_not_registered() {
    let mut sim = Sim::new();
    let said = sim.read(Method::Nfc, None, code("08a1b2c3")).unwrap();
    assert!(said.contains("new number"), "{said}");
    assert!(sim.state().keys.is_empty());
}

#[test]
fn test_t_and_037_the_notification_shows_the_face_of_the_state() {
    let mut sim = Sim::new();
    let free = sim.look();
    assert_eq!(sim.notice(&free), ("happy".into(), "AFE lock is on".into()));

    sim.set_up(&[GAME], at_once());
    let mut profile = sim.state().profiles[0].profile.clone();
    profile.unlock.gate.methods = [Method::Wait].into();
    profile.unlock.gate.wait_minutes = 1;
    sim.ok(Request::SaveProfile(profile));
    sim.lock();
    let locked = sim.look();
    let said = sim.notice(&locked);
    assert_eq!(said, ("locked".into(), "Locked: Work".into()));

    sim.ok(Request::Start(Session {
        id: "f".into(),
        name: "Deep".into(),
        icon: "star".into(),
        groups: ["fun".to_owned()].into(),
        mode: Mode::Timer { minutes: 5 },
        stop: None,
        devices: Devices::This,
        on_open: OnOpen::Close,
    }));
    let focused = sim.look();
    assert_eq!(
        sim.notice(&focused),
        ("focused".into(), "Focus: Deep".into())
    );
    let words = notice(
        &focused.profiles,
        None,
        "free at 15:00",
        focused.focus.as_deref(),
        None,
    );
    assert_eq!(words["text"], "Locked: Work");

    // Both end; then the profile is locked again, unlocked by waiting and opened.
    sim.pass(31 * 60);
    sim.lock();
    let target = Target::Profile("p".into());
    sim.ok(Request::Ask {
        target: target.clone(),
        emergency: false,
    });
    sim.pass(5 * 60);
    sim.ok(Request::Confirm { target });
    sim.ok(Request::Open {
        profile: "p".into(),
        choice: Choice::Minutes(15),
    });
    let opened = sim.look();
    let (face, title) = sim.notice(&opened);
    assert_eq!(face, "open", "{title}");
    assert!(title.starts_with("Unlocked until "), "{title}");
}

#[test]
fn test_t_and_043_the_notification_says_a_lock_is_about_to_start() {
    let mut sim = Sim::new();
    sim.set_up(&[GAME], Rule::default());
    let mut profile = sim.state().profiles[0].profile.clone();
    // The clock of these tests starts at 08:00.
    profile.weekly = vec![Weekly {
        days: EVERY_DAY.to_vec(),
        from: "08:02".parse().unwrap(),
        to: "09:00".parse().unwrap(),
    }];
    sim.ok(Request::SaveProfile(profile));

    let early = sim.pass(59).pop().unwrap();
    assert!(early.soon.is_none(), "{early:?}");
    assert_eq!(sim.notice(&early).1, "AFE lock is on");

    // No app of the group in front.
    let soon = sim.pass(2).pop().unwrap();
    assert_eq!(soon.soon.as_ref().unwrap().at, at(120).utc);
    assert_eq!(sim.notice(&soon).1, "Work locks at 08:02");

    let started = sim.pass(60).pop().unwrap();
    assert!(started.soon.is_none(), "{started:?}");
    assert_eq!(sim.notice(&started).1, "Locked: Work");
}

#[test]
fn test_t_and_039_only_a_locked_app_in_a_window_is_covered() {
    let mut sim = Sim::new();
    sim.set_up(&[GAME, DIALER], at_once());
    sim.seen.windowed = [GAME, CHAT, DIALER].map(String::from).into();
    assert!(sim.front(CHAT).cover.is_empty(), "nothing locked");
    sim.lock();
    let cover = sim.front(CHAT).cover;
    assert_eq!(cover.len(), 1, "{cover:?}");
    assert_eq!(cover[0].app, GAME);
    assert_eq!(cover[0].words, "game is locked\nTap to close");

    // Warned on the app in use: covered when the warning ends.
    let mut sim = Sim::new();
    sim.set_up(&[GAME], Rule::default());
    sim.seen.windowed = [GAME.to_owned()].into();
    sim.front(GAME);
    sim.lock();
    assert!(sim.pass(30).iter().all(|o| o.cover.is_empty()));
    assert_eq!(sim.pass(35).last().unwrap().cover.len(), 1);
}
