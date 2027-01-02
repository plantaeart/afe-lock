//! What runs in the background: the desk, what is kept on disk, and the requests of a
//! window (S-DESK-003, S-DESK-004).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use afe_lock_core::tr;
use afe_lock_core::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::apps::{Entry, of_kind};
use crate::desk::{APP_WINDOW, Blocked, Corner, Desk, DeskError, Report, System};
use crate::icons;
use crate::known::{self, KnownApp};
use crate::name::class;
use crate::peers::{Device, Pairing, Shelf, Syncing};
use crate::store::{Store, Trouble};

/// What the service answers once a profile is saved.
pub const PROFILE_SAVED: &str = "Profile saved";

/// The settings of a device that go into a backup: its colours and clock.
const BACKED_UP: [&str; 4] = ["palette", "mode", "hours", "language"];

/// Speaks the language the settings choose.
fn speak(settings: &BTreeMap<String, String>) {
    let chosen = settings.get("language").map_or("", String::as_str);
    words::speak(Language::from_code(chosen));
}

/// What a window asks. New items come with their id.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Request {
    State,
    LockNow {
        profile: Id,
        minutes: u32,
    },
    /// Starts a wait.
    Ask {
        target: Target,
        emergency: bool,
    },
    /// Ends a wait: a profile becomes unlockable, a Focus stops.
    Confirm {
        target: Target,
    },
    /// Gives a wait up: the lock stays.
    Withdraw {
        target: Target,
    },
    /// Opens an unlockable profile.
    Open {
        profile: Id,
        choice: Choice,
    },
    /// Locks an unlockable or opened profile again.
    Relock(Id),
    /// What a paired device is called here.
    Rename {
        id: String,
        name: String,
    },
    SaveGroup(Group),
    DeleteGroup(Id),
    SaveProfile(Profile),
    DeleteProfile(Id),
    Start(Session),
    Stop(Id),
    Save(Session),
    Forget(Id),
    /// A choice of the window: colours, mode, how apps are listed.
    Set {
        name: String,
        value: String,
    },
    Export,
    Import(String),
    /// Takes the object just read as the one of its method.
    RegisterKey {
        method: Method,
        code: String,
    },
    RemoveKey(Method),
    /// Shows a code for a phone to pair with.
    Pair,
    CancelPair,
    /// Pairs with the computer whose code this is.
    Join(String),
    Unpair(String),
    /// An object was read to unlock: [`Request::Confirm`] then says until when.
    ReadKey {
        target: Target,
        method: Method,
        code: String,
    },
}

/// What is done, with something to say about it or the backup asked for.
#[derive(Debug, Serialize, Deserialize)]
pub enum Response {
    Done(Option<String>),
    State(Box<State>),
}

/// An answer, or why it is refused.
pub type Answer = Result<Response, String>;

/// The way from a window to the service; `None` when no service answers.
pub trait Link: 'static {
    fn call(&mut self, request: &Request) -> Option<Answer>;
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SeenApp {
    pub id: String,
    pub name: String,
    pub icon: Option<PathBuf>,
    pub open: bool,
    pub kind: Option<AppKind>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SeenProfile {
    pub profile: Profile,
    pub status: Status,
    pub wait: Option<Wait>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SeenSession {
    pub session: Session,
    pub phase: Phase,
    pub wait: Option<Wait>,
}

/// An app of a paired device.
#[derive(Debug, Serialize, Deserialize)]
pub struct OtherApp {
    pub platform: Platform,
    /// The name of its device.
    pub device: String,
    pub id: String,
    pub name: String,
    pub icon: Option<PathBuf>,
    /// Its icon is on its way.
    pub coming: bool,
    pub kind: Option<AppKind>,
}

/// Everything a window draws. Times are UTC seconds.
#[derive(Debug, Serialize, Deserialize)]
pub struct State {
    /// The time as the service counts it.
    pub now: i64,
    /// The kind of device the service runs on.
    pub platform: Platform,
    pub apps: Vec<SeenApp>,
    pub groups: Vec<Group>,
    pub profiles: Vec<SeenProfile>,
    /// Groups a running lock holds.
    pub held: BTreeSet<Id>,
    pub daily: Vec<DailyTime>,
    pub saved: Vec<Session>,
    pub running: Vec<SeenSession>,
    pub settings: BTreeMap<String, String>,
    /// The methods whose object is registered.
    pub keys: BTreeSet<Method>,
    /// What the user has to know, as sentences.
    pub problems: Vec<String>,
    /// The paired devices, and the apps each has.
    pub devices: Vec<Device>,
    pub others: Vec<OtherApp>,
    /// The icons still on their way from the paired device.
    pub sync: Option<Syncing>,
    /// The apps a backup named, for those no device here has.
    pub known: Vec<KnownApp>,
    /// What removing the paired device would take away.
    pub unpairing: Vec<String>,
    /// The code on show for a phone to scan.
    pub code: Option<String>,
}

pub struct Service<S: System> {
    desk: Desk<S>,
    store: Store,
    /// The time of the last look.
    last: Tick,
    pub(crate) shelf: Shelf,
    pub(crate) pairing: Pairing,
    /// What could not be read at start.
    damaged: Option<Trouble>,
    /// Why the last save failed.
    unsaved: Option<String>,
    extension_off: bool,
    read: Option<ReadKey>,
}

/// A right object just read, waiting to be told until when it unlocks.
struct ReadKey {
    target: Target,
    method: Method,
    code: String,
    /// The `mono` of the reading.
    at: u64,
}

fn files(paths: &[PathBuf]) -> String {
    let paths: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    paths.join(", ")
}

/// Said when shown, so that it follows the language.
fn damaged_words(trouble: &Trouble) -> String {
    match trouble {
        Trouble::UsedCopy(kept) => tr!("error.damaged_copy", files = files(kept)),
        Trouble::StartedEmpty(kept) => tr!("error.damaged_empty", files = files(kept)),
    }
}

impl<S: System> Service<S> {
    /// Restores what `folder` holds before anything is acted on.
    pub fn open(folder: &Path, system: S, tick: Tick) -> Service<S> {
        let (store, core, damaged) = Store::open(folder, system.config(), tick);
        speak(&store.settings);
        // Unreadable pairing data: the devices are paired again.
        let shelf = serde_json::from_str(&store.sync).unwrap_or_default();
        Service {
            desk: Desk::new(core, system),
            shelf,
            pairing: Pairing::default(),
            store,
            last: tick,
            damaged,
            unsaved: None,
            extension_off: false,
            read: None,
        }
    }

    pub fn system_mut(&mut self) -> &mut S {
        self.desk.system_mut()
    }

    /// Brings the app's window forward; `false` when none is open.
    pub fn show_window(&mut self) -> bool {
        let system = self.desk.system_mut();
        let open = system.windows().into_iter().flatten();
        let Some(window) = open.into_iter().find(|w| w.class == class(APP_WINDOW)) else {
            return false;
        };
        system.activate(window.id);
        true
    }

    /// The apps of this device blocked now, and when the last of them is free.
    pub fn blocked_now(&self, platform: Platform) -> (BTreeSet<&str>, Option<i64>) {
        self.core().blocked_now(platform)
    }

    /// The names of the profiles that hold any of these apps now.
    pub fn holding(&self, apps: &BTreeSet<&str>) -> BTreeSet<&str> {
        self.core().holding(apps)
    }

    /// The profiles about to lock at their set hours, with when, UTC seconds.
    pub fn locking_soon(&self) -> Vec<(&str, i64)> {
        self.core().locking_soon()
    }

    pub(crate) fn core(&self) -> &Core {
        self.desk.core()
    }

    /// The Focus running here, by name.
    pub fn focus(&self) -> Option<&str> {
        self.core()
            .running_sessions()
            .next()
            .map(|s| s.name.as_str())
    }

    /// When the first profile unlocked for a while locks again, UTC seconds.
    pub fn open_until(&self) -> Option<i64> {
        let core = self.core();
        core.profiles()
            .filter_map(|profile| match core.status(&profile.id)?.open? {
                Opened::Until(until) => Some(until),
                Opened::Off => None,
            })
            .min()
    }

    /// Debug builds only: ends the lock-now of a profile.
    #[cfg(debug_assertions)]
    pub fn dev_unlock(&mut self, profile: &str) {
        self.core_mut().dev_unlock(profile);
    }

    pub(crate) fn core_mut(&mut self) -> &mut Core {
        self.desk.core_mut()
    }

    pub(crate) fn mono(&self) -> u64 {
        self.last.mono
    }

    pub(crate) fn platform(&self) -> Platform {
        self.desk.system().config().platform
    }

    pub(crate) fn system_name(&self) -> String {
        self.desk.system().name()
    }

    /// The maker and model of this device.
    pub(crate) fn system_about(&self) -> (String, String) {
        self.desk.system().about()
    }

    pub(crate) fn folder(&self) -> &Path {
        self.store.folder()
    }

    /// The apps a paired device can put in its groups.
    pub(crate) fn listed_apps(&self) -> Vec<Entry> {
        self.desk.listed().map(|(entry, _)| entry).collect()
    }

    pub(crate) fn keep_shelf(&mut self) {
        // Plain data with string keys: serializing cannot fail.
        self.store.sync = serde_json::to_string(&self.shelf).unwrap_or_default();
        let saved = self.store.keep(self.desk.core(), self.last);
        self.remember(saved);
    }

    /// What the block screen says about this app; `None` while no lock holds it.
    pub fn blocked(&self, app: &str) -> Option<Blocked> {
        self.desk.blocked(app)
    }

    pub fn settings(&self) -> &BTreeMap<String, String> {
        &self.store.settings
    }

    pub(crate) fn set_setting(&mut self, name: &str, value: String) {
        self.store.settings.insert(name.into(), value);
    }

    pub fn dismiss_warning(&mut self) {
        self.desk.dismiss_warning();
    }

    pub fn corner_warning(&mut self) -> bool {
        self.desk.corner_warning()
    }

    /// Where a warning that places itself goes.
    pub fn warning_corner(&mut self) -> Option<Corner> {
        self.desk.system_mut().corner()
    }

    /// Once a second: looks, acts and saves.
    pub fn tick(&mut self, tick: Tick) -> Report {
        self.last = tick;
        self.age_pairing();
        let report = self.desk.tick(tick);
        self.extension_off = report.extension_off;
        let saved = self.store.tick(self.desk.core(), tick);
        self.remember(saved);
        report
    }

    fn remember(&mut self, saved: Result<(), crate::store::StoreError>) {
        match saved {
            Ok(()) => self.unsaved = None,
            Err(error) => self.unsaved = Some(error.to_string()),
        }
    }

    pub fn handle(&mut self, request: Request) -> Answer {
        let said = |text: &str| Some(text.to_owned());
        let core = |refusal: Refusal| refusal.to_string();
        let off = self.desk.system().off_message();
        let desk = |error: DeskError| match error {
            DeskError::ExtensionOff => off.clone(),
            DeskError::Refused(refusal) => refusal.to_string(),
        };
        let done = match request {
            Request::State => return Ok(Response::State(Box::new(self.state()))),
            Request::Export => return Ok(Response::Done(Some(self.export()))),
            Request::LockNow { profile, minutes } => {
                // The window has asked about a long lock already.
                self.desk.lock_now(&profile, minutes, true).map_err(desk)?;
                said(tr!("service.locked"))
            }
            Request::Ask { target, emergency } => {
                let asked = self.desk.core_mut().request(&target, emergency);
                asked.map_err(core)?;
                None
            }
            Request::Confirm { target } => {
                match self.read_for(&target) {
                    Some((method, code, _)) => {
                        let done = self.desk.core_mut().present(&target, method, &code);
                        done.map_err(core)?;
                        self.read = None;
                    }
                    None => self.desk.core_mut().confirm(&target).map_err(core)?,
                }
                match target {
                    Target::Session(_) => said(tr!("service.stopped")),
                    Target::Profile(_) => None,
                }
            }
            Request::Withdraw { target } => {
                self.desk.core_mut().withdraw(&target);
                None
            }
            Request::Open { profile, choice } => {
                let opened = self.desk.core_mut().open(&profile, choice);
                opened.map_err(core)?;
                said(tr!("service.unlocked"))
            }
            Request::Relock(profile) => {
                self.desk.core_mut().relock(&profile).map_err(core)?;
                said(tr!("service.locked_again"))
            }
            Request::Rename { id, name } => {
                self.rename(&id, &name);
                // Saved there, with the pairing data.
                return Ok(Response::Done(said(tr!("service.renamed"))));
            }
            Request::SaveGroup(group) => {
                if group.name.is_empty() {
                    return Err(tr!("error.name_group").into());
                }
                self.desk.core_mut().save_group(group).map_err(core)?;
                said(tr!("service.group_saved"))
            }
            Request::DeleteGroup(id) => {
                let users: Vec<&str> = self
                    .desk
                    .core()
                    .profiles()
                    .filter(|p| p.groups.contains_key(&id))
                    .map(|p| p.name.as_str())
                    .collect();
                if !users.is_empty() {
                    return Err(tr!("error.used_by", names = users.join(", ")));
                }
                self.desk.core_mut().delete_group(&id).map_err(core)?;
                said(tr!("service.group_deleted"))
            }
            Request::SaveProfile(profile) => {
                self.desk.save_profile(profile).map_err(desk)?;
                said(PROFILE_SAVED)
            }
            Request::DeleteProfile(id) => {
                self.desk.core_mut().delete_profile(&id).map_err(core)?;
                said(tr!("service.profile_deleted"))
            }
            Request::Start(session) => {
                self.desk.start_session(session, true).map_err(desk)?;
                said(tr!("service.focus_started"))
            }
            Request::Stop(id) => {
                self.desk.core_mut().stop_session(&id).map_err(core)?;
                said(tr!("service.stopped"))
            }
            Request::Save(session) => {
                self.desk.core_mut().save_session(session).map_err(core)?;
                said(tr!("service.focus_saved"))
            }
            Request::Forget(id) => {
                self.desk.core_mut().delete_session(&id).map_err(core)?;
                said(tr!("service.focus_deleted"))
            }
            Request::Set { name, value } => {
                self.store.settings.insert(name.clone(), value);
                // First: what is said is in the language just chosen.
                speak(&self.store.settings);
                match name.as_str() {
                    "language" => said(tr!("service.language")),
                    "hours" => said(tr!("service.hours")),
                    "palette" | "mode" => said(tr!("service.look")),
                    // The page shows the rest, such as the view of the apps.
                    _ => None,
                }
            }
            Request::Import(backup) => {
                self.desk.core_mut().import(&backup).map_err(core)?;
                self.restore_extras(&backup);
                said(tr!("service.backup_imported"))
            }
            Request::RegisterKey { method, code } => {
                let done = self.desk.core_mut().register_key(method, &code);
                done.map_err(core)?;
                said(tr!("service.registered"))
            }
            Request::RemoveKey(method) => {
                self.desk.core_mut().remove_key(method).map_err(core)?;
                said(tr!("service.key_removed"))
            }
            Request::Pair => {
                self.show_code()?;
                // The first time, the network is started for it.
                self.code()
                    .map_or(said(tr!("service.making_code")), |_| None)
            }
            Request::CancelPair => {
                self.hide_code();
                None
            }
            Request::Join(code) => {
                self.join(&code)?;
                said(tr!("service.pairing"))
            }
            Request::Unpair(id) => {
                self.unpair(&id);
                // Saved there, with the pairing data.
                return Ok(Response::Done(said(tr!("service.unpaired"))));
            }
            Request::ReadKey {
                target,
                method,
                code,
            } => {
                let checked = self.desk.core().check_key(&target, method, &code);
                checked.map_err(core)?;
                self.read = Some(ReadKey {
                    target,
                    method,
                    code,
                    at: self.last.mono,
                });
                None
            }
        };
        // On disk before the window is told it is done.
        let saved = self.store.keep(self.desk.core(), self.last);
        self.remember(saved);
        Ok(Response::Done(match self.unsaved {
            Some(_) => said(tr!("service.not_saved_yet")),
            None => done,
        }))
    }

    /// The backup of the core, with this device's colours and clock and the names and
    /// icons of the apps in groups beside it.
    fn export(&self) -> String {
        let mut backup = self.desk.core().export();
        let settings: BTreeMap<&str, &String> = BACKED_UP
            .iter()
            .filter_map(|&name| Some((name, self.store.settings.get(name)?)))
            .collect();
        let extras = json!({ "settings": settings, "apps": self.named_apps() }).to_string();
        // Added as the last fields of the object.
        if backup.pop() == Some('}') {
            backup.push(',');
            backup.push_str(&extras[1..]);
        }
        backup
    }

    /// What a backup says beside the core's data.
    fn restore_extras(&mut self, backup: &str) {
        let Ok(backup) = serde_json::from_str::<Value>(backup) else {
            return;
        };
        for name in BACKED_UP {
            if let Some(value) = backup["settings"][name].as_str() {
                self.store.settings.insert(name.into(), value.into());
            }
        }
        speak(&self.store.settings);
        self.keep_named(&backup["apps"]);
    }

    pub(crate) fn others(&self) -> Vec<OtherApp> {
        let folder = self.peer_icons();
        let names = self.devices();
        self.peers()
            .zip(names)
            .flat_map(|(peer, device)| {
                let folder = &folder;
                let arriving = self.arriving(&peer.device.id);
                peer.apps.iter().map(move |app| {
                    let icon = app.icon.as_ref().and_then(|d| icons::kept(folder, d));
                    OtherApp {
                        platform: device.platform,
                        device: device.name.clone(),
                        id: app.id.clone(),
                        name: app.name.clone(),
                        coming: arriving && app.icon.is_some() && icon.is_none(),
                        icon,
                        kind: app.kind,
                    }
                })
            })
            .collect()
    }

    /// The object read for this target, and how long it can still be confirmed.
    fn read_for(&self, target: &Target) -> Option<(Method, String, u64)> {
        let read = self.read.as_ref().filter(|r| &r.target == target)?;
        let left = CONFIRM_SECONDS.checked_sub(self.last.mono.saturating_sub(read.at))?;
        Some((read.method, read.code.clone(), left))
    }

    fn state(&self) -> State {
        let core = self.desk.core();
        let extension_off = self.extension_off.then(|| self.desk.system().off_message());
        State {
            now: core.now(),
            platform: self.desk.system().config().platform,
            apps: self
                .desk
                .listed()
                .map(|(entry, open)| SeenApp {
                    kind: of_kind(&entry),
                    id: entry.id,
                    name: entry.name,
                    icon: entry.icon,
                    open,
                })
                .collect(),
            groups: core.groups().cloned().collect(),
            profiles: core
                .profiles()
                .filter_map(|profile| {
                    let target = Target::Profile(profile.id.clone());
                    let read = self
                        .read_for(&target)
                        .map(|(.., left)| Wait::Ready { left: Some(left) });
                    Some(SeenProfile {
                        status: core.status(&profile.id)?,
                        wait: read.or_else(|| core.wait(&target)),
                        profile: profile.clone(),
                    })
                })
                .collect(),
            held: core
                .groups()
                .filter(|g| core.is_held(&g.id))
                .map(|g| g.id.clone())
                .collect(),
            daily: core.daily(),
            saved: core.saved_sessions().cloned().collect(),
            running: core
                .running_sessions()
                .filter_map(|session| {
                    Some(SeenSession {
                        phase: core.phase(&session.id)?,
                        wait: core.wait(&Target::Session(session.id.clone())),
                        session: session.clone(),
                    })
                })
                .collect(),
            // What a backup named goes out as `known`, not among the window's choices.
            settings: self
                .store
                .settings
                .iter()
                .filter(|(name, _)| *name != known::SETTING)
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            keys: core.keys(),
            problems: self
                .damaged
                .iter()
                .map(damaged_words)
                .chain(
                    self.unsaved
                        .iter()
                        .map(|error| tr!("error.unsaved", error = error)),
                )
                .chain(extension_off)
                .chain(self.pairing.trouble.clone())
                .collect(),
            devices: self.devices(),
            others: self.others(),
            sync: self.syncing(),
            known: self.known(),
            unpairing: self.unpairing(),
            code: self.code(),
        }
    }
}
