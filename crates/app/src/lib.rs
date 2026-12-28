//! The program: the window on the service, the service itself and its installation.

#![cfg(target_os = "linux")]

pub mod backend;
pub mod install;
pub mod service;
pub mod view;
mod window;

use std::path::Path;
use std::process::{Command, ExitCode};

use install::{Home, UNIT};

const USAGE: &str = "usage:
  afe-lock             open the window
  afe-lock service     run the background service
  afe-lock install     add the service and the menu entry
  afe-lock uninstall   remove them; what is set up is kept";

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

fn add() -> Result<(), String> {
    let home = Home::of_user().map_err(|e| e.to_string())?;
    let env: Vec<(&str, String)> = NEEDED
        .into_iter()
        .filter_map(|name| Some((name, std::env::var(name).ok()?)))
        .collect();
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    install::install(&home, Path::new(&program), &env).map_err(|e| e.to_string())?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", UNIT])?;
    systemctl(&["restart", UNIT])
}

fn remove() -> Result<(), String> {
    let home = Home::of_user().map_err(|e| e.to_string())?;
    // It may not be installed, or not running.
    let _ = systemctl(&["disable", "--now", UNIT]);
    install::uninstall(&home).map_err(|e| e.to_string())?;
    systemctl(&["daemon-reload"])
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
    let args: Vec<String> = args.collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        [] => window::run(),
        ["service"] => service::run(),
        ["install"] => done(add(), "Installed: afe-lock runs and is in the app menu."),
        ["uninstall"] => done(remove(), "Uninstalled. What you set up is kept."),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}
