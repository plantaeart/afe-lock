//! The desktop side of a lock: what runs, and what is done to it (S-DESK-001, S-DESK-002).
//! The system is behind [`System`], so tests use fake windows and processes.

mod apps;
#[cfg(target_os = "linux")]
mod bus;
mod desk;
#[cfg(target_os = "linux")]
mod linux;
mod pipe;
mod service;
mod store;

pub use apps::{Entry, NAMED_AFTER_PROGRAM, Process, Scope, Window, menu_folders};
#[cfg(target_os = "linux")]
pub use bus::{Client, serve};
pub use desk::*;
#[cfg(target_os = "linux")]
pub use linux::{Linux, reduced_motion};
pub use pipe::{PipeClient, pipe_name, serve_pipe};
pub use service::{
    Answer, Link, Request, Response, SeenApp, SeenProfile, SeenSession, Service, State,
};
pub use store::{Store, StoreError, Trouble, new_id};

/// Whether the desktop asks for less movement; only GNOME is asked for now.
#[cfg(not(target_os = "linux"))]
pub fn reduced_motion() -> bool {
    false
}
