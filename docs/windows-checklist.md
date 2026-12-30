# Windows checklist (manual)

**afe-lock has never run on Windows. Treat it as unproven until this is run on a real machine and the result column is filled in.**

For whoever runs it (person or agent): the goal is the same behavior as on Linux. The rules are `specs/desk/S-DESK-001.md` to `S-DESK-005.md`, `specs/core/` and `specs/ui/`. Read `AGENTS.md` first. A failed check is a bug: add a failing test that carries the spec code, fix it, run the whole table again, and keep the failure text in the table.

## What is already known

- The Windows build is compiled from Linux (GNU toolchain) and its core and desktop tests pass under Wine 11: `just windows`.
- Under Wine a Notepad was seen, folded and closed (`crates/desktop/tests/windows_live.rs`), and the Start menu shortcut was made.
- The window, the warning and the block screen have **never been drawn** on Windows: Wine lacks `icuuc.dll`.
- The MSVC build is checked by the `windows` CI job only, on a pull request.

## Prerequisites

- Windows 10 1903 or newer, or Windows 11; an account that is not an administrator.
- [Rust](https://rustup.rs) stable with the MSVC toolchain, and the "Desktop development with C++" workload of the Visual Studio Build Tools.
- [Git](https://git-scm.com), and [just](https://github.com/casey/just) (`winget install Casey.Just`).
- Test with **Calculator** and **Clock** only. Never lock an app the owner uses.

## Steps

In PowerShell, in the repository:

```powershell
cargo test --workspace --locked
cargo test -p afe-lock-desktop --test windows_live -- --ignored --nocapture --test-threads=1
just install
just uninstall
```

The installed program is in `%LOCALAPPDATA%\Programs\afe-lock`, the data in `%LOCALAPPDATA%\afe-lock`. To see what the service says, stop it and run `target\release\afe-lock.exe service` from a terminal.

## Checks

| Check | Expected | Result |
| --- | --- | --- |
| `cargo test --workspace` | every test passes, the window tests included | |
| Live tests | a new Notepad is seen and closed; the Start menu is listed with `.exe` ids | |
| `just install` | no error, no console window left open, no administrator prompt | |
| Start menu | "afe-lock" is there and opens the window | |
| Window | drawn with its header, resizes, light and dark follow Windows | |
| App list | installed programs with their names and icons (icons may take a minute) | |
| Calculator, opened | listed in the group picker (it is a Store app: `calculatorapp.exe`) | |
| Group and profile | made in the window, still there after closing it | |
| Lock now with Calculator open | warning in the top right corner, above the others, keyboard stays where it was; closed when it ends | |
| Open Calculator during the lock | closed at once and the block screen is shown | |
| Block screen "Unlock..." | the window opens on the lock | |
| Fold profile | the app is minimised and keeps running | |
| Unlock by waiting | wait, confirm: unlockable, still blocked; pick 5 min: app opens, locks again after | |
| Daily time | counts only while the app is in front; not while the session is locked (Win+L) or asleep | |
| Window closed | blocking and counting go on | |
| Task Manager, end the service `afe-lock.exe` | back within 10 seconds, the lock still there | |
| Start a second `afe-lock.exe service` | says it is already running and ends | |
| Restart the computer during a lock | the service starts by itself, the lock holds | |
| Change the clock by hand during a lock | the lock keeps its real duration | |
| Explorer and Settings in a group | never closed | |
| A Steam game while Steam is locked | the game is closed too | |
| Backup | export to a file and import it; refused during a lock | |
| A user name with a space or an accent | install, data and icons work | |
| `just uninstall` | no `afe-lock.exe` left in Task Manager, no Start menu entry, no `Run` entry, data kept | |

## Known gaps to look for

Found by reading the code, not yet seen.

- Web apps installed from Chrome or Edge are not listed: they are locked with their browser. Linux locks them on their own (`S-DESK-001` R1). It needs the window's AppUserModelID.
- Store apps have no Start menu shortcut: they are listed only while open, under the program's file name and with no icon.
- Programs run as administrator cannot be closed.
- Two different programs with the same file name (`launcher.exe`) count as one app.
- Windows on other virtual desktops: check that they are still seen.
- Suspended or hidden Store apps: check that they are not counted as open, nor listed as ghosts.
- A warning window that steals the keyboard, or a block screen that opens behind other windows.
- Each second the service reads every process: check its CPU use in Task Manager (Linux: about 0.5 %).
- `taskkill` in install and uninstall ends every `afe-lock.exe` of the user, an open window included.
- Reduced motion ("Animation effects" off) is not read.
