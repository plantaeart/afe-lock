---
code: S-DESK-005
title: "Blocking on Windows"
type: DESK
status: approved
summary: The same lock on Windows - which apps are seen, how they are closed, and how the service runs.
refs:
  - docs/plan.md
  - crates/desktop/src/windows.rs
  - crates/desktop/src/pipe.rs
  - crates/desktop/src/install_windows.rs
related:
  - S-DESK-001
  - S-DESK-002
  - S-DESK-003
  - S-DESK-004
tests:
  - T-DESK-034
  - T-DESK-035
  - T-DESK-036
  - T-DESK-037
  - T-DESK-038
  - T-DESK-039
  - T-DESK-040
  - T-DESK-041
risk: critical
---

## Intent

A lock set up on Windows holds as it does on Linux.

## Rules

- R1 The system shall offer for groups every app with a Start menu shortcut and any open window that has none, each by the file name of its program.
- R2 The rules of S-DESK-001 (R2 to R4, R8) and of S-DESK-002 (R1, R3 to R6, R9) shall hold on Windows.
- R3 When a launcher is blocked, the system shall close or fold what it started too.
- R4 The system shall never close or fold the Windows shell, Settings, the programs Windows needs to run a session, or afe-lock.
- R5 When the user logs in, the installed service shall start without a window, and shall be started again within 10 seconds however it ended.
- R6 The system shall run only one service per user, and the window shall read and change everything through it.
- R7 When the user installs, the system shall add the program, its start at login and its Start menu entry; uninstalling removes them and keeps the data.

## Invariants

- I1 A program is never ended because it was wrongly taken for a child of a blocked one.

## Acceptance

- A1 (R3) Given a game started by a launcher, then it is taken for part of the launcher. [T-DESK-034]
- A2 (R4) Given a group listing the shell and Settings, when the profile is locked, then neither is touched. [T-DESK-035]
- A3 (R6) Given a running service, when another is started, then it ends without touching the data, and requests reach the first. [T-DESK-036]
- A4 (R5) Given a service that ends, then it is started again; one that found another running is not. [T-DESK-037]
- A5 (I1) Given a process whose parent id was given to a newer process, then it is nobody's child. [T-DESK-038]
- A6 (R7) Given an install then an uninstall in temporary folders, then what was added vanishes and the data stays. [T-DESK-039]
- A7 (R1) Given a Start menu shortcut, then its app is offered by the shortcut's name and the file name of its program. [T-DESK-040]
- A8 (R2) Given a real window on Windows, when it is looked at, folded and closed, then it is seen and then gone. [T-DESK-041]

## Decisions

- D1 The window talks to the service over a named pipe of the user.
- D2 A registry `Run` entry starts a small supervisor, which restarts the service; no administrator rights are needed.
- D3 An app is its program's file name, which stays the same across updates.

## Out of scope

- Web apps installed from a browser: they are locked with their browser.
- Programs running with administrator rights: the service cannot close them.
- Proof on a real machine: see the checklist.
