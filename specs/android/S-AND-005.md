---
code: S-AND-005
title: "What the phone needs to work"
type: AND
status: approved
summary: One screen showing what afe-lock needs, what is on or off, and how to turn it on for each phone brand.
refs:
  - docs/plan.md
related:
  - S-AND-001
  - S-AND-003
tests:
  - T-AND-018
  - T-AND-019
  - T-AND-020
  - T-AND-021
  - T-AND-025
  - T-AND-026
  - T-AND-028
  - T-AND-029
  - T-GUI-118
  - T-AND-035
  - T-AND-037
risk: critical
---

## Intent

A user sees at a glance whether locks will hold, and fixes what is missing without knowing Android's settings.

## Rules

- R1 At first use the system shall show one screen listing all it needs, each marked on (green, with a tick), off (red, with a mark) or to check: the accessibility service, then no battery limit, then what the phone's brand adds.
- R2 When the screen comes back to the front, the system shall read each state again.
- R3 When an item is tapped, the system shall show the steps for this phone's brand and Android version, and a button that opens the setting.
- R4 Where the brand or version has no tested steps, the system shall show general ones and say they are general.
- R5 The system shall mark each item from what the phone says, never from what the user says.
- R8 Where the brand has a switch of its own that no app can read, the system shall mark "Starts by itself" on when the phone started afe-lock at its last restart, off when it restarted without doing so or put afe-lock to sleep, and to check when it has not restarted since afe-lock was installed.
- R9 If the accessibility service is turned on but not running, or the phone restricts afe-lock in the background, the system shall mark that item off.
- R10 While nothing is off, the system shall not open the list by itself.
- R6 While a required item is off, the system shall say on Home that blocking is off and open this screen from there; the screen stays reachable from Settings.
- R7 The system shall ask for the camera or NFC only when a barcode or a tag is registered or used.
- R11 Beside the button in Settings that opens the list, the system shall mark each item on, off or to check, each with a shape of its own as well as its colour.
- R12 While the accessibility service runs, the system shall show one silent notification saying that nothing is locked, or which profiles are and when their apps are free, naming at most two and counting the others; swiped away, it comes back. It shall ask for the notification permission once, at the first start, and work the same without it.
- R13 Beside the words of that notification, the system shall show the guard's face for the state: focused and "Focus: <name>" while a Focus runs; else the logo and "Locked: <profiles>" while apps are locked; else the open lock and "Unlocked until <hour>" while a profile is unlocked for a while; else the happy face.

## Acceptance

- A1 (R1) Given a first start with nothing allowed, then every item is listed with its state. [T-AND-018]
- A2 (R2) Given an item turned on in the settings, when the app comes back, then it shows as on. [T-AND-019]
- A3 (R3, R4) Given a OnePlus, a Samsung and another brand, when the battery item is tapped, then each gets its steps and the last says they are general. [T-AND-020]
- A4 (R6) Given the accessibility service off, then Home says blocking is off and leads to the screen. [T-AND-021]
- A5 (R5, R8) Given a phone not restarted since the install, or restarted without starting afe-lock, then the item is to check or off, the restart is explained and nothing lets the user say it is done. [T-AND-025]
- A8 (R9) Given an app allowed all it needs, when the phone is told to restrict it in the background, then the battery item is read as off, and on again once allowed. [T-AND-029]
- A7 (R10) Given only an item to check, then the list is not opened by itself and Settings shows it. [T-AND-028]
- A6 (R7) Given no barcode or tag, then neither the camera nor NFC is listed or asked for. [T-AND-026]
- A9 (R11) Given one item on, one off and one to check, then Settings shows the three marks beside the button, inside a phone's width. [T-GUI-118]
- A10 (R12) Given a locked profile, then what Android is told names it, not its apps, and when it is free; before the lock and after it, it names none; with four, two names and "+2". [T-AND-035]
- A11 (R13) Given in turn nothing locked, a lock, a Focus during that lock, and a profile unlocked with nothing else locked, then what Android is told gives the happy face, the logo, the focused face with the Focus named, and the open lock with the hour it locks again. [T-AND-037]

## Decisions

- D1 Steps are written and tried for OnePlus (OxygenOS) and Samsung (One UI), the owner's phones. Other brands get general steps until one is tried.
- D2 The notification permission is not in the list of what is needed: locks hold without it.
- D3 No app can read OnePlus's "Allow auto launch" or Samsung's "Never sleeping apps". The nearest fact the phone gives is whether it started afe-lock after its last restart. Since Android 15 a force-stopped app is sent that message when opened: then it does not count.
- D4 The face is beside the words, not in place of the app's icon: the owner's phone always draws the app's icon there. Chosen by trying each way on that phone.

## Out of scope

- Turning a setting on for the user, and stopping it being turned off (S-HARD).
