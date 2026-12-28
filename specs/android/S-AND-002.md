---
code: S-AND-002
title: "Blocking on Android"
type: AND
status: approved
summary: How a locked app is left, the block screen and warning, and what is never touched.
refs:
  - docs/plan.md
related:
  - S-CORE-007
  - S-SAFE-001
  - S-AND-001
tests:
  - T-AND-005
  - T-AND-006
  - T-AND-007
  - T-AND-008
  - T-AND-009
  - T-GUI-061
risk: critical
---

## Intent

A lock acts on the locked app and nothing else, and never traps the user.

## Rules

- R1 When a blocked app comes to the front, the system shall go back, and go to the home screen only if the app is still in front a moment later.
- R2 When the system has left a blocked app, it shall show the block screen with the app's name, when it is free and the profile's message, and "Unlock..." when the lock has a way out.
- R3 When a lock is about to start on the app in front, the system shall show a countdown above it that does not take touches.
- R4 The system shall treat a group set to fold as set to close, and shall not offer fold on a phone.
- R5 The system shall never leave the phone dialer, the home screen, Settings, the keyboard or afe-lock.

## Invariants

- I1 An app that no lock holds is never left.

## Acceptance

- A1 (R1, I1) Given a locked app, when it is opened, then it is left; an app that is not locked stays. [T-AND-005]
- A2 (R2) Given a lock with a message, when a blocked app is opened, then the block screen gives its name, the free time and the message. [T-AND-006]
- A3 (R3) Given a 1 minute warning and the app in front, when lock now starts, then a countdown shows and the app is left when it ends. [T-AND-007]
- A4 (R4) Given a locked app of a fold group, when it is opened, then it is left like any other, and the Blocking step has no fold choice. [T-AND-008, T-GUI-061]
- A5 (R5) Given a group listing the dialer, Settings and afe-lock, when the profile is locked, then none is touched. [T-AND-009]

## Decisions

- D1 Android cannot close another app: "close" leaves it.
- D2 The countdown is an accessibility overlay, which needs no further permission.

## Out of scope

- Hard mode: stopping the user from turning the permission off or uninstalling (S-HARD).
