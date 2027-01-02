//! The phone as the desk sees it (S-AND-001, S-AND-002): the app in front is its only
//! window, and closing it means leaving it.

use std::collections::BTreeSet;
use std::mem;

#[cfg(debug_assertions)]
use afe_lock_core::{App, Group, Profile, Rule, Unlock};
use afe_lock_core::{Config, Method, Platform, Target, Tick, tr};
use afe_lock_desktop::{
    Blocked, Countdown, Entry, Process, Request, Response, Scope, Service, System, Window, config,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What Android reports.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Seen {
    /// The package of the screen in front.
    pub front: Option<String>,
    pub screen_off: bool,
    /// The accessibility permission is on.
    pub seeing: bool,
    /// The packages of the windows that do not fill the screen: floating or in split view.
    #[serde(default)]
    pub windowed: Vec<String>,
}

/// What Android has to do.
#[derive(Debug, Default, Serialize)]
pub struct Orders {
    /// The package to leave.
    pub leave: Option<String>,
    /// What the block screen says about it.
    pub blocked: Option<Blocked>,
    /// The warning to draw over the app in front, unless the user closed it.
    pub countdown: Option<Warned>,
    /// The names of the apps blocked now.
    pub locked: Vec<String>,
    /// The names of the profiles holding them, for the notification.
    pub profiles: Vec<String>,
    /// The next set hours about to start, for the notification.
    pub soon: Option<Soon>,
    /// The blocked apps to cover where their window is.
    pub cover: Vec<Cover>,
    /// When the last of them is free, UTC seconds; `None` when only stopping ends it.
    pub free_at: Option<i64>,
    /// The Focus running, by name.
    pub focus: Option<String>,
    /// When a profile unlocked for a while locks again, UTC seconds.
    pub open_until: Option<i64>,
}

/// Profiles about to lock, by name, and when, UTC seconds.
#[derive(Debug, Serialize)]
pub struct Soon {
    pub name: String,
    pub at: i64,
}

/// A blocked app in a window of its own.
#[derive(Debug, Serialize)]
pub struct Cover {
    pub app: String,
    pub words: String,
}

/// The countdown as Android draws it.
#[derive(Debug, Serialize)]
pub struct Warned {
    pub name: String,
    pub seconds: u64,
    /// The guard's, angrier as the time runs out.
    pub face: &'static str,
}

#[derive(Default)]
pub struct Phone {
    /// What it is called, and its maker and model: paired devices show them.
    pub name: String,
    pub about: (String, String),
    apps: Vec<Entry>,
    /// The dialer, home screen, Settings, keyboards and afe-lock: never seen, so never
    /// touched.
    protected: BTreeSet<String>,
    seen: Seen,
    leave: bool,
}

impl Phone {
    /// `apps` are those with an icon in the launcher.
    pub fn new(apps: Vec<Entry>, protected: BTreeSet<String>) -> Phone {
        Phone {
            apps,
            protected,
            ..Phone::default()
        }
    }

    /// Apps were installed or removed, or a default app changed.
    pub fn set_apps(&mut self, apps: Vec<Entry>, protected: BTreeSet<String>) {
        self.apps = apps;
        self.protected = protected;
    }
}

impl System for Phone {
    fn name(&self) -> String {
        if self.name.is_empty() {
            tr!("service.phone").into()
        } else {
            self.name.clone()
        }
    }
    fn about(&self) -> (String, String) {
        self.about.clone()
    }
    fn entries(&mut self) -> Vec<Entry> {
        self.apps.clone()
    }

    fn windows(&mut self) -> Option<Vec<Window>> {
        let front = self.seen.front.iter().filter(|front| {
            !self.protected.contains(*front) && self.apps.iter().any(|a| &a.id == *front)
        });
        let windows = front.map(|front| Window {
            id: 1,
            // No process to end: Android lets no app end another.
            pid: 0,
            class: front.clone(),
            focused: true,
            scope: None,
        });
        self.seen.seeing.then(|| windows.collect())
    }

    fn background(&mut self) -> Vec<Scope> {
        Vec::new()
    }

    fn processes(&mut self) -> Vec<Process> {
        Vec::new()
    }

    fn screen_locked(&mut self) -> bool {
        self.seen.screen_off
    }

    fn own_pid(&self) -> u32 {
        0
    }

    fn close(&mut self, _: u32) {
        self.leave = true;
    }

    /// Android lets no app fold another away: it is left too.
    fn minimise(&mut self, _: u32) {
        self.leave = true;
    }

    fn pin_top_right(&mut self, _: u32) {}

    fn activate(&mut self, _: u32) {}

    fn end(&mut self, _: u32, _: bool) {}

    fn config(&self) -> Config {
        let mut config = config("phone");
        config.platform = Platform::Phone;
        config.protected.extend(self.protected.iter().cloned());
        config
    }

    fn off_message(&self) -> String {
        tr!("error.phone_off").into()
    }
}

/// Why an object could not be read.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    CameraRefused,
    NoNfc,
    NfcOff,
}

/// What reading an object gave.
pub enum Read {
    /// The barcode's value, or the tag's serial number.
    Code(String),
    Trouble(Trouble),
}

/// The words and the guard's face of the app's one notification: profiles about to lock
/// first, by name and hour, then a running Focus, then the profiles that lock, then one
/// unlocked until `open`, and else that all is free.
pub fn notice(
    profiles: &[String],
    soon: Option<(&str, &str)>,
    free: &str,
    focus: Option<&str>,
    open: Option<&str>,
) -> Value {
    let free = || {
        let mut letters = free.chars();
        letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect::<String>())
            .unwrap_or_default()
    };
    // A phone's title has room for about two.
    let names = match profiles {
        [first, second, rest @ ..] if !rest.is_empty() => {
            format!("{first}, {second} +{}", rest.len())
        }
        _ => profiles.join(", "),
    };
    let (face, title, text) = if let Some((name, hour)) = soon {
        let text = if profiles.is_empty() {
            tr!("phone.on").to_owned()
        } else {
            tr!("phone.locked", names = names)
        };
        (
            "open",
            tr!("phone.locks_at", name = name, hour = hour),
            text,
        )
    } else if let Some(name) = focus {
        let text = if profiles.is_empty() {
            free()
        } else {
            tr!("phone.locked", names = names)
        };
        ("focused", tr!("phone.focus", name = name), text)
    } else if !profiles.is_empty() {
        ("locked", tr!("phone.locked", names = names), free())
    } else if let Some(hour) = open {
        (
            "open",
            tr!("phone.unlocked_until", hour = hour),
            tr!("phone.locks_again").to_owned(),
        )
    } else {
        (
            "happy",
            tr!("phone.on").to_owned(),
            tr!("phone.nothing_locked").to_owned(),
        )
    };
    json!({ "face": face, "title": title, "text": text, "channel": tr!("phone.channel") })
}

/// An object was read: without a target it is registered, with one it unlocks. What there
/// is to say about it.
pub fn take_key(
    service: &mut Service<Phone>,
    method: Method,
    target: Option<Target>,
    read: Read,
) -> Option<String> {
    let code = match read {
        Read::Code(code) => code,
        Read::Trouble(trouble) => {
            return Some(
                afe_lock_core::words::tr(match trouble {
                    Trouble::CameraRefused => "error.camera_barcode",
                    Trouble::NoNfc => "error.no_nfc",
                    Trouble::NfcOff => "error.nfc_off",
                })
                .into(),
            );
        }
    };
    let request = match target {
        Some(target) => Request::ReadKey {
            target,
            method,
            code,
        },
        None => Request::RegisterKey { method, code },
    };
    match service.handle(request) {
        Ok(Response::Done(said)) => said,
        Ok(Response::State(_)) => None,
        Err(refusal) => Some(refusal),
    }
}

/// Debug builds only: locks `app` for an hour in a profile of its own, or with none ends
/// that lock.
#[cfg(debug_assertions)]
pub fn dev(service: &mut Service<Phone>, app: Option<String>) -> Result<(), String> {
    service.dev_unlock("dev");
    let Some(id) = app else { return Ok(()) };
    let group = Group {
        id: "dev".into(),
        name: "Dev".into(),
        apps: [App {
            platform: Platform::Phone,
            id,
        }]
        .into(),
        ..Group::default()
    };
    let rule = Rule {
        warning_minutes: 0,
        ..Rule::default()
    };
    let profile = Profile {
        id: "dev".into(),
        name: "Dev".into(),
        groups: [("dev".into(), rule)].into(),
        // So its block screen has the Unlock button.
        unlock: Unlock {
            emergency: true,
            ..Unlock::default()
        },
        ..Profile::default()
    };
    let lock = Request::LockNow {
        profile: "dev".into(),
        minutes: 60,
    };
    for request in [
        Request::SaveGroup(group),
        Request::SaveProfile(profile),
        lock,
    ] {
        service.handle(request)?;
    }
    Ok(())
}

/// One look: once a second, and each time another screen comes to the front.
pub fn look(service: &mut Service<Phone>, seen: Seen, tick: Tick) -> Orders {
    service.system_mut().seen = seen;
    let report = service.tick(tick);
    let phone = service.system_mut();
    let leave = mem::take(&mut phone.leave)
        .then(|| phone.seen.front.clone())
        .flatten();
    let (ids, free_at) = service.blocked_now(Platform::Phone);
    let profiles = service
        .holding(&ids)
        .into_iter()
        .map(str::to_owned)
        .collect();
    let ids: Vec<String> = ids.into_iter().map(str::to_owned).collect();
    let coming = service.locking_soon();
    let soon = coming.iter().map(|&(_, at)| at).min().map(|first| Soon {
        name: coming
            .iter()
            .filter(|&&(_, at)| at == first)
            .map(|&(name, _)| name)
            .collect::<Vec<_>>()
            .join(", "),
        at: first,
    });
    let phone = service.system_mut();
    // The app in use is warned first: covered when that ends.
    let warned = phone
        .seen
        .front
        .as_ref()
        .filter(|_| !report.countdowns.is_empty());
    let blocked = || phone.apps.iter().filter(|app| ids.contains(&app.id));
    let locked = blocked().map(|app| app.name.clone()).collect();
    let cover = blocked()
        .filter(|app| phone.seen.windowed.contains(&app.id) && warned != Some(&app.id))
        .map(|app| Cover {
            app: app.id.clone(),
            words: format!(
                "{}\n{}",
                tr!("lock.is_locked", app = app.name),
                tr!("phone.tap_to_close")
            ),
        })
        .collect();
    Orders {
        locked,
        profiles,
        soon,
        cover,
        free_at,
        focus: service.focus().map(str::to_owned),
        open_until: service.open_until(),
        blocked: leave.as_deref().and_then(|app| service.blocked(app)),
        leave,
        countdown: report
            .countdowns
            .into_iter()
            .min_by_key(|countdown| countdown.seconds)
            .filter(|_| report.show_warning)
            .map(|Countdown { name, seconds }| Warned {
                face: match seconds {
                    31.. => "suspicious",
                    11.. => "glare",
                    _ => "red",
                },
                name,
                seconds,
            }),
    }
}
