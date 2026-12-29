---
code: S-SYNC-001
title: "Pairing devices"
type: SYNC
status: implemented
summary: A phone scans a QR code shown by a computer; the two then know each other by key, with no account.
refs:
  - docs/plan.md
  - crates/desktop/src/peers.rs
  - crates/desktop/src/net.rs
  - crates/ui/src/base/qr.rs
related:
  - S-SYNC-002
  - S-DESK-003
  - S-CORE-006
tests:
  - T-DESK-043
  - T-DESK-044
  - T-DESK-045
  - T-DESK-046
  - T-DESK-047
  - T-DESK-048
  - T-DESK-050
  - T-GUI-082
risk: critical
---

## Intent

The user's devices share one setup without an account or a server that keeps their data.

## Rules

- R1 When the user asks a computer to pair a phone, the system shall show a QR code, good once and for 5 minutes.
- R2 When the phone scans that code, both devices shall keep each other as paired, under a name, and show it in Settings.
- R3 If a code is expired, already used or not one of afe-lock's, the system shall refuse it, say why and keep nothing.
- R4 The system shall exchange data only with paired devices, known by their key, over an encrypted connection.
- R5 When the user removes a paired device, the system shall stop sharing with it and refuse it from then on; each keeps what it has, and no lock is lifted.
- R6 The system shall keep its key and its paired devices across restarts, and never put them in a backup.
- R7 While no device is paired and no pairing is under way, the system shall not use the network.

## Invariants

- I1 Nothing is sent to a device that is not paired.

## Acceptance

- A1 (R1, R2) Given a computer showing a code, when a phone joins with it, then each lists the other. [T-DESK-043]
- A2 (R3, I1) Given a code older than 5 minutes, one already used and some other text, when joined with, then each is refused and nothing is listed. [T-DESK-044]
- A3 (R4, I1) Given a device that is not paired, when it asks to share, then it gets nothing. [T-DESK-045]
- A4 (R5) Given paired devices and a running lock, when one removes the other, then nothing more is shared and the lock holds. [T-DESK-046]
- A5 (R6) Given paired devices, when started again, then they still share, and a backup holds neither key nor devices. [T-DESK-047]
- A8 (R7) Given a new device, then it wants no network; once a code is asked, scanned or a device is paired, it does. [T-DESK-050]
- A6 (R2, R4) Given two devices reaching each other over the network, when one joins with the other's code, then their setups are exchanged. [T-DESK-048]
- A7 (R1, R2, R5) Given a computer's Settings, when pairing is asked, then the code shows; a paired device is listed and can be removed. [T-GUI-082]

## Decisions

- D1 iroh: an encrypted QUIC connection between peers known by public key. Addresses are found through Number 0's public lookup and relay servers, which only see encrypted traffic.
- D2 Only a computer shows a code, as it has no camera to scan one.
- D3 A phone shares only while its screen is on: asleep it costs nothing, and locks act only then.

## Out of scope

- Taking over a lost device's place: the new one is paired and the old one removed.
- Sharing through a third device: each two are paired to share.
