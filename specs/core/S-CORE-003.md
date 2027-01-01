---
code: S-CORE-003
title: "Unlocking"
type: CORE
status: implemented
summary: Unlock methods, then an unlockable profile opened for 5, 15 or 30 minutes or turned off until relocked, and the emergency unlock.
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
  - T-UNIT-095
  - T-UNIT-106
  - T-UNIT-107
  - T-UNIT-108
  - T-UNIT-109
  - T-UNIT-120
---

## Intent

The user can leave a lock, but only through the friction chosen beforehand.

## Rules

- R1 When one of the methods enabled on a profile (wait, printed code, barcode, NFC tag) succeeds, the system shall make that profile only unlockable.
- R2 When the wait method is used, the system shall let the user confirm after the profile's N minutes, within its confirm minutes (5 by default) or until the lock ends, as the profile says; not confirmed in time, the profile stays locked.
- R3 When the user presents the registered printed code (scanned or typed), barcode or NFC tag of an enabled method, the system shall accept it.
- R4 If a presented key does not match the registered one, or its method is not enabled, the system shall refuse and leave the lock unchanged.
- R5 While a profile is unlockable, the system shall keep its apps blocked and let the user choose: open for 5, 15 or 30 minutes, or off; it shall refuse other minutes, and any choice for a profile that is not unlockable.
- R6 When the chosen minutes have passed, the system shall make the profile unlockable again, with no new wait.
- R12 A profile shall stay unlockable, across lock periods and days, until it is locked again.
- R13 While a profile is off, the system shall lock nothing for it (interval, one-off interval, lock now, daily times), except a daily time already used up when it was turned off, until midnight.
- R14 When the user relocks an unlockable, open or off profile, or starts lock now on it, the system shall lock it again: the next unlock waits again. Relocking is always allowed.
- R15 When data saved with unlock minutes is read, the system shall keep it, with 5 confirm minutes; minutes still running stay open and then lock.
- R7 When a profile is unlocked by anything but the emergency unlock, the system shall keep its used-up daily times blocked.
- R8 If a profile has emergency unlock on, the system shall let the user confirm it after the profile's emergency wait of 20, 30 or 60 minutes (60 unless chosen), at most once in any 7 days.
- R9 When an emergency unlock is confirmed, the system shall open every lock of that profile, used-up daily times included, for its emergency time of 20, 30 or 60 minutes (60 unless chosen), then lock it again.
- R10 If a daily time of a group or an app is used up for several profiles, the system shall keep it blocked until each of them is open by its emergency unlock at the same time.
- R11 If a profile is locked only by used-up daily times, the system shall refuse its unlock methods and offer the emergency unlock alone.
- R16 When the user gives up a wait, the system shall keep the lock and drop the wait: the next ask waits again, and a given-up emergency unlock shall not count for the 7 days.

## Invariants

- I1 A profile with no method and no emergency unlock is never unlocked before its end.

## Acceptance

- A1 (R1) Given two locked profiles, when the wait method of one succeeds and it is opened, then only its apps are free. [T-UNIT-015]
- A2 (R2) Given a 10 minute wait and a 5 minute confirm, when the user confirms at 9 or 16 minutes it is refused, at 12 it unlocks; with until the lock ends, 16 unlocks; with 10 confirm minutes, 19 unlocks. [T-UNIT-016]
- A3 (R3) Given each physical method enabled and its key registered, when that key is presented, then the profile is unlockable at once. [T-UNIT-017]
- A4 (R4) Given a wrong key, or the right key of a method that is off, then the profile stays locked. [T-UNIT-018]
- A5 (R5, R6) Given an unlockable profile opened for 15 minutes, then the apps are free and blocked again at 15 minutes, when it can be opened again at once; other minutes are refused. [T-UNIT-019]
- A6 (R9) Given an interval and a lock now with 20 emergency minutes, when the emergency unlock is confirmed, then both are open for 20 minutes and locked again after. [T-UNIT-020]
- A7 (R7) Given a used-up time and a lock now, when the profile is unlocked, then the used-up group stays blocked and the others are free. [T-UNIT-021]
- A8 (R8) Given emergency unlock on, when 59 minutes have passed it cannot be confirmed, at 60 it can, and a second one 6 days later is refused; with a 30 minute wait it can at 30; other minutes are refused at save. [T-UNIT-022]
- A9 (R9) Given a used-up time, when the emergency unlock is confirmed, then that group is free, and blocked again once the emergency time is over. [T-UNIT-023]
- A10 (I1) Given a profile with no method and emergency unlock off, when the user tries every unlock, then all are refused until the lock ends. [T-UNIT-024]
- A11 (R10) Given a group used up for two profiles with emergency unlocks asked together, when one is confirmed it stays blocked, and when both are it opens. [T-UNIT-044]
- A12 (R7, R9) Given an app whose own time is used up, when the profile is emergency unlocked it opens. [T-UNIT-087]
- A13 (R11) Given only a used-up time, then the wait method is refused and the block offers no way out without the emergency unlock. [T-UNIT-095]
- A14 (R2, R5, R12) Given a confirmed wait, then the apps stay blocked, and a week and a restart later the profile can still be opened without waiting. [T-UNIT-106]
- A15 (R13) Given a profile turned off, then lock now and times reached afterwards block nothing, and a time used up before stays blocked until midnight. [T-UNIT-107]
- A16 (R14) Given a profile unlockable, open or off, when relocked or locked now, then it is blocked and cannot be opened. [T-UNIT-108]
- A17 (R15) Given data saved with unlock minutes and minutes running, when loaded, then it reads, stays open for them and then locks. [T-UNIT-109]
- A18 (R16) Given a wait running, and one over, when given up, then confirming is refused, a new ask waits in full, and the emergency unlock can be asked again at once. [T-UNIT-120]

## Decisions

- D1 The printed code, the barcode and the NFC tag are each registered once for the whole app and work for every profile that enables them.
- D2 The same confirm choice applies to the emergency unlock.

## Out of scope

- How a code is scanned or an NFC tag is read.
- Future unlock methods.
