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
risk: critical
---

## Intent

A user sees at a glance whether locks will hold, and fixes what is missing without knowing Android's settings.

## Rules

- R1 At first use the system shall show one screen listing all it needs, each marked on (green, with a tick), off (red, with a mark) or to check: the accessibility service, then no battery limit, then what the phone's brand adds.
- R2 When the screen comes back to the front, the system shall read each state again.
- R3 When an item is tapped, the system shall show the steps for this phone's brand and Android version, and a button that opens the setting.
- R4 Where the brand or version has no tested steps, the system shall show general ones and say they are general.
- R5 Where Android cannot tell whether a setting is on, the system shall mark it "to check" until the user says it is done.
- R6 While a required item is off, the system shall say on Home that blocking is off and open this screen from there; the screen stays reachable from Settings.
- R7 The system shall ask for the camera or NFC only when a barcode or a tag is registered or used.

## Acceptance

- A1 (R1) Given a first start with nothing allowed, then every item is listed with its state. [T-AND-018 (planned)]
- A2 (R2) Given an item turned on in the settings, when the app comes back, then it shows as on. [T-AND-019 (planned)]
- A3 (R3, R4) Given a OnePlus, a Samsung and another brand, when the battery item is tapped, then each gets its steps and the last says they are general. [T-AND-020 (planned)]
- A4 (R6) Given the accessibility service off, then Home says blocking is off and leads to the screen. [T-AND-021 (planned)]
- A5 (R5) Given a setting Android cannot read, then it is marked to check until the user says it is done. [T-AND-025 (planned)]
- A6 (R7) Given no barcode or tag, then neither the camera nor NFC is listed or asked for. [T-AND-026 (planned)]

## Decisions

- D1 Steps are written and tried for OnePlus (OxygenOS) and Samsung (One UI), the owner's phones. Other brands get general steps until one is tried.
- D2 The notification permission is no longer asked: the app sends no notification.

## Out of scope

- Turning a setting on for the user, and stopping it being turned off (S-HARD).
