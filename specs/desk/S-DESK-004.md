---
code: S-DESK-004
title: "Running in the background"
type: DESK
status: implemented
summary: A service starts at login, restarts after a crash and blocks with the window closed.
refs:
  - docs/plan.md
  - crates/desktop/src/service.rs
  - crates/desktop/src/bus.rs
  - crates/app/src/program/service.rs
  - crates/desktop/src/install_linux.rs
  - crates/desktop/src/tray.rs
related:
  - S-DESK-002
  - S-DESK-003
  - S-UI-003
  - S-SAFE-002
tests:
  - T-DESK-024
  - T-DESK-025
  - T-DESK-026
  - T-DESK-027
  - T-DESK-028
  - T-DESK-029
  - T-DESK-030
  - T-DESK-033
  - T-DESK-051
  - T-DESK-070
  - T-DESK-072
  - T-DESK-073
risk: critical
---

## Intent

A blocker that only works while its window is open blocks nothing.

## Rules

- R1 When the user logs in, the installed service shall start without opening a window.
- R2 If the service crashes or is killed, the system shall restart it within 10 seconds.
- R3 While the window is closed, the system shall keep blocking and counting, and show warnings and block screens.
- R4 The system shall run only one service per user.
- R5 The window shall read and change what is set up and locked only through the service.
- R6 If the service is not running, the window shall say so and offer to start it.
- R7 When the user installs, the system shall add the service and afe-lock in the app menu, with its logo shown; uninstalling removes both and keeps the data.
- R8 While the window is open, the system shall show a change the service made, such as a lock starting, within 2 seconds.
- R9 While the service runs, the system shall show the guard in the top bar, where the desktop has a place for it (GNOME: the AppIndicator extension). Pressing it, or its one menu entry, shall bring the app's window forward, or open one. It offers no way to stop the service.
- R10 A debug build shall be a try-out copy, "AFE lock TEST", with its own service, data, command, menu entry and windows: it runs beside the installed app, and installing or removing it touches nothing of that one. Its service does not start at login.
- R11 The block screen and the warning shall have the app's logo where the desktop lists open windows.

## Invariants

- I1 Closing the window never ends or loosens a lock.

## Acceptance

- A1 (R1) Given an installed afe-lock, then its service starts with the desktop session and opens no window. [T-DESK-024]
- A2 (R2) Given an installed service, then it is set to restart within 10 seconds however it ended, unless the user stops it. [T-DESK-025]
- A3 (R3, I1) Given a running lock and no window, when a locked app is opened, then it is closed and the block screen is shown. [T-DESK-026]
- A4 (R4) Given a running service, when another is started, then it ends and the first keeps running. [T-DESK-027]
- A5 (R5) Given a window and a service, when a group is saved in the window, then the service has it and blocks by it. [T-DESK-028]
- A6 (R6) Given no service, when the window is opened, then it says so and can start it. [T-DESK-029]
- A7 (R7) Given an install then an uninstall in a temporary home, then the service and menu entry appear then vanish and the data stays. [T-DESK-030]
- A8 (R8) Given an open window, when the service starts a scheduled lock, then the window shows it within 2 seconds. [T-DESK-033]
- A9 (R7) Given an icon folder whose index another app made, when afe-lock is installed, then the index counts as outdated, so the desktop finds the logo. [T-DESK-051]
- A10 (R9) Given the app's window open, when the top bar icon is pressed, then that window comes forward and no other is asked for; with none open, one is. [T-DESK-070]
- A11 (R10) Given an installed app, when a try-out copy is installed then removed beside it, then every file of the installed one is unchanged and the copy kept its data elsewhere. [T-DESK-072]
- A12 (R11) Given an install then an uninstall, then an entry kept out of the menu names the logo for each of the two windows, then is gone. [T-DESK-073]

## Decisions

- D1 A systemd user service; the window talks to it over the session bus.
- D2 `just install` and `just uninstall` are run by the owner; `just try` is removed.
- D3 At Medium strength the user can stop the service by hand; Hard mode will resist that.

## Out of scope

- Releases as an AppImage.
- An icon in the top bar on Windows.
