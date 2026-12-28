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
---

## Intent

A lock is worth nothing if the profile behind it can be weakened while it runs.

## Rules

- R1 While a profile is locked, the system shall accept added apps, groups and intervals, a longer interval or lock now, a lower daily time, a change from fold to close, a shorter warning and a change from Medium to Hard.
- R2 While a profile is locked, the system shall refuse removed apps, groups or intervals, a shorter lock, a higher daily time, close to fold, a longer warning, Hard to Medium and deletion.
- R3 While a profile is locked, the system shall refuse any change to its unlock settings.
- R4 While any profile is locked, or a focus session that needs a method to stop is running, the system shall refuse to register, replace or remove a printed code, barcode or NFC tag.
- R5 While a profile is unlocked for some minutes, the system shall treat it as locked for changes.
- R6 When no lock applies to a profile any more, the system shall accept every change.
- R7 While a profile that uses a group is locked, the system shall apply these refusals to that group's apps and daily time.

## Acceptance

- A1 (R1) Given a locked profile, when each stricter change is made, then it is saved and applies at once. [T-UNIT-025]
- A2 (R2) Given a locked profile, when each looser change is tried, then it is refused and nothing changes. [T-UNIT-026]
- A3 (R3) Given a locked profile, when the wait minutes, methods, unlock minutes, emergency switch is changed, then it is refused. [T-UNIT-027]
- A4 (R4) Given one locked profile, when a new barcode is registered, then it is refused and the old one still works. [T-UNIT-028]
- A5 (R5) Given a profile unlocked for 15 minutes, when it is deleted, then it is refused. [T-UNIT-029]
- A6 (R6) Given a profile unlocked until the next lock period, when an app is removed, then it is saved. [T-UNIT-030]
- A7 (R7) Given a group shared with a locked profile, when an app is removed from it on the group screen, then it is refused. [T-UNIT-045]
- A8 (R4) Given a session stopped by barcode, when a new barcode is registered or the old one removed, then it is refused until the session ends. [T-UNIT-073]
- A9 (R1, R2, R7) Given a locked profile's group, when it goes from close to fold or gets a longer warning it is refused; the other way is saved. [T-UNIT-080]

## Decisions

- D1 Stricter changes stay allowed so that a forgotten app can be added during a lock.
- D2 With no lock applying, a looser change takes effect at once, even if daily time was already used that day.

## Out of scope

- Which button or screen reports a refusal.
