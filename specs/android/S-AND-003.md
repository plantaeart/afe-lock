---
code: S-AND-003
title: "Staying on, on Android"
type: AND
status: approved
summary: Locks go on with the app closed and after a restart; the data is kept; nothing is watched while the screen is off.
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
  - T-AND-022
  - T-GUI-081
  - T-AND-032
  - T-AND-038
risk: critical
---

## Intent

A blocker that stops when its screen closes blocks nothing.

## Rules

- R1 Locks and counting shall go on with the app closed and after the phone restarts, without the user opening it.
- R2 The system shall keep its data as on a computer (S-DESK-003).
- R3 At first use the system shall show what it needs and why (S-AND-005).
- R4 While the screen is off, the system shall not look at the apps.
- R5 While its own screens are not in front, the system shall not redraw them or ask its service for news for them.
- R6 If Android replaces the app's screen while the app is starting, as it can right after an update, the system shall show the app in the new one.
- R7 While a lock runs, the system shall hold a foreground service, with its one notification.
- R8 If the system kills afe-lock while a lock runs, the system shall be blocking again within 10 seconds of the phone being used.

## Acceptance

- A1 (R1) Given a running lock, when the phone is restarted and the app not opened, then the locked app is still left. [T-AND-010]
- A2 (R2) Given groups, a profile and a running lock, when the process is killed, then all are back. [T-AND-011]
- A3 (R3) Given a first start, then the list of what is needed is shown, and it is reachable again from Settings. [T-AND-012]
- A4 (R4) Given a running lock and the screen off for a minute, then nothing is looked at; with the screen on, the locked app is left again. [T-AND-022]
- A5 (R5) Given a phone's screens left, when time passes, then they stay as they were; back in front, they are up to date. [T-GUI-081]
- A6 (R6) Given an app just updated and opened twice at once, then it shows its screens and does not crash. [T-AND-032]
- A7 (R8) Given a running lock, when the process is killed four times in a row, then each time it runs again within 10 seconds without being opened, and the locked app is left. [T-AND-038]
- A8 (R7) Given a running lock, then the service is in the foreground; once the lock ends, it is not. [T-AND-038]

## Decisions

- D1 The app is Tauri with the GPUI screens, as proven; the screens and the service code are those of the computer.
- D2 Android waits about four times longer before each restart of a killed service (1, 4, 16, 64 seconds), but restarts it at once when its process starts: an alarm set a few seconds ahead, pushed back while afe-lock lives, starts the process after a kill. The alarm does not wake a sleeping phone.

## Out of scope

- Pairing with a computer (S-SYNC).
- Phone makers that kill background apps: checked on the owner's phone.
