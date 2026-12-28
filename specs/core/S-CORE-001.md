---
code: S-CORE-001
title: "Profiles and groups"
type: CORE
status: implemented
summary: Groups of desktop and phone apps stand on their own; profiles use them and say how they lock and unlock.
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
---

## Intent

The user sorts distracting apps once, then reuses that sorting to lock them.

## Rules

- R1 When a profile is saved, the system shall keep its name, the groups it uses, its lock methods and its unlock settings.
- R2 When a group is saved, the system shall keep its name, its apps (desktop, phone or both) and its daily time if it has one.
- R3 If a profile has no group, or a group has no app, the system shall refuse to save it.
- R4 When an app is in several groups or profiles, the system shall block it while any one of them locks it.
- R5 When a device applies a profile, the system shall block only the apps listed for that device and keep the others unchanged.
- R6 When a profile or group is created, changed or deleted, the system shall keep a stable id, the change time and a deletion marker.
- R7 When a group is saved without any profile, the system shall keep it and block nothing because of it.
- R8 If a group used by a profile is deleted, the system shall refuse.
- R9 When a profile has a message, the system shall give it with every block that profile causes.

## Invariants

- I1 A group has one daily time, counted once, however many profiles use it.

## Acceptance

- A1 (R1, R2) Given a profile with two groups, one holding a desktop app and a phone app, when it is saved and read back, then names, apps, daily time and settings are the same. [T-UNIT-001]
- A2 (R3, I1) Given a profile with no group, or a group with no app, when it is saved, then it is refused and nothing changes. [T-UNIT-002]
- A3 (R4) Given an app in two profiles of which one is locked, when it is opened, then it is blocked. [T-UNIT-003]
- A4 (R5) Given a group with a desktop app and a phone app, when the desktop applies it, then only the desktop app is blocked and the phone app is still listed. [T-UNIT-004]
- A5 (R6) Given a saved group, when it is deleted, then it keeps its id, has a newer change time and is marked deleted. [T-UNIT-005]
- A6 (R7, I1) Given a group in no profile whose time is used up, then its apps open; put in two profiles, it has one daily time. [T-UNIT-042]
- A7 (R8) Given a group used by a profile, when it is deleted, then it is refused and the profile is unchanged. [T-UNIT-043]
- A8 (R9) Given a profile with a message, when one of its apps is blocked, then the message comes with the block; without a message none does. [T-UNIT-064]

## Decisions

- D1 Groups are a shared library: a profile uses one or more, a group may serve several profiles or none. The daily time is the group's, the unlock settings are the profile's.
- D2 A profile's message can be changed at any time, locked or not: it neither tightens nor loosens a lock.

## Out of scope

- How a device finds its installed apps.
- Sending profiles between devices.
