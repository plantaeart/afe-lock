//! afe-lock on a computer.

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    afe_lock_app::run(std::env::args().skip(1))
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("afe-lock only blocks on Linux for now");
}
