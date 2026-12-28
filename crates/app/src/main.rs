//! afe-lock on a computer. For now: list the apps, and try a lock on some of them.

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    linux::run(std::env::args().skip(1))
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("afe-lock only blocks on Linux for now");
}
