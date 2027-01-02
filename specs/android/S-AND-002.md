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
  - T-AND-023
  - T-AND-024
  - T-AND-027
  - T-AND-030
  - T-AND-033
  - T-AND-034
  - T-AND-039
  - T-AND-040
  - T-AND-041
  - T-AND-042
  - T-AND-043
  - T-GUI-061
  - T-GUI-070
  - T-GUI-131
risk: critical
---

## Intent

A lock acts on the locked app and nothing else, and never traps the user.

## Rules

- R1 When a blocked app comes to the front, the system shall open the block screen over it at once, pressing no key for the user unless it floats (R9).
- R8 When the user leaves a block screen over a blocked app, by its button or by Back, the system shall go to the home screen.
- R2 Over a blocked app the system shall show the block screen with "Not now.", the app's name, the profile's message as quoted text, a ring with the time it is free, one main button "Back to work", and under it "Unlock" with the app's name when the lock has a way out.
- R3 When a lock is about to start on the app in front, the system shall show above it the guard's face (suspicious, then glare from 30 seconds left, then red from 10), the names of the profiles or Focus about to lock it, the time left as minutes and seconds and a close button, with the same width whatever the time; it grows taller rather than cut the names; touches outside it go to the app.
- R6 When the user closes the countdown, the system shall keep it closed as S-DESK-002 R9 does.
- R7 When the user leaves the block screen by any way, the system shall not show it again until a blocked app is opened.
- R4 The system shall treat a group set to fold as set to close, and shall not offer fold on a phone.
- R9 While a locked app is visible in a floating window or split view, the system shall cover it so nothing in it can be seen or touched; a tap on the cover shall bring it forward. When a locked app in a floating window is the one in use, the system shall press Back until the window is gone, then open its block screen; after five presses that leave it there, it shall open the block screen and keep the window covered. An app being warned (R3) is covered when the warning ends.
- R10 While a profile with apps of this phone is within a warning of its set hours, the system shall say in its one notification, without sound, its name and the hour it locks, whatever app is in front.
- R5 The system shall never leave the phone dialer, the home screen, Settings, the keyboard or afe-lock.

## Invariants

- I1 An app that no lock holds is never left.

## Acceptance

- A1 (R1, I1) Given a locked app, when it is opened, then it is left; an app that is not locked stays. [T-AND-005]
- A2 (R2) Given a lock with a message, when a blocked app is opened, then the block screen gives its name, the free time and the message. [T-AND-006]
- A3 (R3) Given a 1 minute warning and the app in front, when lock now starts, then a countdown shows and the app is left when it ends. [T-AND-007]
- A4 (R4) Given a locked app of a fold group, when it is opened, then it is left like any other, and the Blocking step has no fold choice. [T-AND-008, T-GUI-061]
- A5 (R5) Given a group listing the dialer, Settings and afe-lock, when the profile is locked, then none is touched. [T-AND-009]
- A6 (R6) Given a closed countdown of 5 minutes, then it stays closed and comes back for the last minute. [T-AND-023]
- A7 (R7) Given the block screen left with Home, when the app is opened again, then its own screens show. [T-AND-024]
- A8 (R2) Given a phone's block screen, then a ring with the free time stands between the message and "Back to work" at the foot; with no time, there is no ring. [T-GUI-070]
- A9 (R3) Given a countdown of a minute, then its face is suspicious, glare from 30 seconds left and red from 10. [T-AND-027]
- A10 (R3) Given a narrow phone with very large text, when a countdown shows, then it is taller than usual, the profile name on two lines. [T-AND-030]
- A11 (R8) Given a block screen over a locked app, when it is left with its button or with Back, then the home screen shows, not the app. [T-AND-033]
- A12 (R1) Given a locked app already used once, when its icon is tapped again, then the block screen shows and stays. [T-AND-034]
- A13 (R8) Given a block screen, when Back is pressed, then it is left as by its button, not a page hidden under it. [T-GUI-131]
- A14 (R9, I1) Given visible windows of a locked app, a free app and the dialer, then only the locked app is to be covered, and not while it is being warned. [T-AND-039]
- A15 (R9) Given a locked app in a floating window behind another, then a cover lies over its window; when the cover is tapped, the window goes and the block screen shows. [T-AND-040]
- A16 (R9) Given a locked app two screens deep in the floating window in use, then the window is closed and the block screen shows. [T-AND-041]
- A17 (R3) Given set hours about to start and a locked app in front, then the countdown shows and the app is left when they start. [T-AND-042]
- A18 (R10) Given set hours in a minute and no app of the group in front, then the notification says the profile and its hour; before the warning time it does not. [T-AND-043]

## Decisions

- D1 Android cannot close another app: "close" covers it, and leaving the cover goes home.
- D2 The countdown is an accessibility overlay, which needs no further permission; only its own surface takes touches.
- D3 No Back is pressed for a full screen app: Android holds one sent while the app is still starting and hands it to the next screen, which is the block screen, closing it.

- D4 Android lets no app close another's window, but Back closes the floating one in use; OnePlus keeps such a window floating whatever way it is started again. A floating window is narrower and shorter than the screen: split view is as wide or as tall, and is not sent Back.

## Out of scope

- A floating window already shrunk to a thumbnail when a lock starts: OnePlus does not say whose it is, and Back does not reach it. It stays in view; a tap on it leads to the block screen.
- Hard mode: stopping the user from turning the permission off or uninstalling (S-HARD).
