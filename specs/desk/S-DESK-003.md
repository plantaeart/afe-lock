---
code: S-DESK-003
title: "Saving on the computer"
type: DESK
status: implemented
summary: Everything set up and every running lock is kept in SQLite and restored at start.
refs:
  - docs/plan.md
  - crates/desktop/src/store.rs
related:
  - S-SAFE-002
  - S-CORE-006
  - S-DESK-004
tests:
  - T-DESK-017
  - T-DESK-018
  - T-DESK-019
  - T-DESK-020
  - T-DESK-021
  - T-DESK-022
  - T-DESK-023
  - T-DESK-032
  - T-DESK-042
risk: critical
---

## Intent

A lock must not end because the computer or the program restarted.

## Rules

- R1 The system shall keep everything set up, the chosen theme, mode and app list view, and every running lock, wait, used time and emergency use, in a SQLite database in the user's data folder.
- R2 When something is set up, locked or unlocked, the system shall save it before saying it is done.
- R3 While time is being counted, the system shall save it at least every 10 seconds.
- R4 When the system starts, it shall restore what was saved before acting on any app.
- R5 If the database cannot be read, the system shall use the copy made at the last change of a profile, group or lock, keep the damaged file and say so.
- R6 If neither can be read, the system shall start with nothing set up, keep both files and say so.
- R7 If saving fails, the system shall keep blocking, say so and try again.
- R8 The system shall give each new group, profile and Focus an id that no saved one has, so that one made after a restart never replaces another.
- R9 While there is nothing new to keep, the system shall write at most once a minute, only to keep the time it last saw.

## Invariants

- I1 A save cut short never leaves half of a change.

## Acceptance

- A1 (R1, R4) Given groups, a profile and a running lock, when the program is started again, then all are back and the app is still blocked. [T-DESK-017]
- A2 (R2) Given a lock that was just started, when the program is killed at once, then the lock is there at the next start. [T-DESK-018]
- A3 (R3) Given a counted app, when the program is killed, then at most 10 seconds of its time are missing. [T-DESK-019]
- A4 (R5) Given a damaged database with a good copy, when the program starts, then the locks come back, the damaged file is kept and it is reported. [T-DESK-020]
- A5 (R6) Given a damaged database and copy, then nothing is blocked, both files remain and it is reported. [T-DESK-021]
- A6 (R7) Given a folder that cannot be written, when a lock is running, then it holds and the failure is reported; once writable it is saved. [T-DESK-022]
- A7 (I1) Given a save that is interrupted, when read again, then the data is as before that save. [T-DESK-023]
- A8 (R8) Given a saved group, when the program is started again and another is added, then both are there. [T-DESK-032]
- A9 (R9) Given a running lock and nothing counted, when three minutes pass, then the data is written about once a minute. [T-DESK-042]

## Decisions

- D1 SQLite, as planned: one table per kind of item, each item with its id, change time and deletion mark, ready for sync.

## Out of scope

- Encrypting the database.
- Sharing it between devices.
