---
code: S-CORE-001
title: "Profiles and groups"
type: CORE
status: implemented
summary: Groups are sets of apps with an icon; profiles use them and say how each one locks and how to unlock.
refs:
  - docs/plan.md
  - crates/core/src/model.rs
  - crates/core/src/edit.rs
related:
  - S-CORE-002
  - S-CORE-003
tests:
  - T-UNIT-001
  - T-UNIT-002
  - T-UNIT-003
  - T-UNIT-004
  - T-UNIT-005
  - T-UNIT-042
  - T-UNIT-043
  - T-UNIT-064
  - T-UNIT-081
  - T-UNIT-093
  - T-UNIT-096
---

## Intent

The user sorts distracting apps once, then reuses that sorting to lock them.

## Rules

- R1 When a profile is saved, the system shall keep its name, its icon, its type (Schedule, or Daily time with its days), its unlock settings and, for each group it uses, how that group locks: close or fold, warning, daily time and any daily time of its own for an app of the group.
- R2 When a group is saved, the system shall keep its name, its icon (one of 20) and its apps (desktop, phone or both).
- R3 If a profile has no group, or a group has no app, the system shall refuse to save it.
- R4 When an app is in several groups or profiles, the system shall block it while any one of them locks it.
- R5 When a device applies a profile, the system shall block only the apps listed for that device and keep the others unchanged.
- R6 When a profile or group is created, changed or deleted, the system shall keep a stable id, the change time and a deletion marker.
- R7 When a group is saved without any profile, the system shall keep it and block nothing because of it.
- R8 If a group used by a profile is deleted, the system shall refuse.
- R9 When a profile has a message, the system shall give it with every block that profile causes.
- R10 If a Daily time profile has a group with no daily time, or an interval, or a Schedule profile has a daily time, the system shall refuse to save it.
- R11 When a profile saved before the two types is read, the system shall make it a Daily time profile of every day if it has daily times and no interval, else a Schedule profile without daily times.

## Invariants

- I1 Time spent on a group is counted once a day, however many profiles use it.

## Acceptance

- A1 (R1, R2) Given a profile with two groups, one holding a desktop app and a phone app, when both are saved and read back, then names, icons, apps and how each group locks are the same. [T-UNIT-001]
- A2 (R3, I1) Given a profile with no group, or a group with no app, when it is saved, then it is refused and nothing changes. [T-UNIT-002]
- A3 (R4) Given an app in two profiles of which one is locked, when it is opened, then it is blocked. [T-UNIT-003]
- A4 (R5) Given a group with a desktop app and a phone app, when the desktop applies it, then only the desktop app is blocked and the phone app is still listed. [T-UNIT-004]
- A5 (R6) Given a saved group, when it is deleted, then it keeps its id, has a newer change time and is marked deleted. [T-UNIT-005]
- A6 (R7, I1) Given a group in no profile, then its apps open however long they were used; put in two profiles, its time is counted once. [T-UNIT-042]
- A7 (R8) Given a group used by a profile, when it is deleted, then it is refused and the profile is unchanged. [T-UNIT-043]
- A8 (R9) Given a profile with a message, when one of its apps is blocked, then the message comes with the block; without a message none does. [T-UNIT-064]
- A9 (R2) Given a group with an icon outside the 20, when saved, then it is refused; one of them is kept. [T-UNIT-081]
- A10 (R10) Given a Daily time profile with a group without a time or with an interval, or a Schedule profile with a daily time, when saved, then it is refused. [T-UNIT-093]
- A11 (R11) Given old profiles with daily times only and with both, when read, then the first is Daily time every day and the second Schedule without daily times. [T-UNIT-096]

## Decisions

- D1 A group is only a set of apps to reuse; everything about blocking belongs to the profile that uses it.
- D2 A profile's message can be changed at any time, locked or not: it neither tightens nor loosens a lock.

## Out of scope

- How a device finds its installed apps.
- Sending profiles between devices.
