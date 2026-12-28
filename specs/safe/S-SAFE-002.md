---
code: S-SAFE-002
title: "Restarts and clock changes never skip a lock"
type: SAFE
status: implemented
summary: Locks, used time and waits survive restarts and ignore clock and time zone tricks.
refs:
  - docs/plan.md
  - crates/core/src/core.rs
related:
  - S-CORE-002
  - S-CORE-003
tests:
  - T-UNIT-037
  - T-UNIT-038
  - T-UNIT-039
  - T-UNIT-040
  - T-UNIT-041
risk: critical
---

## Intent

Rebooting or moving the clock is the first thing anyone tries to get round a blocker.

## Rules

- R1 When afe-lock or the device restarts, the system shall keep every lock, used daily time, pending wait and emergency use.
- R2 If the device clock is set forward or back while a lock or a wait runs, the system shall still make it last its real duration.
- R3 If the clock reads earlier after a restart than the last time afe-lock saw, the system shall take that last time as now.
- R4 The system shall reset daily time at most once per calendar date.
- R5 When the time zone changes, the system shall keep the end of a running lock, and use the new local time for later intervals and midnights.

## Invariants

- I1 Restarting never ends a lock early.

## Acceptance

- A1 (R1, I1) Given a lock, used time, a pending wait and a used emergency unlock, when the state is saved and loaded again, then all are unchanged. [T-UNIT-037]
- A2 (R2) Given a 1 hour lock and a 10 minute wait, when the clock jumps forward 2 hours, then both keep their remaining real time. [T-UNIT-038]
- A3 (R3) Given a last seen time of 15:00, when after a restart the clock reads 09:00, then locks are judged at 15:00. [T-UNIT-039]
- A4 (R4) Given a reset for a date, when the clock is set back and reaches that midnight again, then used time is not reset. [T-UNIT-040]
- A5 (R5) Given a running lock ending in 1 hour, when the time zone moves 3 hours, then it still ends in 1 hour. [T-UNIT-041]

## Decisions

- D1 The core is given both the wall clock and a count of real time passed; it never reads them itself.

## Out of scope

- A clock moved forward while the device is off: nothing offline can detect it.
