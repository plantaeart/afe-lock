//! The program: the window on the service, the service itself and its installation.

#![cfg(any(target_os = "linux", windows, target_os = "android"))]

pub mod backend;
pub mod view;

// A phone takes only the two above: its app is `afe-lock-android`.
#[cfg(not(target_os = "android"))]
mod program;
#[cfg(not(target_os = "android"))]
pub use program::{run, service};
