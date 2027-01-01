//! Made-up data that behaves enough like the service to click through: for the preview and
//! its pictures. Waits last 10 seconds.

use std::collections::BTreeSet;
use std::time::Duration;

use afe_lock_core::*;
use chrono::{Local, NaiveTime, TimeDelta, Weekday};

use gpui_kit::{Context, Window};

use super::model::said;
use super::{
    Action, AppItem, Backend, Brand, Daily, Lock, Model, Next, Notice, Opening, Paired, Permission,
    Running, Screens, Section, Syncing, Unlocked, Update, Way, hour_words,
};
use crate::complex::{AppFace, AppView};
use crate::design::Look;

const WAIT: u64 = 10;
const CONFIRM: u64 = 300;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scenario {
    FirstRun,
    Free,
    Locked,
}

#[derive(Default)]
pub struct Fake {
    model: Model,
    /// Seconds the focus session has run.
    focused: u64,
    /// How many ids were given out.
    made: u32,
    /// The profiles whose emergency unlock is being waited for.
    urgent: BTreeSet<String>,
    /// The release there is to find.
    newer: Option<String>,
}

fn group(id: &str, name: &str, icon: &str, apps: Vec<String>) -> Group {
    Group {
        id: id.into(),
        name: name.into(),
        icon: icon.into(),
        apps: apps
            .into_iter()
            .map(|id| App {
                platform: Platform::Desktop,
                id,
            })
            .collect(),
    }
}

/// Three apps whose id or name hold one of `words`, made up to two with any other.
fn pick(apps: &[AppItem], words: &[&str]) -> Vec<String> {
    let like = |app: &AppItem| {
        let text = format!("{} {}", app.id, app.name).to_lowercase();
        words.iter().any(|word| text.contains(word))
    };
    let mut picked: Vec<String> = apps
        .iter()
        .filter(|a| like(a))
        .take(3)
        .map(|a| a.id.clone())
        .collect();
    // Spread the fill over the list, so that two groups do not look the same.
    let start = words.len() * 3 % apps.len().max(1);
    for app in apps.iter().cycle().skip(start).take(apps.len()) {
        if picked.len() >= 2 {
            break;
        }
        if !picked.contains(&app.id) {
            picked.push(app.id.clone());
        }
    }
    picked
}

fn rule(on_open: OnOpen, daily_minutes: Option<u32>) -> Rule {
    Rule {
        daily_minutes,
        on_open,
        ..Rule::default()
    }
}

struct Sketch {
    id: &'static str,
    name: &'static str,
    icon: &'static str,
    groups: &'static [(&'static str, OnOpen, Option<u32>)],
    /// With none, a Daily time profile of every day.
    days: usize,
    hours: (u32, u32),
}

fn profile(sketch: &Sketch) -> Profile {
    let hour = |h| NaiveTime::from_hms_opt(h, 0, 0).unwrap_or_default();
    let timed = sketch.days == 0;
    Profile {
        id: sketch.id.into(),
        name: sketch.name.into(),
        icon: sketch.icon.into(),
        groups: sketch
            .groups
            .iter()
            .map(|&(id, on_open, daily)| (id.to_owned(), rule(on_open, daily)))
            .collect(),
        daily_days: if timed {
            EVERY_DAY.to_vec()
        } else {
            Vec::new()
        },
        weekly: (!timed)
            .then(|| Weekly {
                days: EVERY_DAY.iter().copied().take(sketch.days).collect(),
                from: hour(sketch.hours.0),
                to: hour(sketch.hours.1),
            })
            .into_iter()
            .collect(),
        unlock: Unlock {
            gate: Gate {
                methods: BTreeSet::from([Method::Wait]),
                wait_minutes: 5,
                confirm: Confirm::Within,
                confirm_minutes: 5,
            },
            emergency: true,
            emergency_wait: 60,
            emergency_open: 60,
        },
        message: Some("Finish the report first.".into()),
        ..Profile::default()
    }
}

const WORK: Sketch = Sketch {
    id: "work",
    name: "Work",
    icon: "briefcase",
    groups: &[
        ("games", OnOpen::Close, None),
        ("chat", OnOpen::Fold, None),
        ("video", OnOpen::Close, None),
    ],
    days: 5,
    hours: (9, 17),
};
const LIMITS: Sketch = Sketch {
    id: "limits",
    name: "Limits",
    icon: "gamepad-2",
    groups: &[
        ("games", OnOpen::Close, Some(60)),
        ("video", OnOpen::Close, Some(30)),
    ],
    days: 0,
    hours: (0, 0),
};
const SLEEP: Sketch = Sketch {
    id: "sleep",
    name: "Sleep",
    icon: "moon",
    groups: &[("games", OnOpen::Close, None)],
    days: 7,
    hours: (23, 7),
};
const STUDY: Sketch = Sketch {
    id: "new",
    name: "Study",
    icon: "book-open",
    groups: &[("chat", OnOpen::Close, None)],
    days: 5,
    hours: (18, 20),
};

/// Apps for when none are given: tests and pictures need no real ones.
fn made_up() -> Vec<AppItem> {
    [
        ("chat", "Chat", true),
        ("game", "Space Game", false),
        ("video", "Video", false),
        ("social", "Social", true),
        ("music", "Music", false),
        ("mail", "Mail", false),
        ("shop", "Shop", false),
        ("forum", "Forum", false),
    ]
    .map(|(id, name, open)| AppItem {
        platform: Platform::Desktop,
        id: id.into(),
        name: name.into(),
        open,
        icon: None,
        device: None,
        away: false,
        coming: false,
        kind: match id {
            "chat" => Some(AppKind::Messaging),
            "game" => Some(AppKind::Games),
            "video" => Some(AppKind::Video),
            "social" => Some(AppKind::Social),
            "shop" => Some(AppKind::Shopping),
            _ => None,
        },
    })
    .to_vec()
}

fn session(id: &str, name: &str, mode: Mode, groups: &[&str]) -> Session {
    Session {
        id: id.into(),
        name: name.into(),
        icon: match mode {
            Mode::Timer { .. } => "book-open",
            Mode::Pomodoro { .. } => "briefcase",
            Mode::Stopwatch => "play",
        }
        .into(),
        mode,
        groups: groups.iter().map(|&g| g.to_owned()).collect(),
        stop: None,
        devices: Devices::This,
        on_open: OnOpen::Close,
    }
}

impl Fake {
    pub fn new(scenario: Scenario, look: Look) -> Fake {
        Fake::with_apps(scenario, look, made_up())
    }

    /// The made-up groups and profiles over these apps.
    pub fn with_apps(scenario: Scenario, look: Look, apps: Vec<AppItem>) -> Fake {
        let games = pick(&apps, &["steam", "game", "lutris", "heroic"]);
        let chat = pick(
            &apps,
            &["discord", "telegram", "slack", "chat", "social", "vivaldi"],
        );
        let video = pick(&apps, &["vlc", "video", "totem", "firefox"]);
        let music = pick(&apps, &["spotify", "music", "rhythmbox"]);
        let mut fake = Fake {
            model: Model {
                apps,
                look,
                ..Model::default()
            },
            focused: 0,
            urgent: BTreeSet::new(),
            made: 0,
            newer: None,
        };
        if scenario == Scenario::FirstRun {
            return fake;
        }
        let model = &mut fake.model;
        model.groups = vec![
            group("games", "Games", "gamepad-2", games),
            group("chat", "Chat", "message-circle", chat),
            group("video", "Video", "play", video),
            group("music", "Music", "headphones", music),
        ];
        model.profiles = vec![profile(&WORK), profile(&SLEEP), profile(&LIMITS)];
        model.daily = vec![
            Daily {
                group: "games".into(),
                app: None,
                left: 42,
                limit: 60,
            },
            Daily {
                group: "video".into(),
                app: None,
                left: 5,
                limit: 30,
            },
        ];
        // One app with a time of its own, so that "Advanced" has something to show.
        let first = model.groups.first().and_then(|g| g.apps.first()).cloned();
        let games = model
            .profiles
            .iter_mut()
            .find(|p| p.id == LIMITS.id)
            .and_then(|p| p.groups.get_mut("games"));
        if let (Some(app), Some(rule)) = (first, games) {
            model.daily.push(Daily {
                group: "games".into(),
                app: Some(app.id.clone()),
                left: 12,
                limit: 30,
            });
            rule.app_minutes.insert(app, 30);
        }
        model.saved = vec![
            session("deep", "Deep work", Mode::Timer { minutes: 45 }, &["chat"]),
            session("pomodoro", "Pomodoro", Mode::POMODORO, &["games", "chat"]),
            session("watch", "Stopwatch", Mode::Stopwatch, &["video"]),
        ];
        fake.schedule();
        if scenario == Scenario::Locked {
            fake.lock("work", 161);
        }
        fake
    }

    /// With a device paired, which has two apps of its own.
    pub fn paired(mut self) -> Fake {
        self.pair();
        self
    }

    /// The other kind of device: a phone for a computer, a computer for a phone.
    fn pair(&mut self) {
        let (platform, name) = if self.model.phone {
            (Platform::Desktop, "Laptop")
        } else {
            (Platform::Phone, "Phone")
        };
        let (brand, model) = if platform == Platform::Phone {
            ("OnePlus", "CPH2653")
        } else {
            ("ASUS", "Zephyrus G14")
        };
        self.model.devices = vec![Paired {
            id: "other".into(),
            name: name.into(),
            platform,
            brand: brand.into(),
            model: model.into(),
            version: env!("CARGO_PKG_VERSION").into(),
        }];
        self.model.code = None;
        self.model.unpairing = vec!["Break apps".into()];
        let theirs = [("clock", "Clock"), ("calc", "Calculator")].map(|(id, app)| AppItem {
            platform,
            id: id.into(),
            name: app.into(),
            open: false,
            icon: None,
            device: Some(name.into()),
            away: false,
            coming: false,
            kind: None,
        });
        self.model.apps.extend(theirs);
    }

    /// With a release newer than this one, found when it is looked for.
    pub fn newer(mut self, version: &str) -> Fake {
        self.release(version);
        self
    }

    /// A release comes out.
    pub fn release(&mut self, version: &str) {
        self.newer = Some(version.into());
    }

    /// Shows a state of an update, for the card's looks.
    pub fn set_update(&mut self, update: Update) {
        self.model.update = Some(update);
    }

    /// The same on a phone that has not given these permissions.
    pub fn phone(mut self, missing: &[Permission]) -> Fake {
        self.model.phone = true;
        self.model.missing = missing.to_vec();
        self
    }

    /// With icons on their way from a paired device.
    pub fn syncing(mut self, sync: Syncing) -> Fake {
        self.model.sync = Some(sync);
        self
    }

    /// A phone that may not use its local network.
    pub fn local_off(mut self) -> Fake {
        (self.model.android, self.model.local_off) = (37, true);
        self
    }

    /// A phone of this brand, which cannot tell whether these are on.
    pub fn brand(mut self, brand: Brand, unsure: &[Permission]) -> Fake {
        self.model.brand = brand;
        self.model.unsure = unsure.to_vec();
        self
    }

    /// With a locked app just left.
    pub fn blocked(mut self, notice: Notice) -> Fake {
        self.model.blocked = Some(notice);
        self
    }

    /// When the free profiles lock next, in made-up words.
    fn schedule(&mut self) {
        let model = &mut self.model;
        let at = |p: &Profile| match p.id.as_str() {
            "sleep" => Some(format!("{} 23:00", tr!("view.tonight"))),
            "work" => Some(format!("{} 09:00", words::day(Weekday::Mon))),
            _ => p
                .weekly
                .first()
                .map(|w| tr!("view.at", hour = hour_words(w.from, model.twelve))),
        };
        model.next = model
            .profiles
            .iter()
            .filter(|p| !model.locks.iter().any(|l| l.profile == p.id))
            .filter_map(|p| {
                Some(Next {
                    profile: p.id.clone(),
                    at: at(p)?,
                })
            })
            .collect();
        // Tonight comes before Monday.
        model
            .next
            .sort_by_key(|n| n.at.starts_with(words::day(Weekday::Mon)));
    }

    /// Groups a running lock holds.
    fn hold(&mut self) {
        self.model.held = self
            .model
            .profiles
            .iter()
            .filter(|p| self.model.locks.iter().any(|l| l.profile == p.id))
            .flat_map(|p| p.groups.keys().cloned())
            .collect();
        self.schedule();
    }

    fn lock(&mut self, id: &str, minutes: u32) {
        let Some(profile) = self.model.profiles.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let groups: Vec<&Group> = self
            .model
            .groups
            .iter()
            .filter(|g| profile.groups.contains_key(&g.id))
            .collect();
        let apps = self
            .model
            .apps
            .iter()
            .filter(|a| groups.iter().any(|g| g.apps.iter().any(|x| a.is(x))))
            .map(|a| AppFace {
                name: a.label().into(),
                icon: a.icon.clone(),
                away: a.away,
                coming: a.coming,
            })
            .collect();
        let end = Local::now() + TimeDelta::minutes(i64::from(minutes));
        let time = match (minutes / 60, minutes % 60) {
            (0, m) => format!("{m} min"),
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m} min"),
        };
        let left = tr!("view.left", time = time);
        self.model.locks.retain(|l| l.profile != id);
        self.model.open.retain(|o| o.profile != id);
        self.model.locks.push(Lock {
            profile: profile.id.clone(),
            name: profile.name.clone(),
            apps,
            until: hour_words(end.time(), self.model.twelve),
            left,
            part: 0.66,
            way: ways(&profile),
            paused: false,
            used_up: false,
        });
        self.hold();
    }

    /// A wait is confirmed: the user picks next, unless it was the emergency unlock.
    fn confirm(&mut self, id: &str) {
        let emergency = self.urgent.remove(id);
        let lock = self.model.locks.iter_mut().find(|l| l.profile == id);
        if let Some(lock) = lock {
            lock.way = Way::Unlockable;
        }
        if emergency {
            let profile = self.model.profiles.iter().find(|p| p.id == id);
            let minutes = profile.map_or(60, |p| p.unlock.emergency_open);
            self.open(id, Choice::Minutes(minutes));
        }
    }

    /// The lock stops holding, as `state` says.
    fn leave(&mut self, id: &str, state: Opening) {
        let Some(lock) = self.model.locks.iter_mut().find(|l| l.profile == id) else {
            return;
        };
        lock.paused = true;
        let name = lock.name.clone();
        self.model.open.retain(|o| o.profile != id);
        self.model.open.push(Unlocked {
            profile: id.to_owned(),
            name,
            state,
        });
        self.hold();
    }

    fn open(&mut self, id: &str, choice: Choice) {
        let state = match choice {
            Choice::Minutes(minutes) => {
                let back = Local::now() + TimeDelta::minutes(i64::from(minutes));
                Opening::Until {
                    hour: hour_words(back.time(), self.model.twelve),
                    left: u64::from(minutes) * 60,
                    part: (minutes as f32 / 30.).min(1.),
                }
            }
            Choice::Off => Opening::Off,
        };
        self.leave(id, state);
    }

    fn relock(&mut self, id: &str) {
        let way = self.model.profiles.iter().find(|p| p.id == id).map(ways);
        if let (Some(way), Some(lock)) =
            (way, self.model.locks.iter_mut().find(|l| l.profile == id))
        {
            lock.way = way;
            lock.paused = false;
        }
        self.model.open.retain(|o| o.profile != id);
        self.hold();
    }

    fn way(&mut self, target: &Target) -> Option<&mut Way> {
        match target {
            Target::Profile(id) => self
                .model
                .locks
                .iter_mut()
                .find(|l| &l.profile == id)
                .map(|l| &mut l.way),
            Target::Session(_) => self.model.running.as_mut().map(|r| &mut r.way),
        }
    }

    fn clock(&mut self) {
        let Some(running) = &mut self.model.running else {
            return;
        };
        let (shown, part, status) = match running.session.mode {
            Mode::Timer { minutes } => {
                let all = u64::from(minutes) * 60;
                let left = all.saturating_sub(self.focused);
                (
                    left,
                    left as f32 / all.max(1) as f32,
                    tr!("view.focusing").to_owned(),
                )
            }
            Mode::Pomodoro { work, rounds, .. } => {
                let all = u64::from(work) * 60;
                let left = all.saturating_sub(self.focused % all.max(1));
                (
                    left,
                    left as f32 / all.max(1) as f32,
                    tr!("view.work_round", round = 1, rounds = rounds),
                )
            }
            Mode::Stopwatch => (self.focused, 1., tr!("view.focusing").to_owned()),
        };
        running.time = format!("{}:{:02}", shown / 60, shown % 60);
        running.part = part;
        running.status = status;
    }
}

fn ways(profile: &Profile) -> Way {
    let wait = profile.unlock.gate.methods.contains(&Method::Wait);
    if !wait && !profile.unlock.emergency {
        return Way::None;
    }
    Way::Ask {
        wait,
        scan: false,
        tap: false,
        emergency: profile.unlock.emergency.then_some(None),
    }
}

/// The way out of a focus session that asks to wait.
fn stop_way() -> Way {
    Way::Ask {
        wait: true,
        scan: false,
        tap: false,
        emergency: None,
    }
}

impl Backend for Fake {
    fn model(&self) -> Model {
        self.model.clone()
    }

    fn new_id(&mut self, kind: &str) -> String {
        self.made += 1;
        format!("new-{kind}-{}", self.made)
    }

    fn tick(&mut self) {
        let second = Duration::from_secs(1).as_secs();
        let step = |way: &mut Way, ask: &Way| match way {
            Way::Waiting { left, part, .. } => {
                *left = left.saturating_sub(second);
                *part = *left as f32 / WAIT as f32;
                if *left == 0 {
                    *way = Way::Ready {
                        left: Some(CONFIRM),
                    };
                }
            }
            Way::Ready { left: Some(left) } => {
                *left = left.saturating_sub(second);
                if *left == 0 {
                    *way = ask.clone();
                }
            }
            _ => {}
        };
        for lock in &mut self.model.locks {
            let ask = self
                .model
                .profiles
                .iter()
                .find(|p| p.id == lock.profile)
                .map_or(Way::None, ways);
            step(&mut lock.way, &ask);
        }
        if let Some(running) = &mut self.model.running {
            step(&mut running.way, &stop_way());
            self.focused += second;
        }
        self.clock();
    }

    fn run(&mut self, action: Action) -> Result<Option<String>, String> {
        let refused = |refusal| Err(said(refusal));
        match action {
            Action::LockNow { profile, minutes } => {
                self.lock(&profile, minutes);
                return Ok(Some(tr!("service.locked").into()));
            }
            Action::Ask { target, emergency } => {
                if let (true, Target::Profile(id)) = (emergency, &target) {
                    self.urgent.insert(id.clone());
                }
                if let Some(way) = self.way(&target) {
                    *way = Way::Waiting {
                        left: WAIT,
                        part: 1.,
                        emergency,
                    };
                }
            }
            Action::Confirm { target } => match &target {
                Target::Profile(id) => self.confirm(id),
                Target::Session(_) => {
                    self.model.running = None;
                    return Ok(Some(tr!("service.stopped").into()));
                }
            },
            Action::Withdraw { target } => {
                let ask = match &target {
                    Target::Profile(id) => {
                        self.urgent.remove(id);
                        let profile = self.model.profiles.iter().find(|p| &p.id == id);
                        profile.map_or(Way::None, ways)
                    }
                    Target::Session(_) => stop_way(),
                };
                if let Some(way) = self.way(&target) {
                    *way = ask;
                }
            }
            Action::Open { profile, choice } => {
                self.open(&profile, choice);
                return Ok(Some(tr!("service.unlocked").into()));
            }
            Action::Relock(id) => {
                self.relock(&id);
                return Ok(Some(tr!("service.locked_again").into()));
            }
            Action::Rename { id, name } => {
                if let Some(device) = self.model.devices.iter_mut().find(|d| d.id == id)
                    && !name.trim().is_empty()
                {
                    device.name = name.trim().to_owned();
                }
                return Ok(Some(tr!("service.renamed").into()));
            }
            Action::SetLanguage(language) => {
                self.model.language = language;
                words::speak(language);
                return Ok(Some(tr!("service.language").into()));
            }
            Action::SetHours { twelve } => {
                self.model.twelve = twelve;
                self.schedule();
                return Ok(Some(tr!("service.hours").into()));
            }
            Action::SaveGroup(group) => {
                if group.name.is_empty() {
                    return Err(tr!("error.name_group").into());
                }
                if group.apps.is_empty() {
                    return refused(Refusal::NoApp);
                }
                match self.model.groups.iter_mut().find(|g| g.id == group.id) {
                    Some(old) => *old = group,
                    None => self.model.groups.push(group),
                }
                return Ok(Some(tr!("service.group_saved").into()));
            }
            Action::DeleteGroup(id) => {
                let users: Vec<&str> = self
                    .model
                    .profiles
                    .iter()
                    .filter(|p| p.groups.contains_key(&id))
                    .map(|p| p.name.as_str())
                    .collect();
                if !users.is_empty() {
                    return Err(tr!("error.used_by", names = users.join(", ")));
                }
                self.model.groups.retain(|g| g.id != id);
                return Ok(Some(tr!("service.group_deleted").into()));
            }
            Action::SaveProfile(profile) => {
                if profile.groups.is_empty() {
                    return refused(Refusal::NoGroup);
                }
                let id = profile.id.clone();
                match self.model.profiles.iter_mut().find(|p| p.id == id) {
                    Some(old) => *old = profile,
                    None => self.model.profiles.push(profile),
                }
                self.schedule();
                return Ok(Some(self.model.after_saving(&id)));
            }
            Action::DeleteProfile(id) => {
                self.model.profiles.retain(|p| p.id != id);
                self.schedule();
                return Ok(Some(tr!("service.profile_deleted").into()));
            }
            Action::Start(session) => {
                self.focused = 0;
                let way = if session.stop.is_some() && session.mode != Mode::Stopwatch {
                    stop_way()
                } else {
                    Way::Free
                };
                self.model.running = Some(Running {
                    session,
                    time: String::new(),
                    part: 1.,
                    status: String::new(),
                    way,
                });
                self.clock();
                return Ok(Some(tr!("service.focus_started").into()));
            }
            Action::Stop(_) => {
                self.model.running = None;
                return Ok(Some(tr!("service.stopped").into()));
            }
            Action::Save(session) => {
                match self.model.saved.iter_mut().find(|s| s.id == session.id) {
                    Some(old) => *old = session,
                    None => self.model.saved.push(session),
                }
                return Ok(Some(tr!("service.focus_saved").into()));
            }
            Action::Forget(id) => {
                self.model.saved.retain(|s| s.id != id);
                return Ok(Some(tr!("service.focus_deleted").into()));
            }
            Action::SetLook(look) => {
                self.model.look = look;
                return Ok(Some(tr!("service.look").into()));
            }
            Action::SetView(view) => self.model.view = view,
            Action::Export(_) => return Ok(Some("Backup written (not really: preview)".into())),
            // The made-up service is always there.
            Action::StartService => {}
            // The made-up phone gives what it is asked for.
            // The made-up phone reads whatever it is shown.
            Action::ReadKey { method, .. } => {
                self.model.keys.insert(method);
            }
            Action::RemoveKey(method) => {
                self.model.keys.remove(&method);
                return Ok(Some(tr!("service.key_removed").into()));
            }
            Action::Pair => self.model.code = Some(CODE.into()),
            Action::CancelPair => self.model.code = None,
            Action::ScanCode => self.pair(),
            Action::Unpair(id) => {
                self.model.devices.retain(|device| device.id != id);
                self.model.apps.retain(|app| app.device.is_none());
                return Ok(Some(tr!("service.unpaired").into()));
            }
            Action::Allow(permission) => self.model.missing.retain(|&p| p != permission),
            Action::AllowLocalNetwork => self.model.local_off = false,
            Action::StopLocalNetwork => self.model.local_off = true,
            Action::CloseBlock { .. } => self.model.blocked = None,
            Action::CheckUpdate => {
                let now = self.model.update.take();
                self.model.update = Some(Update::checked(now, Ok(self.newer.clone())));
            }
            Action::Update => {
                if let Some(Update::Out(version)) = &self.model.update {
                    self.model.update = Some(Update::Busy(version.clone()));
                }
            }
            Action::Restart => self.model.update = Some(Update::Latest),
            Action::Import(_) => {
                if !self.model.locks.is_empty() {
                    return refused(Refusal::Locked);
                }
                return Ok(Some("Backup read (not really: preview)".into()));
            }
        }
        Ok(None)
    }
}

/// As long as a real pairing code, so that its picture looks like one.
const CODE: &str = concat!(
    "afelock1:{\"id\":\"0000000000000000000000000000000000000000000000000000000000000000\",",
    "\"addr\":{\"id\":\"0000000000000000000000000000000000000000000000000000000000000000\",",
    "\"addrs\":[{\"Relay\":\"https://relay.example.invalid./\"},{\"Ip\":\"192.0.2.1:50000\"},",
    "{\"Ip\":\"198.51.100.1:50000\"},{\"Ip\":\"[2001:db8::1]:50000\"}]},",
    "\"secret\":\"00000000000000000000000000000000\"}"
);

/// The pages worth a picture, with the height that shows all of each.
pub const PAGES: [(&str, Scenario, f32); 38] = [
    ("01-home-locked", Scenario::Locked, 820.),
    ("02-home-waiting", Scenario::Locked, 900.),
    ("03-home-ready", Scenario::Locked, 900.),
    ("04-home-first-run", Scenario::FirstRun, 620.),
    ("05-groups", Scenario::Free, 640.),
    ("06-group-name", Scenario::Free, 640.),
    ("07-group-list", Scenario::Free, 900.),
    ("08-group-grid", Scenario::Free, 760.),
    ("09-group-icons", Scenario::Free, 640.),
    ("10-group-review", Scenario::Free, 640.),
    ("11-profiles", Scenario::Locked, 700.),
    ("12-guide-name", Scenario::Free, 760.),
    ("13-guide-groups", Scenario::Free, 620.),
    ("14-guide-blocking", Scenario::Free, 1200.),
    ("15-guide-unlock", Scenario::Free, 1000.),
    ("16-guide-summary", Scenario::Free, 1000.),
    ("17-profile-review", Scenario::Free, 1000.),
    ("18-profile-edit", Scenario::Free, 1400.),
    ("19-focus", Scenario::Free, 900.),
    ("20-focus-new", Scenario::Free, 620.),
    ("21-focus-review", Scenario::Free, 820.),
    ("22-focus-running", Scenario::Free, 700.),
    ("23-home-lock", Scenario::Free, 700.),
    ("24-settings", Scenario::Free, 900.),
    ("25-home-unlocked", Scenario::Locked, 700.),
    ("28-guide-type", Scenario::Free, 620.),
    ("29-guide-limits", Scenario::Free, 1000.),
    ("30-home-unlockable", Scenario::Locked, 820.),
    ("31-settings-paired", Scenario::Free, 900.),
    ("32-settings-code", Scenario::Free, 900.),
    ("33-group-list-paired", Scenario::Free, 900.),
    ("34-profiles-paired", Scenario::Free, 700.),
    ("35-settings-success", Scenario::Free, 700.),
    ("36-profile-wheel", Scenario::Free, 800.),
    ("37-home-several", Scenario::Locked, 1100.),
    ("38-profiles-opened", Scenario::Locked, 900.),
    ("39-settings-update", Scenario::Free, 760.),
    ("40-profile-pick-time", Scenario::Free, 1100.),
];

impl Screens<Fake> {
    /// Brings the screens to a page of [`PAGES`].
    pub fn picture(&mut self, page: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = &page[3..];
        let section = match name {
            "groups" => Section::Groups,
            p if p.starts_with("focus") => Section::Focus,
            p if p.starts_with("settings") => Section::Settings,
            p if p.starts_with("group-") => Section::Groups,
            p if p.starts_with("home") => Section::Home,
            _ => Section::Profiles,
        };
        if name == "settings-update" {
            self.backend.release("9.9.9");
            self.run(Action::CheckUpdate, window, cx);
        }
        self.show(section, cx);
        let work = Target::Profile("work".into());
        match name {
            "home-waiting" | "home-ready" | "home-unlockable" | "home-unlocked" => {
                let ask = Action::Ask {
                    target: work.clone(),
                    emergency: false,
                };
                self.run(ask, window, cx);
                let seconds = if name == "home-waiting" { 3 } else { WAIT };
                for _ in 0..seconds {
                    self.backend.tick();
                }
                if name == "home-unlocked" || name == "home-unlockable" {
                    self.run(Action::Confirm { target: work }, window, cx);
                }
                if name == "home-unlocked" {
                    let open = Action::Open {
                        profile: "work".into(),
                        choice: Choice::Minutes(15),
                    };
                    self.run(open, window, cx);
                }
                self.refresh(window, cx);
            }
            "settings-paired" => {
                self.run(Action::ScanCode, window, cx);
                self.paired = None;
            }
            "settings-success" => {
                self.run(Action::ScanCode, window, cx);
            }
            "home-several" => {
                for id in ["sleep", "limits"] {
                    self.run(
                        Action::LockNow {
                            profile: id.into(),
                            minutes: 90,
                        },
                        window,
                        cx,
                    );
                }
            }
            "profiles-opened" => {
                self.expanded = self.model.profiles.first().map(|p| p.id.clone());
            }
            "profile-pick-time" => {
                if let Some(profile) = self.model.profiles.first().cloned() {
                    self.edit_profile(profile, false, 3, window, cx);
                    self.toggle_hours(0, window, cx);
                }
            }
            "profile-wheel" => {
                if let Some(profile) = self.model.profiles.first().cloned() {
                    self.edit_profile(profile, false, 3, window, cx);
                    self.pick_hour(0, 0, cx);
                }
            }
            "settings-code" => {
                self.run(Action::Pair, window, cx);
            }
            "profiles-paired" => {
                self.run(Action::ScanCode, window, cx);
                self.paired = None;
            }
            "group-list-paired" => {
                self.run(Action::ScanCode, window, cx);
                self.paired = None;
                if let Some(mut group) = self.model.groups.first().cloned() {
                    group.id = "new".into();
                    self.run(Action::SetView(AppView::List), window, cx);
                    self.edit_group(group, false, true, 1, window, cx);
                }
            }
            "group-name" | "group-list" | "group-grid" | "group-icons" | "group-review" => {
                if let Some(mut group) = self.model.groups.first().cloned() {
                    group.id = "new".into();
                    let (step, view) = match name {
                        "group-name" => (0, AppView::List),
                        "group-list" => (1, AppView::List),
                        "group-grid" => (1, AppView::Grid),
                        "group-icons" => (1, AppView::Icons),
                        _ => (2, AppView::List),
                    };
                    self.run(Action::SetView(view), window, cx);
                    self.edit_group(group, false, true, step, window, cx);
                }
            }
            "profile-review" | "profile-edit" => {
                if let Some(profile) = self.model.profiles.first().cloned() {
                    let step = if name == "profile-edit" { 3 } else { 5 };
                    self.edit_profile(profile, false, step, window, cx);
                    // Something changed, for the review to point at.
                    Self::set(&self.fields.message, "Back to the report.", window, cx);
                }
            }
            "focus-new" => self.new_focus(window, cx),
            "focus-review" => {
                if let Some(session) = self.model.saved.first().cloned() {
                    self.edit_focus(session, false, 4, window, cx);
                }
            }
            "home-lock" => self.ask_lock("work".into(), cx),
            "guide-type" | "guide-name" | "guide-groups" | "guide-blocking" | "guide-unlock"
            | "guide-summary" => {
                let step = match &name[6..] {
                    "type" => 0,
                    "name" => 1,
                    "groups" => 2,
                    "blocking" => 3,
                    "unlock" => 4,
                    _ => 5,
                };
                let mut study = profile(&STUDY);
                study.unlock.emergency = false;
                self.edit_profile(study, true, step, window, cx);
            }
            "guide-limits" => {
                let mut limits = profile(&LIMITS);
                limits.id = "new".into();
                self.edit_profile(limits, true, 3, window, cx);
            }
            "focus-running" => {
                if let Some(mut session) = self.model.saved.first().cloned() {
                    session.stop = Some(Gate {
                        methods: BTreeSet::from([Method::Wait]),
                        wait_minutes: 5,
                        ..Gate::default()
                    });
                    self.run(Action::Start(session), window, cx);
                    for _ in 0..95 {
                        self.backend.tick();
                    }
                    self.refresh(window, cx);
                }
            }
            _ => {}
        }
    }
}
