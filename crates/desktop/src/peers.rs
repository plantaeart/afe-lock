//! Paired devices: the code that pairs them, and what they tell each other (S-SYNC). No
//! network here: [`crate::net`] only carries these messages.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use afe_lock_core::{Bundle, Platform};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::desk::System;
use crate::service::Service;

/// What a code starts with.
const PREFIX: &str = "afelock1:";
/// How long a code can be used.
const CODE_SECONDS: u64 = 5 * 60;
/// How long a phone tries to reach the computer whose code it scanned.
const JOIN_SECONDS: u64 = 30;

/// An app of a paired device.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PeerApp {
    pub id: String,
    pub name: String,
}

/// A paired device, as the screens list it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// Its public key.
    pub id: String,
    pub name: String,
    pub platform: Platform,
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
}

/// What one device says to another, in either direction.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    /// To pair: the secret of the code.
    secret: Option<String>,
    name: String,
    platform: Platform,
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

    pub(crate) fn show_code(&mut self) -> Result<(), String> {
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
            .ok_or("This is not a code from afe-lock")?;
        if code.id == self.shelf.id {
            return Err("This is this device's own code".into());
        }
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
        // The caller tells the other side; the one called refuses its next call.
        self.shelf.peers.retain_mut(|peer| {
            if peer.device.id != id {
                return true;
            }
            peer.leaving = peer.addr.is_some();
            peer.leaving
        });
        self.pairing.theirs.remove(id);
        self.keep_shelf();
    }

    pub(crate) fn devices(&self) -> Vec<Device> {
        let peers = self.shelf.peers.iter().filter(|p| !p.leaving);
        peers.map(|p| p.device.clone()).collect()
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

    /// Whether a code was just scanned: the call should not wait.
    pub fn joining(&self) -> bool {
        self.pairing.joining.is_some()
    }

    fn content(&self) -> (String, Content) {
        let bundle = self.core().share(&self.shelf.id);
        let apps = self.shared_apps();
        let mut hasher = DefaultHasher::new();
        (self.system_name(), &apps).hash(&mut hasher);
        let digest = format!("{}{:x}", bundle.digest(), hasher.finish());
        (digest, Content { bundle, apps })
    }

    /// What to say to a paired device, or to the one being joined.
    pub fn message(&mut self, to: &str) -> Message {
        let (digest, content) = self.content();
        let peer = self.shelf.peers.iter().find(|p| p.device.id == to);
        let joining = self.pairing.joining.as_ref().filter(|j| j.id == to);
        let known = self.pairing.theirs.get(to) == Some(&digest);
        let bye = peer.is_some_and(|p| p.leaving);
        Message {
            secret: joining.map(|j| j.secret.clone()),
            name: self.system_name(),
            platform: self.platform(),
            held: peer.map(|p| p.held.clone()).unwrap_or_default(),
            digest,
            content: (!known && !bye).then_some(content),
            bye,
            refused: None,
        }
    }

    /// An answer that tells nothing of this device.
    fn plain(&self, refused: Option<Refused>) -> Message {
        Message {
            secret: None,
            name: self.system_name(),
            platform: self.platform(),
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
            self.shelf.peers.retain(|p| p.device.id != from);
            self.pairing.theirs.remove(from);
            self.keep_shelf();
            return self.plain(None);
        }
        if !known {
            let Some(secret) = &message.secret else {
                return self.plain(Some(Refused::Unpaired));
            };
            let now = self.mono();
            let right = self.pairing.code.as_ref();
            if right.is_none_or(|(code, until)| code != secret || now >= *until) {
                return self.plain(Some(Refused::Code));
            }
            // Good once.
            self.pairing.code = None;
            self.add_peer(from, &message, None);
        }
        self.pairing
            .theirs
            .insert(from.into(), message.held.clone());
        self.take(from, message);
        self.message(from)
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
            });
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
        self.take(from, reply);
    }

    fn add_peer(&mut self, id: &str, message: &Message, addr: Option<Value>) {
        self.shelf.peers.push(Peer {
            device: Device {
                id: id.into(),
                name: message.name.clone(),
                platform: message.platform,
            },
            apps: Vec::new(),
            addr,
            held: String::new(),
            leaving: false,
        });
        self.keep_shelf();
    }

    fn take(&mut self, from: &str, message: Message) {
        let Some(content) = message.content else {
            return;
        };
        if !self.peers().any(|p| p.device.id == from) {
            return;
        }
        let me = self.shelf.id.clone();
        let all = self.core_mut().receive(&me, from, &content.bundle);
        if let Some(peer) = self.shelf.peers.iter_mut().find(|p| p.device.id == from) {
            peer.device.name = message.name;
            peer.apps = content.apps;
            // What a lock held back is asked for again.
            peer.held = if all { message.digest } else { String::new() };
        }
        self.keep_shelf();
    }
}
