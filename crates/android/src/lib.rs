//! afe-lock on a phone (S-AND). The rules and the data are those of the computer: here is
//! only what Android reports and what it is told to do.

#[cfg(target_os = "android")]
mod app;
mod phone;

pub use phone::*;
