//! The desktop side of a lock: what runs, and what is done to it (S-DESK-001, S-DESK-002).
//! The system is behind [`System`], so tests use fake windows and processes.

mod apps;
mod desk;
#[cfg(target_os = "linux")]
mod linux;

pub use apps::{Entry, NAMED_AFTER_PROGRAM, Process, Scope, Window};
pub use desk::*;
#[cfg(target_os = "linux")]
pub use linux::Linux;
