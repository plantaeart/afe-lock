---
code: S-DESK-002
title: "Closing, folding and warning on Linux"
type: DESK
status: implemented
summary: How a blocked app is quit or minimised, what the user sees, and what is never touched.
refs:
  - docs/plan.md
  - crates/desktop/src/desk.rs
  - crates/app/src/program/service.rs
related:
  - S-CORE-007
  - S-SAFE-001
  - S-DESK-001
tests:
  - T-DESK-008
  - T-DESK-009
  - T-DESK-010
  - T-DESK-011
  - T-DESK-012
  - T-DESK-013
  - T-DESK-014
  - T-DESK-015
  - T-DESK-016
  - T-DESK-071
  - T-DESK-077
  - T-DESK-078
risk: critical
---

## Intent

A lock acts on the right app, all of it, and nothing else.

## Rules

- R1 When an app is to be closed, the system shall end all its processes, background ones included, without asking its windows, which could hold it open with an "are you sure": politely first, and by force when forced.
- R2 If an app shares its processes with an app that is not blocked (a web app and its browser), the system shall only ask each of its windows to close, once, and fold it at once.
- R3 When an app is to be folded, the system shall minimise its windows and leave it running.
- R4 When a launcher such as Steam or Heroic is blocked, the system shall close or fold the games and apps it started too.
- R5 While a warning runs, the system shall keep a small window in the top right corner (of the main screen, on Linux), above the others and without taking the keyboard, with the guard, the name of each profile or Focus about to lock and the soonest time left. It shall show nothing before it is in that corner, and on Linux it has no place of its own in the dock.
- R6 When an app opened during a lock was closed or folded, the system shall show the block screen with its name, when it is free again and the profile's message.
- R7 While the Window Calls extension is off, the system shall quit the blocked apps it would have folded.
- R8 The system shall never close or fold GNOME Shell, GNOME Settings or afe-lock.
- R9 When the user closes the warning, the system shall keep it closed until the last minute, or the last 10 seconds of a warning of 1 minute or less.
- R10 While web apps are installed from a blocked browser, the system shall take it as open only when it has a window of its own, and shall end only the processes of the run holding that window: a web app run apart from it (with a data folder of its own) is left alone.

## Invariants

- I1 An app that is not blocked is never closed, folded or stopped.

## Acceptance

- A1 (R1) Given an app with a window and a background process, when it is closed, then each process is told once to end with no window asked, and by force 10 seconds later. [T-DESK-008]
- A2 (R2, I1) Given a blocked web app and its free browser, when it is closed by force, then only the web app's window is asked to go, once, and folded, and the browser keeps running. [T-DESK-009]
- A3 (R3) Given a fold order, then the app's windows are minimised and its processes keep running. [T-DESK-010]
- A4 (R4) Given a blocked launcher with a game it started, when it is closed, then the game is closed too. [T-DESK-011]
- A5 (R5) Given a warning on two apps of two profiles, then one window in the top right corner shows both profiles with their time left, one line each however many apps; the keyboard goes back to the app that had it, and closing that window does not change the countdowns. [T-DESK-012]
- A6 (R6) Given a lock with a message, when a blocked app is opened, then the block screen gives its name, the free time and the message. [T-DESK-013]
- A7 (R7) Given the extension off and a blocked app of a fold group, then it is quit. [T-DESK-014]
- A8 (R8) Given a group listing GNOME Settings and afe-lock, when the profile is locked, then neither is touched. [T-DESK-015]
- A9 (R9) Given a 5 minute warning that was closed, it returns at 1:00 left and can be closed again; a 1 minute warning returns at 0:10. [T-DESK-016]
- A10 (R5) Given a warning window that has just opened, then it is moved to its corner at once, not at the next look, and the system says whether it was there to move. [T-DESK-071]
- A11 (R10, I1) Given a blocked browser with a window, and a free web app of it running apart, when the warning ends, then only the browser's processes are ended and no window is asked. [T-DESK-077]
- A12 (R10, I1) Given a blocked browser and a free web app of it running apart, with or without a window yet, then nothing is ended and there is no block screen. [T-DESK-078]

## Decisions

- D1 A web app is never ended by stopping processes it shares: that would kill the browser and unsaved work in it.
- D2 Fold means minimise: the app keeps running and its notifications keep coming.
- D3 A web app in the same run as its browser shares its processes (R2): to keep one usable while the browser is locked, it is run apart. A browser left with no window is not ended: nothing of it shows, and a starting web app looks the same.

## Out of scope

- Hard mode: stopping the user from ending or uninstalling afe-lock.
