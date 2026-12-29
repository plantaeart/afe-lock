//! From what the service knows to what the screens show: words, hours and icons. No rule
//! is decided here.

use std::collections::{BTreeMap, BTreeSet};

use afe_lock_core::*;
use afe_lock_desktop::{SeenProfile, SeenSession, State};
use afe_lock_ui::complex::{AppFace, AppView};
use afe_lock_ui::design::{Look, Mode as Shade, PALETTES};
use afe_lock_ui::screens::{
    AppItem, Brand, Daily, Lock, Model, Next, Paired, Running, Unlocked, Way,
};
use chrono::{DateTime, Local, TimeDelta, Timelike};

/// Seconds an emergency unlock takes to come.
const EMERGENCY_WAIT: u64 = 3600;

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

/// The clock of the user, set against the time the service counts.
struct Clock {
    now: DateTime<Local>,
    counted: i64,
}

impl Clock {
    fn local(&self, utc: i64) -> DateTime<Local> {
        self.now + TimeDelta::seconds(utc - self.counted)
    }

    /// The hour, with the day when it is not today.
    fn hour(&self, utc: i64) -> String {
        let at = self.local(utc);
        let format = if at.date_naive() == self.now.date_naive() {
            "%H:%M"
        } else {
            "%a %H:%M"
        };
        at.format(format).to_string()
    }

    /// When a lock comes: "Tonight 23:00".
    fn coming(&self, utc: i64) -> String {
        let at = self.local(utc);
        let day = match (at.date_naive() - self.now.date_naive()).num_days() {
            0 if at.hour() >= 18 => "Tonight".to_owned(),
            0 => "Today".to_owned(),
            1 => "Tomorrow".to_owned(),
            _ => at.format("%a").to_string(),
        };
        format!("{day} {}", at.format("%H:%M"))
    }
}

fn time_left(seconds: u64) -> String {
    let minutes = seconds.div_ceil(60);
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min left"),
        (h, 0) => format!("{h} h left"),
        (h, m) => format!("{h} h {m} min left"),
    }
}

/// What is left of a whole, from 1 down to 0.
fn part(left: u64, whole: u64) -> f32 {
    // Days of seconds at most: exact enough for a bar.
    left as f32 / whole.max(1) as f32
}

fn waiting(wait: Wait, total: u64, minutes: u32) -> Way {
    match wait {
        Wait::Waiting { left, emergency } => Way::Waiting {
            left,
            part: part(left, total),
            emergency,
        },
        Wait::Ready { left } => Way::Ready { left, minutes },
    }
}

/// `keys` are the registered objects this device can read.
fn profile_way(seen: &SeenProfile, keys: &BTreeSet<Method>, clock: &Clock) -> Way {
    let unlock = &seen.profile.unlock;
    if let Some(wait) = seen.wait {
        let total = match wait {
            Wait::Waiting {
                emergency: true, ..
            } => EMERGENCY_WAIT,
            _ => u64::from(unlock.gate.wait_minutes) * 60,
        };
        return waiting(wait, total, unlock.minutes);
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
        return waiting(wait, total, 0);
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
        Some((round, rounds)) if phase.resting => format!("Break, round {round} of {rounds}"),
        Some((round, rounds)) => format!("Work, round {round} of {rounds}"),
        None => "Focusing".to_owned(),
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

/// When a blocked app is free, in words.
pub fn free_words(free_at: Option<i64>) -> String {
    free_at
        .and_then(|at| DateTime::from_timestamp(at, 0))
        .map_or_else(
            || "until the session is stopped".to_owned(),
            |at| format!("free at {}", at.with_timezone(&Local).format("%H:%M")),
        )
}

pub fn view(state: State) -> Model {
    let platform = state.platform;
    let keys = if platform == Platform::Phone {
        state.keys
    } else {
        BTreeSet::new()
    };
    let clock = Clock {
        now: Local::now(),
        counted: state.now,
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
                icon: None,
                device: Some(o.device),
            })
    }));
    apps.sort_by_cached_key(|a| a.name.to_lowercase());

    let mut locks = Vec::new();
    let mut open = Vec::new();
    let mut next = Vec::new();
    for seen in &state.profiles {
        let (profile, status) = (&seen.profile, &seen.status);
        if let Some(opened) = status.open {
            let left = match opened {
                Opened::Until(at) => {
                    let left = u64::try_from(at - state.now).unwrap_or(0);
                    Some((left, part(left, u64::from(profile.unlock.minutes) * 60)))
                }
                Opened::UntilNextLock => None,
            };
            open.push(Unlocked {
                left,
                profile: profile.id.clone(),
                name: profile.name.clone(),
                until: match opened {
                    Opened::Until(at) => Some(clock.hour(at)),
                    Opened::UntilNextLock => None,
                },
            });
        }
        let Some(end) = status.locked_until else {
            if let Some(start) = status.next_start {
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
        locks.push(Lock {
            profile: profile.id.clone(),
            name: profile.name.clone(),
            apps: apps
                .iter()
                .filter(|a| held.iter().any(|g| g.apps.iter().any(|x| a.is(x))))
                .map(|a| AppFace {
                    name: a.label().into(),
                    icon: a.icon.clone(),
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
            })
            .collect(),
        code: state.code,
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
