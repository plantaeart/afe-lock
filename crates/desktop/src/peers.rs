//! Paired devices: the code that pairs them, and what they tell each other (S-SYNC). No
//! network here: [`crate::net`] only carries these messages.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use afe_lock_core::{AppKind, Bundle, Platform};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::apps::of_kind;
use crate::desk::System;
use crate::icons::{self, Icon};
use crate::service::Service;

/// What a code starts with.
const PREFIX: &str = "afelock1:";
/// How long a code can be used.
const CODE_SECONDS: u64 = 5 * 60;
/// How long a phone tries to reach the computer whose code it scanned.
const JOIN_SECONDS: u64 = 30;
/// The longest name a paired device can be given here.
const NAME: usize = 40;

/// Without a message for this long, a peer has gone quiet.
const QUIET: u64 = 30;
/// How long a finished download is still told of, for the screens to see it.
const DONE: u64 = 7;

/// The icons of a paired device on their way to this one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Syncing {
    /// The name of the device they come from.
    pub device: String,
    pub got: usize,
    pub total: usize,
    /// It has gone quiet: nothing is arriving.
    pub waiting: bool,
}

/// An app of a paired device.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PeerApp {
    pub id: String,
    pub name: String,
    /// The digest of its icon.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub kind: Option<AppKind>,
}

/// A paired device, as the screens list it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// Its public key.
    pub id: String,
    pub name: String,
    pub platform: Platform,
    #[serde(default)]
    pub brand: String,
    #[serde(default)]
    pub model: String,
    /// The version of afe-lock it runs.
    #[serde(default)]
    pub version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Peer {
    pub device: Device,
    pub apps: Vec<PeerApp>,
    /// Where to call it: set on the side that joined, which is the one that calls.
    addr: Option<Value>,
    /// The digest of what was last taken from it in full.
    held: String,
    /// Removed here: it is told so at the next call.
    leaving: bool,
    /// Nothing was taken from it yet: the first exchange removes nothing.
    #[serde(default)]
    fresh: bool,
    /// What it is called here, when the user has said.
    #[serde(default)]
    alias: Option<String>,
}

/// What is kept: never part of a backup, nor shown to a window.
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Shelf {
    /// This device's secret key, and the public key that is its id.
    secret: String,
    id: String,
    pub peers: Vec<Peer>,
}

struct Joining {
    id: String,
    addr: Value,
    secret: String,
    since: u64,
}

/// What is under way, lost with the program.
#[derive(Default)]
pub(crate) struct Pairing {
    /// Where this device is reached, once the network says.
    address: Option<Value>,
    /// The secret of the code shown, and until when it can be used (mono).
    code: Option<(String, u64)>,
    joining: Option<Joining>,
    /// What each peer says it holds of this device.
    theirs: BTreeMap<String, String>,
    /// The icons each peer asked for, to go with the next message.
    wanted: BTreeMap<String, Vec<String>>,
    /// The peers whose last message brought something new: more icons are to come.
    coming: BTreeSet<String>,
    /// When each peer was last heard (mono).
    heard: BTreeMap<String, u64>,
    /// The peer whose last missing icon just came, and when (mono).
    done: Option<(String, u64)>,
    /// The digest of each icon file of this device, as of when it was read.
    digests: BTreeMap<PathBuf, (SystemTime, Option<String>)>,
    pub trouble: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Code {
    id: String,
    addr: Value,
    secret: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Content {
    bundle: Bundle,
    apps: Vec<PeerApp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Refused {
    Code,
    Unpaired,
    /// Paired with another one already.
    Taken,
}

/// What one device says to another, in either direction.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    /// To pair: the secret of the code.
    secret: Option<String>,
    name: String,
    platform: Platform,
    #[serde(default)]
    brand: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    version: String,
    /// The icons of the other's apps that are not held yet.
    #[serde(default)]
    want: Vec<String>,
    #[serde(default)]
    icons: Vec<Icon>,
    /// Where the answering device is reached now.
    #[serde(default)]
    addr: Option<Value>,
    /// The digest of what was last taken from the other.
    held: String,
    /// The digest of what this side has now.
    digest: String,
    /// Left out when the other holds it already.
    content: Option<Content>,
    /// The sender has removed the receiver.
    bye: bool,
    refused: Option<Refused>,
}

impl Message {
    /// Whether it carries anything of the sender's setup.
    pub fn carries(&self) -> bool {
        self.content.is_some()
    }

    pub fn refused(&self) -> bool {
        self.refused.is_some()
    }

    pub fn carries_icons(&self) -> bool {
        !self.icons.is_empty()
    }
}

/// A device to call.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub peer: String,
    pub addr: Value,
}

fn secret() -> Option<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

impl<S: System> Service<S> {
    /// The secret key the network is to use, once it has made one.
    pub fn secret_key(&self) -> Option<String> {
        (!self.shelf.secret.is_empty()).then(|| self.shelf.secret.clone())
    }

    pub fn set_identity(&mut self, secret: String, id: String) {
        self.shelf.secret = secret;
        self.shelf.id = id;
        self.keep_shelf();
    }

    pub fn set_address(&mut self, address: Value) {
        self.pairing.address = Some(address);
    }

    /// Whether there is anyone to reach: a device paired, or one being paired.
    pub fn wants_network(&self) -> bool {
        !self.shelf.peers.is_empty()
            || self.pairing.code.is_some()
            || self.pairing.joining.is_some()
    }

    /// The code on show, as the QR holds it; `None` until the network says where this
    /// device is.
    pub(crate) fn code(&self) -> Option<String> {
        let (secret, _) = self.pairing.code.as_ref()?;
        let code = Code {
            id: Some(self.shelf.id.clone()).filter(|id| !id.is_empty())?,
            addr: self.pairing.address.clone()?,
            secret: secret.clone(),
        };
        Some(format!("{PREFIX}{}", serde_json::to_string(&code).ok()?))
    }

    /// Only one device is paired at a time (S-SYNC-001 R8): refuses another than `id`.
    fn alone(&self, id: Option<&str>) -> Result<(), String> {
        let other = self.peers().find(|p| Some(p.device.id.as_str()) != id);
        other.map_or(Ok(()), |peer| {
            let kind = match peer.device.platform {
                Platform::Phone => "phone",
                Platform::Desktop => "computer",
            };
            let name = peer.alias.as_ref().unwrap_or(&peer.device.name);
            Err(format!(
                "Remove {name} first: one {kind} is paired at a time"
            ))
        })
    }

    pub(crate) fn show_code(&mut self) -> Result<(), String> {
        self.alone(None)?;
        let secret = secret().ok_or("No code could be made")?;
        self.pairing.code = Some((secret, self.mono() + CODE_SECONDS));
        self.pairing.trouble = None;
        Ok(())
    }

    pub(crate) fn hide_code(&mut self) {
        self.pairing.code = None;
    }

    pub(crate) fn join(&mut self, code: &str) -> Result<(), String> {
        let code: Code = code
            .strip_prefix(PREFIX)
            .and_then(|code| serde_json::from_str(code).ok())
            .ok_or("This is not a code from AFE lock")?;
        if code.id == self.shelf.id {
            return Err("This is this device's own code".into());
        }
        self.alone(Some(&code.id))?;
        // Removed here and not told yet: it is paired anew instead.
        self.shelf
            .peers
            .retain(|p| !(p.leaving && p.device.id == code.id));
        self.pairing.trouble = None;
        self.pairing.joining = Some(Joining {
            id: code.id,
            addr: code.addr,
            secret: code.secret,
            since: self.mono(),
        });
        Ok(())
    }

    pub(crate) fn unpair(&mut self, id: &str) {
        self.lose(id);
        // The caller tells the other side; the one called refuses its next call.
        self.shelf.peers.retain_mut(|peer| {
            if peer.device.id != id {
                return true;
            }
            peer.leaving = peer.addr.is_some();
            peer.leaving
        });
        self.keep_shelf();
    }

    /// What goes with a device that is no longer paired: its apps and their icons
    /// (S-SYNC-001 R5). Nothing of it, if it was not paired.
    fn lose(&mut self, id: &str) {
        self.pairing.theirs.remove(id);
        self.pairing.wanted.remove(id);
        self.pairing.coming.remove(id);
        self.pairing.heard.remove(id);
        let Some(platform) = self
            .peers()
            .find(|p| p.device.id == id)
            .map(|p| p.device.platform)
        else {
            return;
        };
        if platform != self.platform() {
            self.core_mut().forget(platform);
        }
        let _ = fs::remove_dir_all(self.peer_icons());
    }

    pub(crate) fn rename(&mut self, id: &str, name: &str) {
        let name: String = name.trim().chars().take(NAME).collect();
        if let Some(peer) = self.shelf.peers.iter_mut().find(|p| p.device.id == id) {
            peer.alias = (!name.is_empty()).then_some(name);
            self.keep_shelf();
        }
    }

    pub(crate) fn devices(&self) -> Vec<Device> {
        self.peers()
            .map(|p| {
                let mut device = p.device.clone();
                if let Some(alias) = &p.alias {
                    device.name.clone_from(alias);
                }
                device
            })
            .collect()
    }

    /// What removing the paired device would take away from here.
    pub(crate) fn unpairing(&self) -> Vec<String> {
        let other = self
            .peers()
            .map(|p| p.device.platform)
            .find(|&p| p != self.platform());
        other.map_or_else(Vec::new, |platform| self.core().would_forget(platform))
    }

    pub(crate) fn peer_icons(&self) -> PathBuf {
        self.folder().join("peer-icons")
    }

    /// The digest of an icon file, read again only once it changes.
    fn digest_of(&mut self, path: &Path) -> Option<String> {
        let changed = fs::metadata(path).and_then(|m| m.modified()).ok()?;
        match self.pairing.digests.get(path) {
            Some((at, digest)) if *at == changed => digest.clone(),
            _ => {
                let digest = icons::digest(path);
                let known = (changed, digest.clone());
                self.pairing.digests.insert(path.into(), known);
                digest
            }
        }
    }

    /// This device's apps, as a paired one is told of them, and the file of each icon.
    fn own_apps(&mut self) -> (Vec<PeerApp>, BTreeMap<String, PathBuf>) {
        let mut files = BTreeMap::new();
        let listed = self.listed_apps();
        let apps = listed
            .into_iter()
            .map(|entry| {
                let kind = of_kind(&entry);
                let digest = entry.icon.and_then(|path| {
                    let digest = self.digest_of(&path)?;
                    files.insert(digest.clone(), path);
                    Some(digest)
                });
                PeerApp {
                    id: entry.id,
                    name: entry.name,
                    icon: digest,
                    kind,
                }
            })
            .collect();
        (apps, files)
    }

    /// The icons of a peer's apps that are still to come.
    fn missing(&self, from: &str) -> Vec<String> {
        let folder = self.peer_icons();
        let apps = self.peers().find(|p| p.device.id == from).into_iter();
        let mut missing: Vec<String> = apps
            .flat_map(|p| &p.apps)
            .filter_map(|app| app.icon.clone())
            .filter(|digest| icons::kept(&folder, digest).is_none())
            .collect();
        missing.sort();
        missing.dedup();
        missing
    }

    /// Whether the next call should not wait.
    pub fn hurry(&self) -> bool {
        self.pairing.joining.is_some()
            || !self.pairing.wanted.is_empty()
            || self.peers().any(|p| self.arriving(&p.device.id))
    }

    fn answering(&self, id: &str) -> bool {
        let heard = self.pairing.heard.get(id);
        heard.is_some_and(|&at| self.mono().saturating_sub(at) < QUIET)
    }

    /// Whether icons of this peer are on their way.
    pub(crate) fn arriving(&self, id: &str) -> bool {
        self.pairing.coming.contains(id) && self.answering(id)
    }

    fn expect_icons(&mut self, from: &str, more: bool) {
        if more {
            self.pairing.coming.insert(from.into());
        } else {
            self.pairing.coming.remove(from);
        }
    }

    /// How far the icons of a paired device are, while some are on their way or it has
    /// gone quiet before they all came, and for a moment once the last one has come.
    pub(crate) fn syncing(&self) -> Option<Syncing> {
        let of = |peer: &Peer, device: String, waiting: bool| {
            let missing = self.missing(&peer.device.id).len();
            let all: BTreeSet<&String> = peer.apps.iter().filter_map(|a| a.icon.as_ref()).collect();
            Syncing {
                device,
                got: all.len() - missing,
                total: all.len(),
                waiting,
            }
        };
        let peers = || self.peers().zip(self.devices());
        let going = peers().find_map(|(peer, device)| {
            let id = &peer.device.id;
            let waiting = !self.answering(id);
            if !waiting && !self.pairing.coming.contains(id) {
                return None;
            }
            Some(of(peer, device.name, waiting)).filter(|sync| sync.got < sync.total)
        });
        going.or_else(|| {
            let (done, at) = self.pairing.done.as_ref()?;
            let fresh = self.mono().saturating_sub(*at) < DONE;
            let (peer, device) = peers().find(|(p, _)| fresh && p.device.id == *done)?;
            Some(of(peer, device.name, false)).filter(|sync| sync.got == sync.total)
        })
    }

    pub(crate) fn peers(&self) -> impl Iterator<Item = &Peer> {
        self.shelf.peers.iter().filter(|p| !p.leaving)
    }

    /// Once a second: a code grows old, and a call is given up.
    pub(crate) fn age_pairing(&mut self) {
        let now = self.mono();
        if self.pairing.code.as_ref().is_some_and(|c| now >= c.1) {
            self.pairing.code = None;
        }
        let late = |j: &Joining| now.saturating_sub(j.since) >= JOIN_SECONDS;
        if self.pairing.joining.as_ref().is_some_and(late) {
            self.pairing.joining = None;
            self.pairing.trouble =
                Some("Pairing failed: the computer could not be reached. Is it online?".into());
        }
    }

    /// Whom to call now: the devices joined from here.
    pub fn calls(&self) -> Vec<Call> {
        let joining = self.pairing.joining.iter().map(|j| Call {
            peer: j.id.clone(),
            addr: j.addr.clone(),
        });
        let peers = self.shelf.peers.iter().filter_map(|p| {
            Some(Call {
                peer: p.device.id.clone(),
                addr: p.addr.clone()?,
            })
        });
        joining.chain(peers).collect()
    }

    /// What to say to a paired device, or to the one being joined.
    pub fn message(&mut self, to: &str) -> Message {
        let bundle = self.core().share(&self.shelf.id);
        let (apps, files) = self.own_apps();
        let mut hasher = DefaultHasher::new();
        (self.system_name(), self.system_about(), &apps).hash(&mut hasher);
        let digest = format!("{}{:x}", bundle.digest(), hasher.finish());
        let peer = self.shelf.peers.iter().find(|p| p.device.id == to);
        let joining = self.pairing.joining.as_ref().filter(|j| j.id == to);
        let known = self.pairing.theirs.get(to) == Some(&digest);
        let bye = peer.is_some_and(|p| p.leaving);
        let secret = joining.map(|j| j.secret.clone());
        let held = peer.map(|p| p.held.clone()).unwrap_or_default();
        let mut size = 0;
        let asked = self.pairing.wanted.remove(to).unwrap_or_default();
        let icons = asked
            .iter()
            .filter_map(|digest| icons::pack(digest, files.get(digest)?))
            // The one that crosses the cap goes too, or a large one never would.
            .take_while(|icon| {
                let room = size < icons::PER_MESSAGE;
                size += icon.size();
                room
            })
            .collect();
        Message {
            secret,
            held,
            digest,
            content: (!known && !bye).then_some(Content { bundle, apps }),
            bye,
            want: self.missing(to),
            icons,
            ..self.plain(None)
        }
    }

    /// An answer that tells nothing of this device.
    fn plain(&self, refused: Option<Refused>) -> Message {
        let (brand, model) = self.system_about();
        Message {
            secret: None,
            name: self.system_name(),
            platform: self.platform(),
            brand,
            model,
            version: env!("CARGO_PKG_VERSION").into(),
            want: Vec::new(),
            icons: Vec::new(),
            addr: None,
            held: String::new(),
            digest: String::new(),
            content: None,
            bye: false,
            refused,
        }
    }

    /// What a call from the device with key `from` is answered.
    pub fn answer(&mut self, from: &str, message: Message) -> Message {
        let known = self.peers().any(|p| p.device.id == from);
        if message.bye {
            self.lose(from);
            self.shelf.peers.retain(|p| p.device.id != from);
            self.keep_shelf();
            return self.plain(None);
        }
        let now = self.mono();
        let right = self
            .pairing
            .code
            .as_ref()
            .is_some_and(|(code, until)| message.secret.as_ref() == Some(code) && now < *until);
        if right {
            if self.alone(Some(from)).is_err() {
                return self.plain(Some(Refused::Taken));
            }
            // Good once.
            self.pairing.code = None;
            self.shelf.peers.retain(|p| p.device.id != from);
            self.add_peer(from, &message, None);
        } else if !known {
            return self.plain(Some(match message.secret {
                Some(_) => Refused::Code,
                None => Refused::Unpaired,
            }));
        }
        self.pairing
            .theirs
            .insert(from.into(), message.held.clone());
        self.take(from, message);
        Message {
            addr: self.pairing.address.clone(),
            ..self.message(from)
        }
    }

    /// Takes in the answer of a device that was called.
    pub fn heard(&mut self, from: &str, reply: Message) {
        let joining = self.pairing.joining.take_if(|j| j.id == from);
        if let Some(refused) = reply.refused {
            self.pairing.trouble = Some(match refused {
                Refused::Code => {
                    "Pairing failed: this code no longer works. Ask for a new one.".into()
                }
                Refused::Unpaired => format!("{} no longer shares with this device", reply.name),
                Refused::Taken => format!(
                    "Pairing failed: {} is already paired with another phone",
                    reply.name
                ),
            });
            self.lose(from);
            self.shelf.peers.retain(|p| p.device.id != from);
            self.keep_shelf();
            return;
        }
        if let Some(joining) = joining {
            self.shelf.peers.retain(|p| p.device.id != from);
            self.add_peer(from, &reply, Some(joining.addr));
        }
        if self
            .shelf
            .peers
            .iter()
            .any(|p| p.device.id == from && p.leaving)
        {
            // It has been told.
            self.shelf.peers.retain(|p| p.device.id != from);
            self.keep_shelf();
            return;
        }
        self.pairing.theirs.insert(from.into(), reply.held.clone());
        self.follow(from, reply.addr.as_ref());
        self.take(from, reply);
    }

    /// Calls a device where it says it now is, if the address is its own.
    fn follow(&mut self, id: &str, addr: Option<&Value>) {
        let Some(addr) = addr.filter(|a| a.get("id").and_then(Value::as_str) == Some(id)) else {
            return;
        };
        let peer = self.shelf.peers.iter_mut().find(|p| p.device.id == id);
        if let Some(old) = peer.and_then(|p| p.addr.as_mut())
            && old != addr
        {
            old.clone_from(addr);
            self.keep_shelf();
        }
    }

    fn add_peer(&mut self, id: &str, message: &Message, addr: Option<Value>) {
        // What it held of this device before is gone with that pairing.
        self.pairing.theirs.remove(id);
        self.shelf.peers.push(Peer {
            device: Device {
                id: id.into(),
                name: message.name.clone(),
                platform: message.platform,
                brand: message.brand.clone(),
                model: message.model.clone(),
                version: message.version.clone(),
            },
            apps: Vec::new(),
            addr,
            held: String::new(),
            leaving: false,
            fresh: true,
            alias: None,
        });
        self.keep_shelf();
    }

    fn take(&mut self, from: &str, message: Message) {
        let Some(peer) = self.peers().find(|p| p.device.id == from) else {
            return;
        };
        let fresh = peer.fresh;
        // Only what was asked for, one of its apps' icons, is kept.
        let folder = self.peer_icons();
        let missing = self.missing(from);
        for icon in &message.icons {
            if missing.contains(&icon.digest) {
                icons::keep(&folder, icon);
            }
        }
        self.pairing.heard.insert(from.into(), self.mono());
        // More are only expected after a message that brought some: a peer that cannot
        // give one is not called again and again for it.
        let left = self.missing(from).len();
        if left == 0 && !missing.is_empty() {
            self.pairing.done = Some((from.into(), self.mono()));
        }
        let fetched = !message.icons.is_empty() && (1..missing.len()).contains(&left);
        self.expect_icons(from, fetched);
        if !message.want.is_empty() {
            self.pairing.wanted.insert(from.into(), message.want);
        }
        // Said with every message: an update changes the version and nothing else.
        let mut described = false;
        if let Some(peer) = self.shelf.peers.iter_mut().find(|p| p.device.id == from) {
            let said = Device {
                id: peer.device.id.clone(),
                name: message.name,
                platform: peer.device.platform,
                brand: message.brand,
                model: message.model,
                version: message.version,
            };
            described = peer.device != said;
            peer.device = said;
        }
        let Some(content) = message.content else {
            if described {
                self.keep_shelf();
            }
            return;
        };
        let me = self.shelf.id.clone();
        let all = self.core_mut().receive(&me, from, &content.bundle, fresh);
        if let Some(peer) = self.shelf.peers.iter_mut().find(|p| p.device.id == from) {
            peer.apps = content.apps;
            // What a lock held back is asked for again.
            peer.held = if all { message.digest } else { String::new() };
            peer.fresh = fresh && !all;
        }
        // Its apps may name icons not seen yet.
        let more = !self.missing(from).is_empty();
        self.expect_icons(from, more);
        self.keep_shelf();
    }
}
