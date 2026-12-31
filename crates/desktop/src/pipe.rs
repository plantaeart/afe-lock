//! The window talks to the service over a local pipe where there is no session bus
//! (S-DESK-005 D1): one request and one answer a connection, each a line of JSON.
//!
//! On Windows only the user who made the pipe can write to it.

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream};

use crate::desk::System;
use crate::name::slug;
use crate::service::{Answer, Link, Request, Service};

/// The pipe's name for this user.
pub fn pipe_name() -> String {
    // Pipe names are shared by everyone on the computer.
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    format!("{}-{user}", slug())
}

fn answer<S: System>(connection: Stream, service: &Mutex<Service<S>>) -> io::Result<()> {
    let mut connection = BufReader::new(connection);
    let mut line = String::new();
    // Only asked whether a service is there.
    if connection.read_line(&mut line)? == 0 {
        return Ok(());
    }
    let answer: Answer = match serde_json::from_str(&line) {
        Ok(request) => service
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .handle(request),
        Err(error) => Err(afe_lock_core::tr!("error.not_understood", error = error)),
    };
    let mut reply = serde_json::to_string(&answer)?;
    reply.push('\n');
    connection.get_mut().write_all(reply.as_bytes())
}

/// Answers requests with the service `open` gives, for as long as the program runs.
/// `None` when another service already does, as there is one for each user: `open` is
/// then not called, so that two never touch the same data.
pub fn serve_pipe<S: System + Send + 'static>(
    name: &str,
    open: impl FnOnce() -> Service<S>,
) -> io::Result<Option<Arc<Mutex<Service<S>>>>> {
    let name = name.to_ns_name::<GenericNamespaced>()?;
    // Asked first: not every system refuses a second listener (Wine does not). Windows
    // itself does, which settles two services starting at the same moment.
    if Stream::connect(name.clone()).is_ok() {
        return Ok(None);
    }
    let listener = match ListenerOptions::new().name(name).create_sync() {
        Ok(listener) => listener,
        // Windows says "access denied" for a pipe that is already made.
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied
            ) =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    let service = Arc::new(Mutex::new(open()));
    let served = service.clone();
    thread::spawn(move || {
        for connection in listener.incoming().flatten() {
            let service = served.clone();
            // A window that stops half way through a request holds nobody else up.
            thread::spawn(move || {
                if let Err(error) = answer(connection, &service) {
                    eprintln!("a request was not answered: {error}");
                }
            });
        }
    });
    Ok(Some(service))
}

/// The window's end of the pipe.
pub struct PipeClient(String);

impl PipeClient {
    pub fn new(name: &str) -> PipeClient {
        PipeClient(name.to_owned())
    }
}

impl Link for PipeClient {
    fn call(&mut self, request: &Request) -> Option<Answer> {
        let name = self.0.as_str().to_ns_name::<GenericNamespaced>().ok()?;
        let mut connection = BufReader::new(Stream::connect(name).ok()?);
        let mut line = serde_json::to_string(request).ok()?;
        line.push('\n');
        connection.get_mut().write_all(line.as_bytes()).ok()?;
        let mut reply = String::new();
        connection.read_line(&mut reply).ok()?;
        serde_json::from_str(&reply).ok()
    }
}
