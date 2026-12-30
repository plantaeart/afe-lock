---
code: S-AND-004
title: "Unlocking with a barcode or an NFC tag on Android"
type: AND
status: approved
summary: How the phone registers a product barcode and an NFC tag, and unlocks with them.
refs:
  - docs/plan.md
related:
  - S-CORE-003
  - S-SAFE-001
  - S-AND-003
tests:
  - T-AND-013
  - T-AND-014
  - T-AND-015
  - T-AND-016
  - T-AND-017
risk: high
---

## Intent

The user leaves a lock only by walking to an object they chose beforehand.

## Rules

- R1 In Settings, the system shall let the user register one barcode, read with the camera, and one NFC tag, held to the phone, and replace or remove each one while nothing is locked.
- R2 The system shall offer the barcode and the NFC tag in a profile's Unlock step only once their object is registered.
- R3 When the user unlocks a profile with the barcode, the system shall read it with the camera and, if it is the registered one, make the profile unlockable once confirmed (S-CORE-003).
- R4 When the user unlocks a profile with the NFC tag, the system shall wait for a tag and, if it is the registered one, make the profile unlockable once confirmed.
- R5 If the camera permission is refused, NFC is off or the phone has no NFC, the system shall say so and leave the lock unchanged.
- R6 If a tag gives a different serial number each time, the system shall refuse to register it and say why.

## Invariants

- I1 No picture, barcode value or tag number is kept: only its fingerprint.

## Acceptance

- A1 (R1, I1) Given nothing locked, when a barcode and a tag are registered, then they are kept as fingerprints; during a lock they cannot be replaced or removed. [T-AND-013]
- A2 (R2) Given no registered tag, when a profile is set up, then the NFC choice says to register one in Settings. [T-AND-014]
- A3 (R3) Given a locked profile with the barcode, when another barcode is read it stays locked, and with the registered one it can be opened. [T-AND-015]
- A4 (R4, R5) Given a locked profile with the tag, when NFC is off it says so; when the registered tag is held it can be opened. [T-AND-016]
- A5 (R6) Given a tag whose 4 byte serial number starts with 08, when it is registered, then it is refused. [T-AND-017]

## Decisions

- D1 A tag is known by its serial number; nothing is written on it.
- D2 Any barcode or QR code on a product or paper can be the registered one.

## Out of scope

- The printed code, and using the phone to unlock the computer (S-SYNC).
