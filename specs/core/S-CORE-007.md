---
code: S-CORE-007
title: "Open apps: warning, close or fold"
type: CORE
status: implemented
summary: A profile says, group by group, whether a blocked app is closed or folded away and how long it is warned first.
refs:
  - docs/plan.md
  - crates/core/src/model.rs
  - crates/core/src/core.rs
  - crates/core/src/locks.rs
related:
  - S-CORE-001
  - S-CORE-002
  - S-CORE-004
  - S-DESK-002
tests:
  - T-UNIT-012
  - T-UNIT-013
  - T-UNIT-014
  - T-UNIT-074
  - T-UNIT-075
  - T-UNIT-076
  - T-UNIT-077
  - T-UNIT-078
  - T-UNIT-079
  - T-UNIT-118
  - T-UNIT-119
risk: high
---

## Intent

The user chooses, group by group, how hard a lock is on an app that is already open.

## Rules

- R1 For each group of a profile, the system shall keep whether a blocked app is closed (the default) or folded, and a warning of 0 to 10 minutes, 1 by default.
- R2 When a lock starts at once on an open app, the system shall warn it for the warning time before closing or folding it; 0 acts at once.
- R3 When a lock or a daily time is about to start on an open app, the system shall warn it for the warning time before the lock starts.
- R4 When closing an app after a warning, the system shall ask it to close and force it 10 seconds later.
- R5 While an app of a group set to fold is blocked, the system shall fold it away without closing it, each time it comes back.
- R6 When a blocked app is opened during a lock, the system shall close or fold it at once, without warning.
- R9 When an open app joins a lock that is already running (added to one of its groups), the system shall close or fold it at once, without warning.
- R7 If several groups, profiles or sessions hold an open app, the system shall close rather than fold, with the shortest of their warnings.
- R8 If a warning is over 10 minutes, the system shall refuse to save the profile.

## Invariants

- I1 An app that no lock holds is never closed or folded.

## Acceptance

- A1 (R1) Given a group added to a profile, then it closes with a 1 minute warning; saved as fold with 5 minutes, it is read back so. [T-UNIT-074]
- A2 (R2, R4) Given an open app and a 1 minute warning, when lock now starts, then there is a warning, a close request 60 s later and a forced close 10 s after that. [T-UNIT-012]
- A3 (R2) Given a warning of 0, when lock now starts, then the open app is closed at once. [T-UNIT-079]
- A4 (R3) Given an interval starting at 09:00 and an open app, when it is 08:59, then the warning is given and nothing is closed yet. [T-UNIT-014]
- A5 (R3, I1) Given a warning of 5 minutes and an interval starting at 09:00, then at 08:54 there is nothing and at 08:55 the warning. [T-UNIT-075]
- A6 (R5) Given an open app of a fold group, when the lock starts, then after the warning it is folded, never closed, and folded again when it comes back. [T-UNIT-013]
- A7 (R6) Given a running lock, when an app is opened, then it is closed or folded at once with no warning. [T-UNIT-076]
- A8 (R7) Given an app in two locked profiles, one folding with 5 minutes and one closing with 1, then it is closed after 1 minute. [T-UNIT-077]
- A9 (R8) Given a warning of 11 minutes, when the profile is saved, then it is refused. [T-UNIT-078]
- A10 (R9) Given a lock running for a while and another app left open, when the app is added to its group, then it is closed at once with no warning. [T-UNIT-118]
- A11 (R2) Given an open app, when a lock started on the paired device arrives, then it is warned before it is closed. [T-UNIT-119]

## Decisions

- D1 The choice sits in the profile, group by group: Work may fold Chat and close Games, Sleep close both.
- D2 A focus session says its own choice (S-CORE-005).

## Out of scope

- How a platform closes, folds or draws the warning.
