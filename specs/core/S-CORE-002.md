---
code: S-CORE-002
title: "When apps are locked"
type: CORE
status: implemented
summary: Interval, one-off interval, lock now and daily time for a group or an app.
refs:
  - docs/plan.md
  - crates/core/src/locks.rs
  - crates/core/src/core.rs
related:
  - S-CORE-001
  - S-CORE-003
  - S-CORE-007
tests:
  - T-UNIT-006
  - T-UNIT-007
  - T-UNIT-008
  - T-UNIT-009
  - T-UNIT-010
  - T-UNIT-011
  - T-UNIT-052
  - T-UNIT-082
  - T-UNIT-085
  - T-UNIT-086
  - T-UNIT-092
---

## Intent

Apps are closed to the user at chosen hours or dates, on demand, or once enough time was spent on them.

## Rules

- R1 While the local time is inside an interval of a profile (chosen weekdays, from a start time to an end time), the system shall block every app of every group of that profile.
- R2 If an interval ends earlier in the day than it starts, the system shall run it into the next day.
- R3 When the user starts lock now on a profile for a duration, the system shall block all its apps until that duration has passed.
- R4 While an app of a group that a profile gives a daily time is in front, the system shall count that time against the group, from every device together.
- R5 When a group has been used as long as the daily time a Daily time profile gives it, on one of that profile's days, the system shall block its apps until the next local midnight.
- R6 When several locks apply to an app, the system shall keep it blocked until the last one ends.
- R10 While the date and time are inside a one-off interval of a profile (a start and an end with their dates), the system shall block all its apps.
- R11 If several profiles whose days include today give a group or an app a daily time, the system shall apply the lowest.
- R12 While an app that a profile gives a daily time of its own is in front, the system shall count that time against the app as well as against its group.
- R13 When an app has been used as long as a profile's daily time for it, the system shall block that app alone until the next local midnight.

## Invariants

- I1 Time is never counted while the app is not in front or the screen is locked.

## Acceptance

- A1 (R1) Given an interval Monday 09:00 to 12:00, when an app of the profile is opened Monday at 10:00, then it is blocked; at 12:00 it is free. [T-UNIT-006]
- A2 (R2) Given an interval Monday 22:00 to 07:00, when the app is opened Tuesday at 06:00, then it is blocked. [T-UNIT-007]
- A3 (R3) Given lock now for 30 minutes, when 29 minutes have passed the app is blocked, and at 30 minutes it is free. [T-UNIT-008]
- A4 (R4, I1) Given a profile giving a group 30 minutes, when the phone uses 20 and the desktop 5, then 5 remain; time in the background or on a locked screen adds nothing. [T-UNIT-009]
- A5 (R5) Given a group with no time left and a second group with time left, then only the first group is blocked, until local midnight. [T-UNIT-010]
- A6 (R6) Given an interval ending at 12:00 and a lock now ending at 13:00, when it is 12:30, then the app is still blocked. [T-UNIT-011]
- A10 (R10) Given a one-off interval from 3 January 09:00 to 10 January 18:00, when an app is opened on 5 January it is blocked, and on 11 January it is free. [T-UNIT-052]
- A11 (R11) Given a group with 30 minutes in one profile and 45 in another, then it is blocked at 30. [T-UNIT-082]
- A12 (R12, R13) Given a group with 1 hour and one of its apps with 30 minutes, when that app is used 30 minutes it alone is blocked, and after 30 more minutes of another app the group is. [T-UNIT-085]
- A13 (R11) Given an app with 30 minutes in one profile and 45 in another, then it is blocked at 30. [T-UNIT-086]
- A14 (R5, R11) Given 30 minutes on weekends and 60 every day, then on Monday the group is blocked at 60 and on Saturday at 30; weekend time alone never blocks on Monday. [T-UNIT-092]

## Decisions

- D1 Time used on two devices at once is added up.
- D2 A device that is offline counts on its own, so a shared time can be exceeded until it syncs.
- D3 A daily time belongs to a Daily time profile and limits only its days; a Schedule profile's hours lock whatever time is left. Both can hold the same group.

## Out of scope

- What happens to an app that is already open (S-CORE-007).
- How a device detects, closes or folds an app.
