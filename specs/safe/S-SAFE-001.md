---
code: S-SAFE-001
title: "Nothing stays locked for ever"
type: SAFE
status: implemented
summary: Protected apps are never blocked, no schedule covers the whole week, every lock has an end.
refs:
  - docs/plan.md
  - crates/core/src/edit.rs
  - crates/core/src/core.rs
related:
  - S-CORE-002
  - S-CORE-003
tests:
  - T-UNIT-031
  - T-UNIT-032
  - T-UNIT-033
  - T-UNIT-034
  - T-UNIT-035
  - T-UNIT-036
  - T-UNIT-053
  - T-UNIT-054
risk: critical
---

## Intent

A mistake in a profile must never cost the user their phone or computer.

## Rules

- R1 The system shall never block the phone dialer, the home screen or desktop shell, the system settings or afe-lock itself, whatever a group lists.
- R2 If saving a change would leave an app without one free hour in the week across all intervals that hold it, the system shall refuse it and say why.
- R3 If lock now is started without a duration that ends, the system shall refuse it.
- R4 If a daily time of a group or an app is under 1 minute or over 24 hours, the system shall refuse it.
- R5 When the user enables a method that needs an object (printed code, barcode, NFC tag), the system shall warn that losing it can stop them unlocking.
- R6 When asked about a blocked app, the system shall give the time at which it will be free.
- R7 If lock now or a focus session longer than 24 hours is requested, the system shall start it only after the user confirms.
- R8 If a one-off interval does not end after it starts, the system shall refuse it.

## Invariants

- I1 No combination of profiles blocks an app with no end.

## Acceptance

- A1 (R1) Given a group listing the dialer and afe-lock, when the profile is locked, then both open. [T-UNIT-031]
- A2 (R2, I1) Given one profile locking an app on weekdays all day, when a second locks it all weekend, then the second is refused. [T-UNIT-032]
- A3 (R3) Given lock now with no duration or a zero one, then it is refused. [T-UNIT-033]
- A4 (R4) Given a daily time of 0 or of 25 hours, for a group or an app, when it is saved, then it is refused. [T-UNIT-034]
- A5 (R5) Given a profile, when the barcode method is enabled, then the warning is returned; the wait method returns none. [T-UNIT-035]
- A6 (R6) Given an app blocked by two locks, when asked, then the later end is given. [T-UNIT-036]
- A7 (R7) Given a lock now or a focus session of 25 hours, when it is not confirmed nothing starts, and when confirmed it starts. [T-UNIT-053]
- A8 (R8) Given a one-off interval that ends before it starts, when it is saved, then it is refused. [T-UNIT-054]

## Decisions

- D1 A free hour per week is the smallest gap that counts as not 24/7.
- D2 Lock now has no maximum length.

## Out of scope

- Which app is the dialer, shell or settings on a given device.
