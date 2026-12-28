---
code: S-CORE-005
title: "Focus sessions"
type: CORE
status: implemented
summary: Timer, Pomodoro and stopwatch sessions that block chosen groups on this device, the other one or both.
refs:
  - docs/plan.md
  - crates/core/src/locks.rs
  - crates/core/src/edit.rs
related:
  - S-CORE-002
  - S-CORE-003
  - S-SAFE-002
tests:
  - T-UNIT-055
  - T-UNIT-056
  - T-UNIT-057
  - T-UNIT-058
  - T-UNIT-059
  - T-UNIT-060
  - T-UNIT-061
  - T-UNIT-062
  - T-UNIT-063
  - T-UNIT-083
  - T-UNIT-091
risk: high
---

## Intent

Help the user focus for a while, now, without setting up a schedule.

## Rules

- R1 When the user starts a focus session with a mode and one or more groups, the system shall block the apps of those groups while it runs.
- R2 When a timer session's chosen length has passed, the system shall end it.
- R3 While a Pomodoro session is in a work period the system shall block its groups, and in a break it shall leave them open, until its rounds are done.
- R4 While a stopwatch session runs, the system shall show the time passed, and shall end it as soon as the user stops it.
- R5 When the user stops a timer or Pomodoro early, the system shall apply the session's choice: stop freely, or only after an unlock method.
- R6 When a session ends or is stopped, the system shall leave every profile lock as it was.
- R7 When the user saves a session, the system shall keep its name, its icon (one of 20), mode, lengths, groups, stop choice and devices so it can be started again, and refuse another icon.
- R8 When a session is started, the system shall apply it to the chosen devices only: this one, the other one, or both.
- R9 While a session that needs a method to stop is running, the system shall refuse looser changes to its groups.
- R10 When a session locks an open app, the system shall close it after a 1 minute warning, or fold it if that was chosen for the session.

## Invariants

- I1 Restarting or changing the clock never shortens a session.

## Acceptance

- A1 (R1, R2) Given a 45 minute timer on two groups, when it runs their apps are blocked, and at 45 minutes they are free. [T-UNIT-055]
- A2 (R3) Given a Pomodoro of 25 and 5 minutes, when at minute 10 the apps are blocked, at minute 27 they are open and at minute 31 blocked again. [T-UNIT-056]
- A3 (R4) Given a stopwatch, when 3 hours have passed the apps are blocked and the time shows 3 hours, and stopping frees them at once. [T-UNIT-057]
- A4 (R5) Given a free stop and a wait stop, when each is stopped in a Pomodoro break, then the first ends and the second only after the wait. [T-UNIT-058]
- A5 (R6) Given a session and a profile lock on the same app, when the session is stopped, then the app is still blocked. [T-UNIT-059]
- A6 (R7) Given a saved session, when it is started again, then mode, lengths, groups, stop choice and devices are the same. [T-UNIT-060]
- A7 (R8) Given a session for the other device only, when it runs, then this device blocks nothing. [T-UNIT-061]
- A8 (R9) Given a running session with a stop method, when an app is removed from one of its groups, then it is refused. [T-UNIT-062]
- A9 (I1) Given a running session, when the state is saved and loaded or the clock is moved, then it keeps its remaining real time. [T-UNIT-063]
- A10 (R10) Given a session set to fold and an open app, when it starts, then after a minute the app is folded, not closed. [T-UNIT-083]
- A11 (R7) Given a saved session with a name and an icon, then both are read back; an icon outside the 20 is refused. [T-UNIT-091]

## Decisions

- D1 Pomodoro starts at 25 minutes of work, 5 of break, 15 every fourth break, 4 rounds; all can be changed.
- D2 A stopwatch has no end, so it can always be stopped.
- D3 Protected apps stay open during a session, as during any lock.

## Out of scope

- Blocking everything except chosen apps.
- Sending a session to the other device (the sync spec).
- Team sessions.
