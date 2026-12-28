# afe-lock

App blocker for Linux, Windows and Android. Read `docs/plan.md` for scope and phases, `specs/INDEX.md` for behavior.

## Layout

- `crates/core` (`afe-lock-core`): all behavior. No graphics, no system calls; clock and processes are passed in.
- `specs/`: what the app does (skill `afe-spec`).
- `.agents/skills`: installed skills (`skills-lock.json`). Never edit them here.

## Commands

`nix develop` (or `direnv allow` once), then `just`: `verify` (every gate), `test`, `lint`, `fmt`, `spec`, `context`.

## Rules

- Spec first: write the spec, the owner accepts it, then a failing test carrying its code, then code.
- `just verify` is green before every commit.
- Tests never stop a real process, change the clock or touch the real home: they use fakes and temporary folders.
- Never block the phone dialer, the launcher or system settings. Every lock ends at its end time.
- The repository is public: no personal data, local paths, keys or tokens in files, tests or history.
- A platform is supported only once it was run on a real machine (skill `afe-cross-platform`).
- Commit, push and release only when the owner asks.
