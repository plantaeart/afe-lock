---
code: S-CORE-004
title: "Changes while a profile is locked"
type: CORE
status: implemented
summary: A locked profile can only be made stricter; its unlock settings are frozen.
refs:
  - docs/plan.md
  - crates/core/src/edit.rs
related:
  - S-CORE-002
  - S-CORE-003
  - S-CORE-007
tests:
  - T-UNIT-025
  - T-UNIT-026
  - T-UNIT-027
  - T-UNIT-028
  - T-UNIT-029
  - T-UNIT-030
  - T-UNIT-045
  - T-UNIT-073
  - T-UNIT-080
  - T-UNIT-084
  - T-UNIT-088
  - T-UNIT-094
---

## Intent

A lock is worth nothing if the profile behind it can be weakened while it runs.

## Rules

- R1 While a profile is locked, the system shall accept added apps, groups and intervals, a longer interval or lock now, a change from Medium to Hard, for a group or an app in it a lower or new daily time, added days of a Daily time profile, and for a group fold to close and a shorter warning.
- R2 While a profile is locked, the system shall refuse removed apps, groups or intervals, a shorter lock, Hard to Medium, deletion, for a group or an app in it a higher or removed daily time, removed days, a change of type, and for a group close to fold and a longer warning.
- R3 While a profile is locked, the system shall refuse any change to its unlock settings.
- R4 While any profile is locked, or a focus session that needs a method to stop is running, the system shall refuse to register, replace or remove a printed code, barcode or NFC tag.
- R5 While something holds a profile that is unlockable or open for some minutes, the system shall treat it as locked for changes.
- R6 When no lock applies to a profile any more, or it is off, the system shall accept every change.
- R7 While a profile that uses a group is locked, the system shall refuse to remove apps from that group.

## Acceptance

- A1 (R1) Given a locked profile, when each stricter change is made, then it is saved and applies at once. [T-UNIT-025]
- A2 (R2) Given a locked profile, when each looser change is tried, then it is refused and nothing changes. [T-UNIT-026]
- A3 (R3) Given a locked profile, when the wait minutes, methods, confirm minutes or emergency switch is changed, then it is refused. [T-UNIT-027]
- A4 (R4) Given one locked profile, when a new barcode is registered, then it is refused and the old one still works. [T-UNIT-028]
- A5 (R5) Given a profile open for 15 minutes, when it is deleted, then it is refused. [T-UNIT-029]
- A6 (R6) Given a profile turned off, when an app is removed, then it is saved. [T-UNIT-030]
- A7 (R7) Given a group shared with a locked profile, when an app is removed from it on the group screen, then it is refused. [T-UNIT-045]
- A8 (R4) Given a session stopped by barcode, when a new barcode is registered or the old one removed, then it is refused until the session ends. [T-UNIT-073]
- A9 (R1, R2) Given a locked profile, when a group in it goes from close to fold, gets a longer warning or more daily time, it is refused; the other way is saved. [T-UNIT-080]
- A10 (R2) Given a group two profiles give a daily time, one locked, when the other raises or drops its lower time, it is refused. [T-UNIT-084]
- A11 (R1, R2) Given a locked profile, when an app of it gets a daily time or a lower one it is saved, and a higher or removed one is refused. [T-UNIT-088]
- A12 (R1, R2) Given a locked Daily time profile, when a day is added it is saved; a removed day or a change of type is refused. [T-UNIT-094]

## Decisions

- D1 Stricter changes stay allowed so that a forgotten app can be added during a lock.
- D2 With no lock applying, a looser change takes effect at once, even if daily time was already used that day.

## Out of scope

- Which button or screen reports a refusal.
