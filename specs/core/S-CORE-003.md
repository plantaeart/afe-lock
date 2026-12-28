---
code: S-CORE-003
title: "Unlocking"
type: CORE
status: implemented
summary: Unlock methods, emergency unlock, and unlocking until the next lock or for some minutes.
refs:
  - docs/plan.md
  - crates/core/src/unlock.rs
related:
  - S-CORE-002
  - S-CORE-004
tests:
  - T-UNIT-015
  - T-UNIT-016
  - T-UNIT-017
  - T-UNIT-018
  - T-UNIT-019
  - T-UNIT-020
  - T-UNIT-021
  - T-UNIT-022
  - T-UNIT-023
  - T-UNIT-024
  - T-UNIT-044
  - T-UNIT-087
---

## Intent

The user can leave a lock, but only through the friction chosen beforehand.

## Rules

- R1 When one of the methods enabled on a profile (wait, printed code, barcode, NFC tag) succeeds, the system shall unlock that profile only.
- R2 When the wait method is used, the system shall let the user confirm after the profile's N minutes, within 5 minutes or until the lock ends, as the profile says.
- R3 When the user presents the registered printed code (scanned or typed), barcode or NFC tag of an enabled method, the system shall accept it.
- R4 If a presented key does not match the registered one, or its method is not enabled, the system shall refuse and leave the lock unchanged.
- R5 When an unlock succeeds, the system shall let the user choose: until the next lock period, or for the profile's X minutes and then lock again.
- R6 When unlocked until the next lock period, an interval stays open until the next interval, lock now ends and a daily time stays open until midnight.
- R7 If the profile says a used-up daily time is final, the system shall keep those groups and apps blocked when the profile is unlocked.
- R8 If a profile has emergency unlock on, the system shall let the user confirm it 1 hour after asking, at most once in any 7 days.
- R9 When an emergency unlock is confirmed, the system shall open every lock of that profile, a final daily time included.
- R10 If a daily time of a group or an app is used up for several profiles, the system shall keep it blocked until each of them is unlocked, and all day if any says final.

## Invariants

- I1 A profile with no method and no emergency unlock is never unlocked before its end.

## Acceptance

- A1 (R1) Given two locked profiles, when the wait method of one succeeds, then only its apps are free. [T-UNIT-015]
- A2 (R2) Given a 10 minute wait and a 5 minute confirm, when the user confirms at 9 or 16 minutes it is refused, at 12 it unlocks; with until the lock ends, 16 unlocks. [T-UNIT-016]
- A3 (R3) Given each physical method enabled and its key registered, when that key is presented, then the profile unlocks. [T-UNIT-017]
- A4 (R4) Given a wrong key, or the right key of a method that is off, then the profile stays locked. [T-UNIT-018]
- A5 (R5) Given X of 15, when the user picks for some minutes, then the apps are free and blocked again at 15 minutes. [T-UNIT-019]
- A6 (R6) Given an interval, a lock now and a used-up time, when the user picks until the next lock period, then each stays open as the rule says. [T-UNIT-020]
- A7 (R7) Given a final used-up time and an interval, when the profile is unlocked, then the used-up group stays blocked and the others are free. [T-UNIT-021]
- A8 (R8) Given emergency unlock on, when 59 minutes have passed it cannot be confirmed, at 60 it can, and a second one 6 days later is refused. [T-UNIT-022]
- A9 (R9) Given a final used-up time, when the emergency unlock is confirmed, then that group is free. [T-UNIT-023]
- A10 (I1) Given a profile with no method and emergency unlock off, when the user tries every unlock, then all are refused until the lock ends. [T-UNIT-024]
- A11 (R10) Given a group used up for two profiles, when one is unlocked it stays blocked, and when both are it opens unless either says final. [T-UNIT-044]
- A12 (R6, R7) Given an app whose own time is used up, when the profile is unlocked until the next lock period it opens, and stays blocked if the profile says final. [T-UNIT-087]

## Decisions

- D1 The printed code, the barcode and the NFC tag are each registered once for the whole app and work for every profile that enables them.
- D2 The same confirm choice applies to the emergency unlock.

## Out of scope

- How a code is scanned or an NFC tag is read.
- Future unlock methods.
