---
code: S-AND-001
title: "Seeing apps on Android"
type: AND
status: approved
summary: Which apps can be picked, which one is in front, and what happens without the accessibility permission.
refs:
  - docs/plan.md
related:
  - S-DESK-001
  - S-CORE-002
  - S-AND-002
tests:
  - T-AND-001
  - T-AND-002
  - T-AND-003
  - T-AND-004
  - T-AND-040
risk: high
---

## Intent

afe-lock can only lock what it can see.

## Rules

- R1 The system shall offer for groups every app that has an icon in the launcher, with its name and icon.
- R2 When an app comes to the front, the system shall see it within 2 seconds.
- R3 While the screen is off or locked, the system shall treat no app as in front, and count no time.
- R4 While the accessibility permission is off, the system shall refuse to set up or start a lock and say how to turn it on.
- R5 The system shall see an app visible in a floating window or split view, whether or not it is in use.

## Acceptance

- A1 (R1) Given installed apps with and without a launcher icon, when apps are listed, then only those with one are offered. [T-AND-001]
- A2 (R2) Given an app that comes to the front, then it is reported in front at the next look. [T-AND-002]
- A3 (R3) Given an app in front, when the screen is turned off, then no time is counted for it. [T-AND-003]
- A4 (R4) Given the permission off, when lock now is asked for, then it is refused and the way to turn it on is given. [T-AND-004]
- A5 (R5) Given a locked app in a floating window over another screen, when the other screen is in use, then the locked app is still seen. [T-AND-040]

## Decisions

- D1 An accessibility service tells which app is in front, as the proof showed.
- D2 An app is its package name.

## Out of scope

- Blocking web sites.
