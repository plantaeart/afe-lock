---
code: S-SYNC-002
title: "Sharing setup and locks"
type: SYNC
status: approved
summary: Paired devices share profiles, groups, time used and locks, and never loosen a lock by doing so.
refs:
  - docs/plan.md
  - crates/core/src/share.rs
  - crates/desktop/src/peers.rs
related:
  - S-SYNC-001
  - S-CORE-004
  - S-CORE-005
  - S-CORE-006
tests:
  - T-UNIT-097
  - T-UNIT-098
  - T-UNIT-099
  - T-UNIT-100
  - T-UNIT-101
  - T-UNIT-102
  - T-UNIT-103
  - T-UNIT-104
  - T-UNIT-105
  - T-DESK-049
  - T-GUI-083
  - T-GUI-084
  - T-AND-031
risk: critical
---

## Intent

A profile made once blocks on every device of the user, and a lock holds on all of them.

## Rules

- R1 While two paired devices reach each other, the system shall give each the other's groups, profiles, saved Focus, unlock object fingerprints and app list, and keep the newer change of each.
- R2 If a change from the other device would loosen what is locked here (S-CORE-004), the system shall keep its own version, and take the change once unlocked.
- R3 The system shall count time used on either device against the same daily time, and keep the later emergency use.
- R4 When lock now starts on one device, the system shall lock the same profile on the other for the same time left.
- R5 When a lock is opened on one device, the system shall open it the same way on the other, if it was locked there then and the profile's unlock settings are the same.
- R6 When a Focus starts for the other device or both, the system shall run it there, and stopping it shall stop it on both.
- R7 When a new device pairs, the system shall give it all of this, running locks included.
- R8 While apps are chosen for a group, the system shall also list the apps of each paired device, marked with its name.
- R9 When a Focus is set up with a paired device, the system shall let the user choose this device, the others or both, with both chosen first.

## Invariants

- I1 Sharing never ends or loosens a lock, except by passing on an unlock made by the rules.
- I2 What is received twice is done once.

## Acceptance

- A1 (R1) Given two devices each with its own groups and profiles, when they exchange, then both have all of them. [T-UNIT-097]
- A2 (R1) Given a record edited on both, one device's clock behind, when they exchange, then both keep the edit made after seeing the other. [T-UNIT-098]
- A3 (R2, I1) Given a locked profile, when the other device has removed an app, deleted it or changed its unlock settings, then it stays; once unlocked the change is taken. [T-UNIT-099]
- A4 (R3) Given time used on each of two devices, when they exchange, then the daily time is what is left after both, and an emergency unlock used on one is used on both. [T-UNIT-100]
- A5 (R4, I2) Given a lock now on one, when exchanged the other locks for the time left; unlocked there, another exchange does not lock it again. [T-UNIT-101]
- A6 (R5) Given both locked, when one is unlocked and they exchange, then the other opens too. [T-UNIT-102]
- A7 (R5, I1) Given a lock that began after the unlock, or other unlock settings, when exchanged, then it holds. [T-UNIT-103]
- A8 (R6) Given a Focus for both or for the other, when exchanged it runs as chosen; stopped on one, it stops on both. [T-UNIT-104]
- A9 (R7) Given a new device, when it exchanges, then it has the whole setup, the time used and the running lock now. [T-UNIT-105]
- A10 (R1) Given two services, when one saves a group and they exchange, then the other has it, and nothing is sent again while nothing changes. [T-DESK-049]
- A11 (R8) Given a paired phone, when a group's apps are chosen, then its apps are listed with its name, and saving keeps both. [T-GUI-083]
- A12 (R9) Given a paired device, when a Focus is set up, then where it blocks can be chosen; without one it is not asked. [T-GUI-084]
- A13 (R1, R4) Given the virtual phone paired with a computer that runs a lock now, then the phone leaves the locked app. [T-AND-031]

## Decisions

- D1 Each action on a lock has an id and is applied once, so that nothing comes back to undo a later one.
- D2 Times travel as time passed since, never as clock readings: a wrong clock changes nothing.
- D3 An edit is always dated after what it replaces, whatever the clock says.
- D4 Unlock object codes only ever travel as fingerprints (S-CORE-006 D1).

## Out of scope

- Unlocking the computer's lock from the phone when the computer is off.
- Waits in progress: each device runs its own.
