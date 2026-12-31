//! The computer's program: the window, the service and the installation.

pub mod service;
mod update;
mod window;

use std::io;
use std::process::{Command, ExitCode, Stdio};
use std::thread;

const USAGE: &str = "usage:
  afe-lock             open the window
  afe-lock service     run the background service
  afe-lock install     add the service and the menu entry
  afe-lock uninstall   remove them; what is set up is kept";

/// Starts this program again with `args`, on its own: it lives on when what started it
/// ends.
fn start_apart(program: &std::path::Path, args: &[&str]) -> io::Result<()> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null());
    #[cfg(target_os = "linux")]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    // A new process group, and no console.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0200);
    let mut started = command.spawn()?;
    // Collected when it ends, so that none is left over.
    thread::spawn(move || started.wait());
    Ok(())
}

#[cfg(windows)]
fn supervise() -> ExitCode {
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(error) => return done(Err(error.to_string()), ""),
    };
    afe_lock_desktop::keep_running(
        || {
            let mut service = Command::new(&program);
            service.arg("service").stdin(Stdio::null());
            std::os::windows::process::CommandExt::creation_flags(&mut service, 0x0800_0000);
            service.status().ok().and_then(|status| status.code())
        },
        std::time::Duration::from_secs(2),
    );
    ExitCode::SUCCESS
}

#[cfg(target_os = "linux")]
mod system {
    use std::process::Command;

    use afe_lock_desktop::install_linux::{self as install, Home, unit_name};

    /// What the installed program needs to find the libraries it was built with.
    const NEEDED: [&str; 2] = ["LD_LIBRARY_PATH", "VK_ADD_DRIVER_FILES"];

    fn systemctl(args: &[&str]) -> Result<(), String> {
        let done = Command::new("systemctl")
            .arg("--user")
            .args(args)
            .status()
            .map_err(|error| format!("systemctl could not be run: {error}"))?;
        done.success()
            .then_some(())
            .ok_or_else(|| format!("`systemctl --user {}` failed", args.join(" ")))
    }

    pub fn add() -> Result<(), String> {
        let home = Home::of_user().map_err(|e| e.to_string())?;
        let env: Vec<(&str, String)> = NEEDED
            .into_iter()
            .filter_map(|name| Some((name, std::env::var(name).ok()?)))
            .collect();
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        install::install(&home, &program, &env).map_err(|e| e.to_string())?;
        systemctl(&["daemon-reload"])?;
        // The try-out copy runs when asked to, not at every login.
        if !afe_lock_desktop::is_try_out() {
            systemctl(&["enable", &unit_name()])?;
        }
        systemctl(&["restart", &unit_name()])
    }

    pub fn remove() -> Result<(), String> {
        let home = Home::of_user().map_err(|e| e.to_string())?;
        // It may not be installed, or not running.
        let _ = systemctl(&["disable", "--now", &unit_name()]);
        install::uninstall(&home).map_err(|e| e.to_string())?;
        systemctl(&["daemon-reload"])
    }
}

#[cfg(windows)]
mod system {
    use afe_lock_desktop::install_windows::{self as install, Places};

    pub fn add() -> Result<(), String> {
        let places = Places::of_user().map_err(|e| e.to_string())?;
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        install::stop_running();
        install::install(&places, &program).map_err(|e| e.to_string())?;
        // The try-out copy runs when asked to, not at every login.
        if !afe_lock_desktop::is_try_out() {
            install::register(&places)?;
        }
        super::start_apart(&places.program(), &["supervise"]).map_err(|e| e.to_string())
    }

    pub fn remove() -> Result<(), String> {
        let places = Places::of_user().map_err(|e| e.to_string())?;
        install::unregister();
        install::stop_running();
        install::uninstall(&places).map_err(|e| e.to_string())
    }
}

fn done(result: Result<(), String>, said: &str) -> ExitCode {
    match result {
        Ok(()) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

pub fn run(args: impl Iterator<Item = String>) -> ExitCode {
    crate::tell_language();
    let args: Vec<String> = args.collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        [] => window::run(),
        ["service"] => service::run(),
        #[cfg(windows)]
        ["supervise"] => supervise(),
        ["install"] => done(
            system::add(),
            &format!(
                "Installed: {} runs and is in the app menu.",
                afe_lock_desktop::title()
            ),
        ),
        ["uninstall"] => done(system::remove(), "Uninstalled. What you set up is kept."),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}
