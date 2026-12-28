---
code: S-AND-003
title: "Staying on, on Android"
type: AND
status: approved
summary: Locks go on with the app closed and after a restart; the data is kept; permissions are asked with their reason.
refs:
  - docs/plan.md
related:
  - S-DESK-003
  - S-SAFE-002
  - S-UI-002
tests:
  - T-AND-010
  - T-AND-011
  - T-AND-012
risk: critical
---

## Intent

A blocker that stops when its screen closes blocks nothing.

## Rules

- R1 Locks and counting shall go on with the app closed and after the phone restarts, without the user opening it.
- R2 The system shall keep its data as on a computer (S-DESK-003).
- R3 At first use the system shall ask for each permission it needs, one at a time, saying why: accessibility, then no battery limit, then notifications.

## Acceptance

- A1 (R1) Given a running lock, when the phone is restarted and the app not opened, then the locked app is still left. [T-AND-010]
- A2 (R2) Given groups, a profile and a running lock, when the process is killed, then all are back. [T-AND-011]
- A3 (R3) Given a first start, then each permission is asked with its reason, and a refused one is asked again from Settings. [T-AND-012]

## Decisions

- D1 The app is Tauri with the GPUI screens, as proven; the screens and the service code are those of the computer.

## Out of scope

- Pairing with a computer (S-SYNC).
- Phone makers that kill background apps: checked on the owner's phone.
