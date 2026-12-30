//! afe-lock on a computer.

// A release build on Windows opens no console of its own.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(target_os = "linux", windows))]
fn main() -> std::process::ExitCode {
    // What is printed still shows in the terminal it was started from.
    #[cfg(windows)]
    let _ = winsafe::AttachConsole(winsafe::PidParent::Parent);
    // A debug build is the try-out copy, beside the app in use.
    if cfg!(debug_assertions) {
        afe_lock_desktop::try_out();
    }
    afe_lock_app::run(std::env::args().skip(1))
}

#[cfg(not(any(target_os = "linux", windows)))]
fn main() {
    eprintln!("AFE lock only blocks on Linux and Windows");
}
