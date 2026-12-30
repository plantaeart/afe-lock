//! Carries the messages of [`crate::peers`] between devices, over iroh: an encrypted QUIC
//! connection to a public key (S-SYNC-001 D1). No rule is decided here.

use std::collections::BTreeMap;
use std::io;
use std::pin::pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use iroh::endpoint::{Connection, presets};
use iroh::{Endpoint, EndpointAddr, RelayMode, SecretKey};
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep, timeout};

use crate::desk::System;
use crate::peers::{Call, Message};
use crate::service::Service;

const ALPN: &[u8] = b"afe-lock/1";
/// A whole setup is far smaller.
const LARGEST: usize = 4 << 20;
const LOOK: Duration = Duration::from_secs(1);
/// Between two calls to a paired device.
const EVERY: Duration = Duration::from_secs(5);
/// Before the next call when more is to come from a device that just answered.
const SOON: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_secs(20);
/// How long a relay is waited for before the address is given without one.
const ONLINE: Duration = Duration::from_secs(8);

/// Where the service is: it may not have started yet.
pub trait Host: Send + Sync + 'static {
    type S: System;
    fn with<R>(&self, f: impl FnOnce(&mut Service<Self::S>) -> R) -> Option<R>;
}

impl<S: System + Send + 'static> Host for Mutex<Service<S>> {
    type S = S;

    fn with<R>(&self, f: impl FnOnce(&mut Service<S>) -> R) -> Option<R> {
        Some(f(&mut self.lock().unwrap_or_else(PoisonError::into_inner)))
    }
}

/// How far devices are looked for.
#[derive(Clone, Copy, Debug)]
pub enum Reach {
    /// Anywhere, through Number 0's lookup and relays.
    Internet,
    /// This machine and its own network only, by address: for tests.
    Local,
}

/// The network side, running until dropped.
pub struct Node {
    _stop: oneshot::Sender<()>,
}

impl Node {
    pub fn start<H: Host>(host: Arc<H>, reach: Reach) -> io::Result<Node> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (stop, stopped) = oneshot::channel();
        thread::Builder::new()
            .name("afe-lock-net".into())
            .spawn(move || {
                if let Err(error) = runtime.block_on(run(host, reach, stopped)) {
                    eprintln!("paired devices cannot be reached: {error}");
                }
            })?;
        Ok(Node { _stop: stop })
    }
}

/// This device's key, made at first.
fn key<H: Host>(host: &H) -> Option<SecretKey> {
    host.with(|service| {
        let kept = service.secret_key().and_then(|hex| hex.parse().ok());
        kept.unwrap_or_else(|| {
            let new = SecretKey::generate();
            let hex = new.to_bytes().iter().map(|b| format!("{b:02x}")).collect();
            service.set_identity(hex, new.public().to_string());
            new
        })
    })
}

/// `stopped` ends when the node is dropped.
async fn run<H: Host>(
    host: Arc<H>,
    reach: Reach,
    mut stopped: oneshot::Receiver<()>,
) -> Result<(), String> {
    // Nothing is opened until there is someone to reach.
    while host.with(|service| service.wants_network()) != Some(true) {
        tokio::select! {
            _ = &mut stopped => return Ok(()),
            () = sleep(LOOK) => {}
        }
    }
    let Some(secret) = key(&*host) else {
        return Ok(());
    };
    let builder = match reach {
        Reach::Internet => Endpoint::builder(presets::N0),
        Reach::Local => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
    };
    let endpoint = builder
        .secret_key(secret)
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .map_err(|error| error.to_string())?;
    tokio::select! {
        _ = stopped => {}
        () = listen(&endpoint, &host) => {}
        () = call(&endpoint, &host, reach) => {}
    }
    // Said to the others, so that they do not wait for this one.
    let _ = timeout(LOOK, endpoint.close()).await;
    Ok(())
}

/// Answers the devices that call.
async fn listen<H: Host>(endpoint: &Endpoint, host: &Arc<H>) {
    while let Some(incoming) = endpoint.accept().await {
        let host = host.clone();
        tokio::spawn(async move {
            let Ok(connection) = incoming.await else {
                return;
            };
            let from = connection.remote_id().to_string();
            while let Ok((mut send, mut receive)) = connection.accept_bi().await {
                let Ok(text) = receive.read_to_end(LARGEST).await else {
                    return;
                };
                let Ok(message) = serde_json::from_slice::<Message>(&text) else {
                    return;
                };
                let Some(reply) = host.with(|service| service.answer(&from, message)) else {
                    return;
                };
                let text = serde_json::to_vec(&reply).unwrap_or_default();
                if send.write_all(&text).await.is_err() || send.finish().is_err() {
                    return;
                }
            }
        });
    }
}

/// One question and its answer, over a connection kept between calls.
async fn ask(
    endpoint: &Endpoint,
    open: &mut BTreeMap<String, Connection>,
    to: &Call,
    message: &Message,
) -> Option<Message> {
    let connection = match open.remove(&to.peer) {
        Some(connection) if connection.close_reason().is_none() => connection,
        _ => {
            let addr: EndpointAddr = serde_json::from_value(to.addr.clone()).ok()?;
            // Only the device that holds this key can answer.
            if addr.id.to_string() != to.peer {
                return None;
            }
            endpoint.connect(addr, ALPN).await.ok()?
        }
    };
    let (mut send, mut receive) = connection.open_bi().await.ok()?;
    send.write_all(&serde_json::to_vec(message).ok()?)
        .await
        .ok()?;
    send.finish().ok()?;
    let text = receive.read_to_end(LARGEST).await.ok()?;
    open.insert(to.peer.clone(), connection);
    serde_json::from_slice(&text).ok()
}

/// Says where this device is reached, and calls the devices joined from here.
async fn call<H: Host>(endpoint: &Endpoint, host: &Arc<H>, reach: Reach) {
    let mut open = BTreeMap::new();
    let mut called: Option<Instant> = None;
    // A code shown before the relay is known only works on the same network.
    let since = Instant::now();
    let mut online = pin!(endpoint.online());
    let mut told = matches!(reach, Reach::Local);
    loop {
        told =
            told || timeout(Duration::ZERO, &mut online).await.is_ok() || since.elapsed() >= ONLINE;
        if told && let Ok(address) = serde_json::to_value(endpoint.addr()) {
            host.with(|service| service.set_address(address));
        }
        let (calls, hurry) = host
            .with(|service| (service.calls(), service.hurry()))
            .unwrap_or_default();
        let mut answered = false;
        if hurry || called.is_none_or(|at| at.elapsed() >= EVERY) {
            called = Some(Instant::now());
            for to in calls {
                let Some(message) = host.with(|service| service.message(&to.peer)) else {
                    continue;
                };
                let asked = timeout(PATIENCE, ask(endpoint, &mut open, &to, &message)).await;
                if let Ok(Some(reply)) = asked {
                    host.with(|service| service.heard(&to.peer, reply));
                    answered = true;
                }
            }
        }
        // A device that did not answer is not called any sooner for it.
        let soon = answered && host.with(|service| service.hurry()).unwrap_or_default();
        sleep(if soon { SOON } else { LOOK }).await;
    }
}
