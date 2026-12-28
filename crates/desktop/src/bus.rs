//! The window talks to the service over the session bus (S-DESK-004 D1): one method that
//! takes a [`Request`] and gives an [`Answer`], both as JSON.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::fdo::{RequestNameFlags, RequestNameReply};

use crate::desk::System;
use crate::service::{Answer, Link, Request, Service};

const NAME: &str = "io.github.plantaeart.AfeLock";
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
            Err(error) => Err(format!("the service does not understand: {error}")),
        };
        // Plain data with string keys: serializing cannot fail.
        serde_json::to_string(&answer).unwrap_or_default()
    }
}

/// Answers requests for as long as the connection lives; `None` when another service
/// already does, as there is one for each user.
pub fn serve<S: System + Send + 'static>(
    bus: Builder<'_>,
    service: Arc<Mutex<Service<S>>>,
) -> zbus::Result<Option<Connection>> {
    let connection = bus.serve_at(PATH, Served(service))?.build()?;
    // Asked for once served, so that whoever finds the name gets answers. Not queued:
    // a second service is to end, not to wait for the first to.
    match connection.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()) {
        Ok(RequestNameReply::PrimaryOwner) => Ok(Some(connection)),
        Ok(_) | Err(zbus::Error::NameTaken) => Ok(None),
        Err(error) => Err(error),
    }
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
            .call_method(Some(NAME), PATH, Some(INTERFACE), "Call", &(request,))
            .ok()?;
        let answer: String = reply.body().deserialize().ok()?;
        serde_json::from_str(&answer).ok()
    }
}
