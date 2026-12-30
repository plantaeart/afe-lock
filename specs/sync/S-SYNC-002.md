---
code: S-SYNC-002
title: "Sharing setup and locks"
type: SYNC
status: approved
summary: Paired devices share profiles, groups, time used and locks, and never loosen a lock by doing so.
refs:
  - docs/plan.md
  - crates/core/src/share.rs
  - crates/desktop/src/peers.rs
related:
  - S-SYNC-001
  - S-CORE-004
  - S-CORE-005
  - S-CORE-006
tests:
  - T-UNIT-097
  - T-UNIT-098
  - T-UNIT-099
  - T-UNIT-100
  - T-UNIT-101
  - T-UNIT-102
  - T-UNIT-103
  - T-UNIT-104
  - T-UNIT-105
  - T-UNIT-110
  - T-UNIT-111
  - T-UNIT-112
  - T-UNIT-113
  - T-DESK-049
  - T-DESK-056
  - T-DESK-057
  - T-DESK-062
  - T-DESK-063
  - T-DESK-064
  - T-DESK-065
  - T-GUI-114
  - T-GUI-115
  - T-GUI-117
  - T-GUI-119
  - T-GUI-120
  - T-DESK-058
  - T-DESK-059
  - T-GUI-083
  - T-GUI-084
  - T-AND-031
risk: critical
---

## Intent

A profile made once blocks on every device of the user, and a lock holds on all of them.

## Rules

- R1 While two paired devices reach each other, the system shall give each the other's groups, profiles, saved Focus, unlock object fingerprints and app list, and keep the newer change of each.
- R2 If a change from the other device would loosen what is locked here (S-CORE-004), the system shall keep its own version, and take the change once unlocked.
- R3 The system shall count time used on either device against the same daily time, and keep the later emergency use.
- R4 When lock now starts on one device, the system shall lock the same profile on the other for the same time left.
- R5 When a profile is confirmed, opened or turned off on one device, the system shall do the same on the other if its unlock settings are the same there, and relocking on one shall always relock both.
- R6 When a Focus starts for the other device or both, the system shall run it there, and stopping it shall stop it on both.
- R7 When a new device pairs, the system shall give it all of this, running locks included.
- R8 While apps are chosen for a group, the system shall also list the apps of each paired device, marked with its name.
- R9 When a Focus is set up with a paired device, the system shall let the user choose this device, the others or both, with both chosen first.
- R10 The system shall give each paired device the icon of each app once, keep only pictures of at most 256 KiB that are what they claim to be, and delete them with the device.
- R11 In the first exchange after pairing, the system shall only add: apps and groups of both are kept, and nothing is removed.
- R12 The system shall send icons a few at a time, in messages small enough to arrive over a slow connection, until all have arrived.
- R13 When a called device answers with a new address of its own, the system shall call it there from then on, and never take an address that names another device.
- R14 While icons are still to come from a paired device that answers, the system shall fetch the next ones without waiting, spin in the place of each app still coming, and show on every page a bar saying how many have arrived of how many, as a count that is never cut.
- R15 If that device has not answered for 30 seconds, the system shall say it waits for it, and show nothing as coming.
- R16 On Android 17 and later, when a phone pairs, the system shall ask for the local network, so that devices on one network reach each other directly; refused, it shall pair and share all the same. On such a paired phone, Settings shall always say, under a sub-title of its own, whether sharing uses the local network: off, that sharing is slow, with a button to turn it on; on, with a button that opens Android's page where it is turned off. Beside the sub-title, a badge shall say On or Off and a help button shall open how to turn it on and off, as numbered steps under a title each, what to tap in bold, in the words of the phone's brand where tried, otherwise in general ones.
- R17 When the last icon still missing from a paired device arrives, the system shall turn the bar green and full at once for 4 seconds, then fade it out; it shall not say so when some never came.

## Invariants

- I1 Sharing never ends or loosens a lock, except by passing on an unlock made by the rules.
- I2 What is received twice is done once.

## Acceptance

- A1 (R1) Given two devices each with its own groups and profiles, when they exchange, then both have all of them. [T-UNIT-097]
- A2 (R1) Given a record edited on both, one device's clock behind, when they exchange, then both keep the edit made after seeing the other. [T-UNIT-098]
- A3 (R2, I1) Given a locked profile, when the other device has removed an app, deleted it or changed its unlock settings, then it stays; once unlocked the change is taken. [T-UNIT-099]
- A4 (R3) Given time used on each of two devices, when they exchange, then the daily time is what is left after both, and an emergency unlock used on one is used on both. [T-UNIT-100]
- A5 (R4, I2) Given a lock now on one, when exchanged the other locks for the time left; unlocked there, another exchange does not lock it again. [T-UNIT-101]
- A6 (R5) Given both locked, when one is unlocked and they exchange, then the other opens too. [T-UNIT-102]
- A7 (R5, I1) Given a lock that began after the unlock, or other unlock settings, when exchanged, then it holds. [T-UNIT-103]
- A8 (R6) Given a Focus for both or for the other, when exchanged it runs as chosen; stopped on one, it stops on both. [T-UNIT-104]
- A9 (R7) Given a new device, when it exchanges, then it has the whole setup, the time used and the running lock now. [T-UNIT-105]
- A10 (R1) Given two services, when one saves a group and they exchange, then the other has it, and nothing is sent again while nothing changes. [T-DESK-049]
- A11 (R8) Given a paired phone, when a group's apps are chosen, then its apps are listed with its name, and saving keeps both. [T-GUI-083]
- A12 (R9) Given a paired device, when a Focus is set up, then where it blocks can be chosen; without one it is not asked. [T-GUI-084]
- A13 (R1, R4) Given the virtual phone paired with a computer that runs a lock now, then the phone leaves the locked app, and the computer gets its icons and version. [T-AND-031]
- A14 (R5) Given a confirm, an opening and a relock on one device, when exchanged, then each happens once on the other and a newer relock is not undone. [T-UNIT-110]
- A15 (R11) Given apps of two kinds, when one kind is forgotten, then only those and what they alone filled go, with no mark of a removal. [T-UNIT-111]
- A16 (R11) Given two halves of a group, each device having forgotten the other's apps, when first exchanged, then both have the whole group and stay so. [T-UNIT-112]
- A17 (R11) Given a record removed on one, when first exchanged, then the other keeps it; a later removal is passed on. [T-UNIT-113]
- A18 (R10) Given a paired phone's apps, then each icon arrives once and goes when the phone is removed; a file too big or no picture is not taken. [T-DESK-056, T-DESK-057]
- A19 (R12) Given several large icons, or one of 256 KiB, when the devices exchange, then each message carries at most 64 KiB of icon data plus one icon, so the count moves in small steps, and all arrive. [T-DESK-058]
- A20 (R13) Given a paired computer with a new address, after an exchange the phone calls the new one, also once restarted; an address naming another device is not taken. [T-DESK-059]
- A21 (R14) Given eight icons to fetch, then the next call does not wait while some are still to come, the count rises with each, and nothing is coming once all are there. [T-DESK-062]
- A22 (R15) Given a device not heard for 30 seconds with icons missing, then it is waited for, nothing is coming and no call is hurried. [T-DESK-063]
- A23 (R14) Given an answer that brings none of the icons asked for, then the next call waits as usual. [T-DESK-064]
- A24 (R14, R15) Given icons on their way, then every page has the bar and the app spins; given a quiet device, the bar says it is waited for and nothing spins. [T-GUI-114]
- A25 (R16) Given a paired phone without its local network, then Settings offers to allow it; not paired, it does not. [T-GUI-115]
- A26 (R14) Given a device with a long name, on a narrow screen, then the bar shows the whole count. [T-GUI-117]
- A27 (R17) Given the last missing icon has just come, then the device is said to have them all for a few seconds, and no longer after. [T-DESK-065]
- A28 (R17) Given a finished download, then the bar is green, still there after 3 seconds, gone after 4 and not shown again. [T-GUI-119]
- A29 (R16) Given a paired phone, then Settings says sharing is slow or goes over Wi-Fi, each with its button, its badge beside the sub-title and help that opens and closes; a brand without tried words gets general ones; a phone before Android 17 has no such line. [T-GUI-120]

## Decisions

- D1 Each action on a lock has an id and is applied once, so that nothing comes back to undo a later one.
- D2 Times travel as time passed since, never as clock readings: a wrong clock changes nothing.
- D3 An edit is always dated after what it replaces, whatever the clock says.
- D4 Unlock object codes only ever travel as fingerprints (S-CORE-006 D1).

## Out of scope

- Unlocking the computer's lock from the phone when the computer is off.
- Waits in progress: each device runs its own.
