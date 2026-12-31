//! The window talks to the service over the session bus (S-DESK-004 D1): one method that
//! takes a [`Request`] and gives an [`Answer`], both as JSON.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::fdo::{RequestNameFlags, RequestNameReply};

use crate::desk::System;
use crate::name::is_try_out;
use crate::service::{Answer, Link, Request, Service};

/// The name a service holds on the session bus.
fn name() -> &'static str {
    if is_try_out() {
        "io.github.plantaeart.AfeLockTest"
    } else {
        "io.github.plantaeart.AfeLock"
    }
}
const PATH: &str = "/io/github/plantaeart/AfeLock";
const INTERFACE: &str = "io.github.plantaeart.AfeLock1";
/// The window waits no longer than this for an answer.
const PATIENCE: Duration = Duration::from_secs(5);

struct Served<S: System>(Arc<Mutex<Service<S>>>);

#[zbus::interface(name = "io.github.plantaeart.AfeLock1")]
impl<S: System + Send + 'static> Served<S> {
    fn call(&self, request: &str) -> String {
        let answer: Answer = match serde_json::from_str(request) {
            Ok(request) => self
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .handle(request),
            Err(error) => Err(afe_lock_core::tr!("error.not_understood", error = error)),
        };
        // Plain data with string keys: serializing cannot fail.
        serde_json::to_string(&answer).unwrap_or_default()
    }
}

/// The service as it is being answered for: for as long as the connection lives.
pub type Serving<S> = (Connection, Arc<Mutex<Service<S>>>);

/// Answers requests with the service `open` gives. `None` when another service already
/// does, as there is one for each user: `open` is then not called, so that two never
/// touch the same data.
pub fn serve<S: System + Send + 'static>(
    bus: Builder<'_>,
    open: impl FnOnce() -> Service<S>,
) -> zbus::Result<Option<Serving<S>>> {
    let connection = bus.build()?;
    // Before the name, so that an early request is refused at once instead of lost.
    connection.object_server();
    // Not queued: a second service is to end, not to wait for the first to.
    match connection.request_name_with_flags(name(), RequestNameFlags::DoNotQueue.into()) {
        Ok(RequestNameReply::PrimaryOwner) => {}
        Ok(_) | Err(zbus::Error::NameTaken) => return Ok(None),
        Err(error) => return Err(error),
    }
    let service = Arc::new(Mutex::new(open()));
    connection
        .object_server()
        .at(PATH, Served(service.clone()))?;
    Ok(Some((connection, service)))
}

/// The window's end of the bus.
pub struct Client(Connection);

impl Client {
    pub fn new(bus: Builder<'_>) -> zbus::Result<Client> {
        Ok(Client(bus.method_timeout(PATIENCE).build()?))
    }
}

impl Link for Client {
    fn call(&mut self, request: &Request) -> Option<Answer> {
        let request = serde_json::to_string(request).ok()?;
        let reply = self
            .0
            .call_method(Some(name()), PATH, Some(INTERFACE), "Call", &(request,))
            .ok()?;
        let answer: String = reply.body().deserialize().ok()?;
        serde_json::from_str(&answer).ok()
    }
}
