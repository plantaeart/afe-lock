---
code: S-CORE-002
title: "When apps are locked"
type: CORE
status: implemented
summary: Interval, lock now and daily group time; what happens to an app that is already open.
refs:
  - docs/plan.md
  - crates/core/src/locks.rs
  - crates/core/src/core.rs
related:
  - S-CORE-001
  - S-CORE-003
tests:
  - T-UNIT-006
  - T-UNIT-007
  - T-UNIT-008
  - T-UNIT-009
  - T-UNIT-010
  - T-UNIT-011
  - T-UNIT-012
  - T-UNIT-013
  - T-UNIT-014
  - T-UNIT-052
---

## Intent

Apps are closed to the user at chosen hours or dates, on demand, or once enough time was spent on them.

## Rules

- R1 While the local time is inside an interval of a profile (chosen weekdays, from a start time to an end time), the system shall block every app of every group of that profile.
- R2 If an interval ends earlier in the day than it starts, the system shall run it into the next day.
- R3 When the user starts lock now on a profile for a duration, the system shall block all its apps until that duration has passed.
- R4 While an app of a group with a daily time is in front, the system shall count that time against the group, from every device together.
- R5 When a group's daily time is used up, the system shall block the apps of that group until the next local midnight.
- R6 When several locks apply to an app, the system shall keep it blocked until the last one ends.
- R7 If a blocked app is open and the profile says warn then close (the default), the system shall warn, ask it to close after 60 s and force it 10 s later.
- R8 If a blocked app is open and the profile says close now or cover, the system shall close it at once, or cover it without closing it.
- R9 When a lock or a group's daily time is about to end an open app, the system shall give the 60 s warning before the lock starts.
- R10 While the date and time are inside a one-off interval of a profile (a start and an end with their dates), the system shall block all its apps.

## Invariants

- I1 Time is never counted while the app is not in front or the screen is locked.

## Acceptance

- A1 (R1) Given an interval Monday 09:00 to 12:00, when an app of the profile is opened Monday at 10:00, then it is blocked; at 12:00 it is free. [T-UNIT-006]
- A2 (R2) Given an interval Monday 22:00 to 07:00, when the app is opened Tuesday at 06:00, then it is blocked. [T-UNIT-007]
- A3 (R3) Given lock now for 30 minutes, when 29 minutes have passed the app is blocked, and at 30 minutes it is free. [T-UNIT-008]
- A4 (R4, I1) Given a group with 30 minutes, when the phone uses 20 and the desktop 5, then 5 remain; time in the background or on a locked screen adds nothing. [T-UNIT-009]
- A5 (R5) Given a group with no time left and a second group with time left, then only the first group is blocked, until local midnight. [T-UNIT-010]
- A6 (R6) Given an interval ending at 12:00 and a lock now ending at 13:00, when it is 12:30, then the app is still blocked. [T-UNIT-011]
- A7 (R7) Given an open app and warn then close, when a lock now starts, then there is a warning, a close request 60 s later and a forced close 10 s after that. [T-UNIT-012]
- A8 (R8) Given an open app, when a lock starts with close now, then it is closed; with cover, it is covered and still running. [T-UNIT-013]
- A9 (R9) Given an interval starting at 09:00 and an open app, when it is 08:59, then the warning is given and nothing is closed yet. [T-UNIT-014]
- A10 (R10) Given a one-off interval from 3 January 09:00 to 10 January 18:00, when an app is opened on 5 January it is blocked, and on 11 January it is free. [T-UNIT-052]

## Decisions

- D1 Time used on two devices at once is added up.
- D2 A device that is offline counts on its own, so a shared time can be exceeded until it syncs.

## Out of scope

- How a device detects, closes or covers an app.
