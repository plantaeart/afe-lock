# afe-lock

App blocker for Linux, Windows and Android. Read `docs/plan.md` for scope and phases, `specs/INDEX.md` for behavior.

## Layout

- `crates/core` (`afe-lock-core`): all behavior. No graphics, no system calls; clock and processes are passed in.
- `crates/desktop` (`afe-lock-desktop`): what runs on a computer and what is done to it, behind the `System` trait, the service, its two transports and installing; `linux.rs` and `windows.rs` are the only files that touch apps and windows, `store.rs` keeps the data in the folder it is given.
- `crates/app` (`afe-lock-app`): the program: the window, the background service (`afe-lock service`) with the warning and block windows, and the `install`/`uninstall` commands.
- `crates/android` (`afe-lock-android`): the phone app (Tauri): the phone behind the same `System` trait and service, the same screens; Kotlin in `gen/android/app/src/main/java/`.
- `crates/ui` (`afe-lock-ui`): components and their gallery (`just gallery`, `just shots`).
- Words shown to the user live in `crates/core/locales/<language>.yml` and are read with `tr!` (S-UI-006); `vendor/gpui-component` is the library with French added.
- `assets/mascot/`: the guard's expressions, the app's mascot. Reuse one before drawing another.
- `specs/`: what the app does (skill `afe-spec`).
- `.agents/skills`: installed skills (`skills-lock.json`). Never edit them here.

## UI components

In `crates/ui`, two layers:

- `base/`: `BaseButton`, `BaseDropdown`, `BaseSwitch`, `BaseInput`... one per control. The only code that imports `gpui-component`; sizes, colors from the palette and accessibility live here.
- `complex/`: `Complex*` (profile card, schedule editor, app list...), built from `Base*` and GPUI layout only.

`screens/` draws a `Model` and asks a `Backend` to act, with no rule of its own (`just preview` runs it on made-up data).

Screens use `Base*` and `Complex*`. A missing control gets a new `Base*` first; reuse one before making one. The crate comes with a test that refuses a `gpui-component` import outside `base/`.

## Commands

`nix develop` (or `direnv allow` once), then `just`: `verify` (every gate), `test`, `lint`, `fmt`, `spec`, `context`, `install`, `uninstall`, `windows` (the Windows build from Linux, under Wine; `docs/windows-checklist.md` for a real machine), `phone` (start the virtual phone), `android`, `android-e2e` (on the virtual phone), `phone-check` and `phone-shots` (the same checks and pictures on any phone or the virtual one; `docs/android-checklist.md`).

## Rules

- Spec first: write the spec, the owner accepts it, then a failing test carrying its code, then code.
- `just verify` is green before every commit.
- Tests never stop a real process, change the clock or touch the real home: they use fakes and temporary folders.
- A try on a real desktop only locks apps the owner does not use, such as Calculator or Clocks.
- The owner uses the real app on the computer and the phone: try only the debug build, "AFE lock TEST" (`just install-test`; on a phone, `io.github.plantaeart.afelock.test`), and remove it after.
- **HARD RULE: on a real phone, test only in its Guest user, never in the owner's.** This covers every tap, key, swipe, app start or stop, install and screenshot, `just phone-check` and `just phone-shots` included. Run `just phone-guest on` and read its whole output: a failed `on` rolls back to the owner. Before every `adb` command, check that `adb shell am get-current-user` is the Guest's id, and stop if it is not; in a script, make that check a function every command goes through. End with `just phone-guest off`, which deletes the Guest and its data.
- Never block the phone dialer, the launcher or system settings. Every lock ends at its end time.
- The repository is public: no personal data, local paths, keys or tokens in files, tests or history.
- A platform is supported only once it was run on a real machine (skill `afe-cross-platform`).
- Commit, push and release only when the owner asks.
