---
code: S-CORE-006
title: "Backup file"
type: CORE
status: implemented
summary: Export everything to one file and restore it, without lifting a lock or revealing unlock codes.
refs:
  - docs/plan.md
  - crates/core/src/backup.rs
  - crates/desktop/src/service.rs
related:
  - S-CORE-003
  - S-CORE-004
  - S-SAFE-002
tests:
  - T-UNIT-066
  - T-UNIT-067
  - T-UNIT-068
  - T-UNIT-069
  - T-UNIT-070
  - T-UNIT-071
  - T-UNIT-072
  - T-DESK-060
  - T-DESK-061
risk: critical
---

## Intent

A user with only one device can get their setup back after losing or reinstalling it.

## Rules

- R1 When the user exports, the system shall write profiles, groups, saved sessions, settings, used daily time and emergency uses to one file.
- R2 When a backup is imported, the system shall restore its records, and keep the newer change of a record that exists on both sides.
- R3 If a profile is locked, or a session that needs a method to stop is running, the system shall refuse to import.
- R4 If a file is not an afe-lock backup, is damaged or comes from a newer version, the system shall refuse it and say why.
- R5 When a backup is imported, the system shall start no lock now and no focus session from it.
- R6 The system shall never put a registered printed code, barcode or NFC tag into the file in readable form.
- R7 When a backup is restored, the system shall accept the same printed code, barcode and NFC tag as before.
- R8 When a backup is imported, the system shall restore on the importing device the colours, mode and clock it holds, and no other setting; a file without them leaves the device's own.
- R9 When the user exports, the system shall write the name and icon of each app in a group; after an import it shall show them where no device has the app, taking only sound pictures and names of at most 100 characters.

## Invariants

- I1 A refused or failed import leaves the data as it was.

## Acceptance

- A1 (R1) Given profiles, groups, saved sessions, used time and a used emergency unlock, when exported, then the file holds all of them. [T-UNIT-066]
- A2 (R2) Given a backup and newer local changes, when imported, then each record keeps its newest version and missing ones are restored. [T-UNIT-067]
- A3 (R3) Given a locked profile or a session that needs a method to stop, when a backup is imported, then it is refused. [T-UNIT-068]
- A4 (R4, I1) Given a damaged file, a foreign file or one from a newer version, when imported, then it is refused and nothing changes. [T-UNIT-069]
- A5 (R5) Given a backup made during a lock now, when imported later on a new device, then no lock now or session starts. [T-UNIT-070]
- A6 (R6) Given registered keys, when a backup is exported, then the file does not contain any of the codes. [T-UNIT-071]
- A7 (R7) Given a restored device, when the printed code is presented, then it unlocks as before. [T-UNIT-072]
- A8 (R1, R8, I1) Given chosen colours, mode and clock, when exported and imported on a new device, then they are restored; a file without them imports as before, and a refused import changes none. [T-DESK-060]
- A9 (R9) Given a backup naming apps, when imported, then their names and icons are kept; a wrong picture, a long name and an unreadable entry are not taken as they are. [T-DESK-061]

## Decisions

- D1 The app keeps only a one-way fingerprint of each key, so neither its data nor a backup gives the code away.
- D2 The file is not encrypted: it holds app lists and usage times, which the user should keep private.

## Out of scope

- Automatic or cloud backups.
