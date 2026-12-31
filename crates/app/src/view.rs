//! From what the service knows to what the screens show: words, hours and icons. No rule
//! is decided here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use afe_lock_core::*;
use afe_lock_core::{tr, words};
use afe_lock_desktop::{SeenProfile, SeenSession, State};
use afe_lock_ui::complex::{AppFace, AppView};
use afe_lock_ui::design::{Look, Mode as Shade, PALETTES};
use afe_lock_ui::screens::{
    AppItem, Brand, Daily, Lock, Model, Next, Opening, Paired, Running, Syncing, Unlocked, Way,
    hour_words,
};
use chrono::{DateTime, Datelike, Local, TimeDelta, Timelike};

const SHADES: [(Shade, &str); 3] = [
    (Shade::System, "system"),
    (Shade::Light, "light"),
    (Shade::Dark, "dark"),
];
const VIEWS: [(AppView, &str); 3] = [
    (AppView::List, "list"),
    (AppView::Grid, "grid"),
    (AppView::Icons, "icons"),
];

/// The palette and the mode, as they are saved.
pub fn settings_of(look: Look) -> [&'static str; 2] {
    let mode = SHADES.iter().find(|s| s.0 == look.mode);
    [look.palette, mode.map_or(SHADES[0].1, |s| s.1)]
}

pub fn view_name(view: AppView) -> &'static str {
    VIEWS
        .iter()
        .find(|v| v.0 == view)
        .map_or(VIEWS[0].1, |v| v.1)
}

/// The colours the saved settings choose, for every window.
pub fn look(settings: &BTreeMap<String, String>) -> Look {
    let usual = Look::default();
    let saved = |name: &str| settings.get(name).map(String::as_str);
    Look {
        palette: PALETTES
            .iter()
            .find(|p| Some(p.key) == saved("palette"))
            .map_or(usual.palette, |p| p.key),
        mode: SHADES
            .iter()
            .find(|s| Some(s.1) == saved("mode"))
            .map_or(usual.mode, |s| s.0),
    }
}

/// Whether the saved settings read hours on a 12 hour clock.
pub fn twelve(settings: &BTreeMap<String, String>) -> bool {
    settings.get("hours").is_some_and(|hours| hours == "12")
}

/// The longest an unlockable profile is opened for, which a full ring stands for.
const LONGEST_OPEN: u64 = OPEN_MINUTES[2] as u64 * 60;

/// The clock of the user, set against the time the service counts.
struct Clock {
    now: DateTime<Local>,
    counted: i64,
    twelve: bool,
}

impl Clock {
    fn local(&self, utc: i64) -> DateTime<Local> {
        self.now + TimeDelta::seconds(utc - self.counted)
    }

    /// The hour, with the day when it is not today.
    fn hour(&self, utc: i64) -> String {
        let at = self.local(utc);
        let hour = hour_words(at.time(), self.twelve);
        if at.date_naive() == self.now.date_naive() {
            hour
        } else {
            format!("{} {hour}", words::day(at.weekday()))
        }
    }

    /// When a lock comes: "Tonight 23:00".
    fn coming(&self, utc: i64) -> String {
        let at = self.local(utc);
        let day = match (at.date_naive() - self.now.date_naive()).num_days() {
            0 if at.hour() >= 18 => tr!("view.tonight"),
            0 => tr!("view.today"),
            1 => tr!("view.tomorrow"),
            _ => words::day(at.weekday()),
        };
        format!("{day} {}", hour_words(at.time(), self.twelve))
    }
}

fn time_left(seconds: u64) -> String {
    let minutes = seconds.div_ceil(60);
    let time = match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    };
    tr!("view.left", time = time)
}

/// What is left of a whole, from 1 down to 0.
fn part(left: u64, whole: u64) -> f32 {
    // Days of seconds at most: exact enough for a bar.
    left as f32 / whole.max(1) as f32
}

fn waiting(wait: Wait, total: u64) -> Way {
    match wait {
        Wait::Waiting { left, emergency } => Way::Waiting {
            left,
            part: part(left, total),
            emergency,
        },
        Wait::Ready { left } => Way::Ready { left },
    }
}

/// `keys` are the registered objects this device can read.
fn profile_way(seen: &SeenProfile, keys: &BTreeSet<Method>, clock: &Clock) -> Way {
    let unlock = &seen.profile.unlock;
    if let Some(wait) = seen.wait {
        let total = match wait {
            Wait::Waiting {
                emergency: true, ..
            } => u64::from(unlock.emergency_wait) * 60,
            _ => u64::from(unlock.gate.wait_minutes) * 60,
        };
        return waiting(wait, total);
    }
    if seen.status.unlockable {
        return Way::Unlockable;
    }
    // Used-up time alone leaves only the emergency unlock.
    let open = !seen.status.used_up_only;
    let wait = open && unlock.gate.methods.contains(&Method::Wait);
    let [scan, tap] = [Method::Barcode, Method::Nfc]
        .map(|method| open && unlock.gate.methods.contains(&method) && keys.contains(&method));
    if !wait && !unlock.emergency && !scan && !tap {
        return Way::None;
    }
    Way::Ask {
        wait,
        scan,
        tap,
        emergency: unlock
            .emergency
            .then(|| seen.status.emergency_back.map(|back| clock.hour(back))),
    }
}

fn session_way(seen: &SeenSession) -> Way {
    let stop = seen.session.stop.as_ref();
    if let Some(wait) = seen.wait {
        let total = stop.map_or(0, |gate| u64::from(gate.wait_minutes) * 60);
        return waiting(wait, total);
    }
    match stop {
        _ if seen.session.mode == afe_lock_core::Mode::Stopwatch => Way::Free,
        None => Way::Free,
        Some(gate) if gate.methods.contains(&Method::Wait) => Way::Ask {
            wait: true,
            scan: false,
            tap: false,
            emergency: None,
        },
        Some(_) => Way::None,
    }
}

fn running(seen: SeenSession) -> Running {
    let phase = seen.phase;
    let status = match phase.round {
        Some((round, rounds)) if phase.resting => {
            tr!("view.break_round", round = round, rounds = rounds)
        }
        Some((round, rounds)) => tr!("view.work_round", round = round, rounds = rounds),
        None => tr!("view.focusing").to_owned(),
    };
    Running {
        way: session_way(&seen),
        time: format!("{}:{:02}", phase.seconds / 60, phase.seconds % 60),
        part: phase
            .length
            .map_or(1., |length| part(phase.seconds, length)),
        status,
        session: seen.session,
    }
}

/// The hour of this device's day at an instant, as the user reads hours.
pub fn hour_of(at: i64, twelve: bool) -> Option<String> {
    let at = DateTime::from_timestamp(at, 0)?;
    Some(hour_words(at.with_timezone(&Local).time(), twelve))
}

/// When a blocked app is free, in words.
pub fn free_words(free_at: Option<i64>, twelve: bool) -> String {
    free_at.and_then(|at| hour_of(at, twelve)).map_or_else(
        || tr!("view.until_stopped").to_owned(),
        |time| tr!("lock.free_at", time = time),
    )
}

pub fn view(state: State) -> Model {
    let platform = state.platform;
    let keys = if platform == Platform::Phone {
        state.keys
    } else {
        BTreeSet::new()
    };
    let twelve = twelve(&state.settings);
    let clock = Clock {
        now: Local::now(),
        counted: state.now,
        twelve,
    };
    let mut apps: Vec<AppItem> = state
        .apps
        .into_iter()
        .map(|a| AppItem {
            platform,
            id: a.id,
            name: a.name,
            open: a.open,
            icon: a.icon,
            device: None,
            away: false,
            coming: false,
            kind: a.kind,
        })
        .collect();
    // What another device of the same kind has too is listed once.
    let mut listed: BTreeSet<(Platform, String)> =
        apps.iter().map(|a| (a.platform, a.id.clone())).collect();
    apps.extend(state.others.into_iter().filter_map(|o| {
        listed
            .insert((o.platform, o.id.clone()))
            .then_some(AppItem {
                platform: o.platform,
                id: o.id,
                name: o.name,
                open: false,
                icon: o.icon,
                device: Some(o.device),
                away: false,
                coming: o.coming,
                kind: o.kind,
            })
    }));
    // An app of a group that no device here has is still shown (S-UI-004 R31), under the
    // name a backup gave it or else the last part of its id.
    let mut known: BTreeMap<(Platform, String), (String, Option<PathBuf>)> = state
        .known
        .into_iter()
        .map(|k| ((k.platform, k.id), (k.name, k.icon)))
        .collect();
    for app in state.groups.iter().flat_map(|g| &g.apps) {
        let key = (app.platform, app.id.clone());
        if !listed.insert(key.clone()) {
            continue;
        }
        let (name, icon) = known.remove(&key).unwrap_or_else(|| {
            let last = app
                .id
                .rsplit(['.', '/', '\\'])
                .find(|part| !part.is_empty());
            (last.unwrap_or(&app.id).to_owned(), None)
        });
        apps.push(AppItem {
            platform: app.platform,
            id: app.id.clone(),
            name,
            open: false,
            icon,
            device: None,
            away: true,
            coming: false,
            kind: None,
        });
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());

    let mut locks = Vec::new();
    let mut open = Vec::new();
    let mut next = Vec::new();
    for seen in &state.profiles {
        let (profile, status) = (&seen.profile, &seen.status);
        let opening = match status.open {
            Some(Opened::Until(at)) => {
                let left = u64::try_from(at - state.now).unwrap_or(0);
                Some(Opening::Until {
                    hour: clock.hour(at),
                    left,
                    part: part(left, LONGEST_OPEN),
                })
            }
            Some(Opened::Off) => Some(Opening::Off),
            None => {
                (status.unlockable && status.locked_until.is_none()).then_some(Opening::Unlockable)
            }
        };
        if let Some(state) = opening {
            open.push(Unlocked {
                profile: profile.id.clone(),
                name: profile.name.clone(),
                state,
            });
        }
        let Some(end) = status.locked_until else {
            let off = status.open == Some(Opened::Off);
            if let Some(start) = status.next_start.filter(|_| !off) {
                next.push((start, profile.id.clone()));
            }
            continue;
        };
        let seconds = |from: i64| u64::try_from(end - from).unwrap_or(0);
        let left = seconds(state.now);
        let held: Vec<&Group> = state
            .groups
            .iter()
            .filter(|g| profile.groups.contains_key(&g.id))
            .collect();
        // Used-up times alone lock their apps, not all of the profile's.
        let used_up = |a: &AppItem| {
            let mut out = state.daily.iter().filter(|d| d.left == 0);
            out.any(|d| match &d.app {
                Some(app) => a.is(app),
                None => held
                    .iter()
                    .any(|g| g.id == d.group && g.apps.iter().any(|x| a.is(x))),
            })
        };
        locks.push(Lock {
            profile: profile.id.clone(),
            name: profile.name.clone(),
            used_up: status.used_up_only,
            apps: apps
                .iter()
                .filter(|a| held.iter().any(|g| g.apps.iter().any(|x| a.is(x))))
                .filter(|a| !status.used_up_only || used_up(a))
                .map(|a| AppFace {
                    name: a.label().into(),
                    icon: a.icon.clone(),
                    away: a.away,
                    coming: a.coming,
                })
                .collect(),
            until: clock.hour(end),
            left: time_left(left),
            part: part(left, seconds(status.locked_since.unwrap_or(state.now))),
            way: profile_way(seen, &keys, &clock),
            paused: matches!(status.open, Some(Opened::Until(_))),
        });
    }
    next.sort();

    Model {
        // The window, or the phone, looks for it itself.
        update: None,
        phone: platform == Platform::Phone,
        // The phone says these itself.
        brand: Brand::default(),
        android: 0,
        unsure: Vec::new(),
        missing: Vec::new(),
        blocked: None,
        keys,
        devices: state
            .devices
            .into_iter()
            .map(|d| Paired {
                id: d.id,
                name: d.name,
                platform: d.platform,
                brand: d.brand,
                model: d.model,
                version: d.version,
            })
            .collect(),
        code: state.code,
        unpairing: state.unpairing,
        // The phone itself says it, over this.
        local_off: false,
        sync: state.sync.map(|s| Syncing {
            device: s.device,
            got: s.got,
            total: s.total,
            waiting: s.waiting,
        }),
        twelve,
        language: Language::from_code(state.settings.get("language").map_or("", String::as_str)),
        daily: state
            .daily
            .into_iter()
            // Another kind of device's app has no time to show here.
            .filter(|d| d.app.as_ref().is_none_or(|a| a.platform == platform))
            .map(|d| Daily {
                group: d.group,
                app: d.app.map(|a| a.id),
                left: u32::try_from(d.left.div_ceil(60)).unwrap_or(u32::MAX),
                limit: d.limit,
            })
            .collect(),
        next: next
            .into_iter()
            .map(|(start, profile)| Next {
                profile,
                at: clock.coming(start),
            })
            .collect(),
        // One is shown: the one that is hardest to stop.
        running: state
            .running
            .into_iter()
            .max_by_key(|seen| seen.session.stop.is_some())
            .map(running),
        look: look(&state.settings),
        view: VIEWS
            .iter()
            .find(|v| Some(v.1) == state.settings.get("view").map(String::as_str))
            .map_or(AppView::List, |v| v.0),
        profiles: state.profiles.into_iter().map(|s| s.profile).collect(),
        apps,
        groups: state.groups,
        locks,
        open,
        held: state.held,
        saved: state.saved,
        offline: false,
        notices: state.problems,
    }
}
