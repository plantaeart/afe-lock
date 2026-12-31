//! The program: the window on the service, the service itself and its installation.

#![cfg(any(target_os = "linux", windows, target_os = "android"))]

pub mod backend;
pub mod view;

/// Tells the words what language this device is in, before anything is said (S-UI-006 R2).
pub fn tell_language() {
    afe_lock_core::words::set_device(sys_locale::get_locale().unwrap_or_default());
}

// A phone takes only the two above: its app is `afe-lock-android`.
#[cfg(not(target_os = "android"))]
mod program;
#[cfg(not(target_os = "android"))]
pub use program::{run, service};
