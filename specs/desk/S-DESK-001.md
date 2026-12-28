---
code: S-DESK-001
title: "Seeing apps on Linux"
type: DESK
status: implemented
summary: Which apps can be picked, which are open or in front, and what happens without the window extension.
refs:
  - docs/plan.md
  - crates/desktop/src/desk.rs
  - crates/desktop/src/apps.rs
  - crates/desktop/src/linux.rs
related:
  - S-CORE-002
  - S-DESK-002
tests:
  - T-DESK-001
  - T-DESK-002
  - T-DESK-003
  - T-DESK-004
  - T-DESK-005
  - T-DESK-006
  - T-DESK-007
  - T-DESK-031
risk: high
---

## Intent

afe-lock can only lock what it can see. This is for GNOME on Wayland.

## Rules

- R1 The system shall offer for groups every app of the application menu, web apps included, and any open window that has no menu entry.
- R2 When an app is opened, brought to the front or closed, the system shall see it within 2 seconds.
- R3 The system shall count an app as open while it has a window or a process left running in the background.
- R4 The system shall treat the focused window's app as in front, and no app while the screen is locked.
- R5 If the Window Calls extension is missing or off, the system shall refuse to set up or start a lock and say how to turn it on.
- R6 While the extension is off, the system shall still see which apps are running, from their processes.
- R7 While the extension is off, the system shall count a daily time of a group or an app whenever such an app is open.
- R8 The system shall give each app the icon of its menu entry, and a plain one when it has none.

## Acceptance

- A1 (R1) Given a menu app, a web app and an open game with no menu entry, when apps are listed, then all three are offered. [T-DESK-001]
- A2 (R2) Given an app that starts, when 2 seconds have passed, then it is reported open. [T-DESK-002]
- A3 (R3) Given an app with only a tray icon and no window, then it is reported open. [T-DESK-003]
- A4 (R4) Given a focused window, then its app is in front; with the screen locked, none is. [T-DESK-004]
- A5 (R5) Given the extension off, when lock now is asked for, then it is refused and the way to turn it on is given. [T-DESK-005]
- A6 (R6) Given the extension off, when a blocked app runs, then it is reported open. [T-DESK-006]
- A7 (R7) Given the extension off and an app with a daily time open for 1 minute, then 1 minute is counted. [T-DESK-007]
- A8 (R8) Given an app with an icon and one without, when listed, then the first has its icon file and the second the plain one. [T-DESK-031]

## Decisions

- D1 Window Calls is how GNOME on Wayland lets one app see and handle another's windows.
- D2 A web app installed from a browser is an app of its own, so it can be locked while the browser stays usable.
- D3 Turning the extension off must never be a way out of a lock or of a daily time.

## Out of scope

- Other desktops, X11 and Steam game mode.
- While the extension is off, a web app cannot be told apart from its browser.
- Starting at login and running with the window closed (its own spec).
