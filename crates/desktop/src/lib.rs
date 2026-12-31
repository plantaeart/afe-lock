//! The desktop side of a lock: what runs, and what is done to it (S-DESK-001, S-DESK-002).
//! The system is behind [`System`], so tests use fake windows and processes.

mod apps;
#[cfg(target_os = "linux")]
mod bus;
mod desk;
#[cfg(target_os = "linux")]
pub mod install_linux;
#[cfg(windows)]
pub mod install_windows;
mod known;
#[cfg(target_os = "linux")]
mod linux;
mod name;
mod net;
mod peers;
mod pipe;
mod service;
mod store;
mod supervise;
#[cfg(target_os = "linux")]
mod tray;
#[cfg(target_os = "linux")]
pub mod update;
#[cfg(windows)]
mod windows;

pub use apps::{Entry, NAMED_AFTER_PROGRAM, Process, Running, Scope, Window, family, menu_folders};
#[cfg(target_os = "linux")]
pub use bus::{Client, serve};
pub use desk::*;
#[cfg(target_os = "linux")]
pub use linux::{Linux, reduced_motion};
#[cfg(target_os = "linux")]
pub use tray::{Tray, show_tray, tray_label};

/// The time as the core wants it.
#[cfg(target_os = "linux")]
pub fn now() -> afe_lock_core::Tick {
    Linux::now()
}
pub use known::KnownApp;
pub use name::{class, is_try_out, slug, title, try_out};
pub use net::{Host, Node, Reach};
pub use peers::{Call, Device, Message, PeerApp, Syncing};
pub use pipe::{PipeClient, pipe_name, serve_pipe};
pub use service::{
    Answer, Link, OtherApp, PROFILE_SAVED, Request, Response, SeenApp, SeenProfile, SeenSession,
    Service, State,
};
pub use store::{Store, StoreError, Trouble, new_id};
mod icons;
pub use supervise::{ALREADY_RUNNING, keep_running};
#[cfg(windows)]
pub use windows::{Windows, now};

/// Whether the desktop asks for less movement; only GNOME is asked for now.
#[cfg(not(target_os = "linux"))]
pub fn reduced_motion() -> bool {
    false
}
