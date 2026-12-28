# Plan

## Scope

| Topic | Decision |
| --- | --- |
| Platforms | Linux (GNOME/Wayland first), Windows, Android |
| UI | GPUI; on Android inside Tauri through `tauri-plugin-gpui` |
| Blocks | apps only, no websites |
| Focus time | standalone focus sessions (custom length, Pomodoro, stopwatch, more), on phone, computer or both (`S-CORE-005`) |
| Triggers | weekly or one-off dated intervals, "lock now", daily limits |
| Limits | time in front; per device or a budget shared by a group of desktop and mobile apps |
| Unlock | wait until the end, or delay then confirm; with a phone, the barcode of a real product or an NFC tag it reads; per profile |
| Unlock effect | until the next lock period, or for X minutes then relock |
| Already-open apps | per profile, for each of its groups: close (default) or fold (minimise; a phone closes instead), after a warning of 0 to 10 minutes (1 by default) |
| Strength | Medium or Hard, per profile, on all three platforms |
| Sync | QR pairing, encrypted peer-to-peer (iroh), no account; profiles and lock state |
| On a blocked app (Android) | stay on the home page it was opened from: Back, then Home only if the app is still in front |
| Releases | signed APK (Obtainium), Windows installer, Linux AppImage |
| Data | SQLite on each device; every paired device keeps a full copy, the others' app lists included |
| Recovery | a new or replaced device pairs with a surviving one, gets everything back and can take over the lost device's place; restoring never lifts an active lock |

## Extra features

| Feature | When |
| --- | --- |
| Ready-made profiles (Work, Study, Sleep) | version 1 |
| Your own message on a block | version 1 |
| Backup file: export and import | version 1 |
| Usage stats per app and group | version 2 |
| Pause before opening, instead of a block | version 2 |
| Opens per day | later |
| Short visits: an app closes after a few minutes | later |
| Guard face that reacts to repeated tries | later |
| One-tap start: phone quick-settings tile, desktop tray | later |
| Silence notifications of blocked apps (new phone permission) | later |
| Place-based lock, by Wi-Fi (needs location on the phone) | later |

## Platform limits

- Android cannot force-close another app: "close" leaves it (Back, then Home), and a phone has no fold. Hard mode uses device admin and guards the app's own settings pages.
- GNOME/Wayland needs the Window Calls extension to cover, minimise or politely close windows and to count time in front.
- A shared budget can overshoot while a device is offline; devices sync only when both are online.

## Pinned versions

`gpui-pre` 0.3.9, `gpui-component` 0.8.0, `tauri-plugin-gpui` 0.1.1. Change them together.

## UI components

`Base*` components own one control each and are the only users of `gpui-component` (today for the text field); `Complex*` components are built from `Base*`; screens use both. `just gallery` shows them all. See `AGENTS.md`.

## Phases

0. Setup.
1. Throwaway proof. Passes only if, on a flagship and a low-end Android phone: GPUI draws, takes touch and keyboard input and scrolls a 100-app list smoothly; the Kotlin service sends a blocked app home with the afe-lock screen closed and gets the verdict from Rust; a QR code scans; "lock now" still arrives after 30 minutes with the screen off; and the same GPUI version opens a window on Linux. If it fails, stop and decide.
2. Logo.
3. Core (`S-CORE`, `S-SAFE`). Records carry a stable id, a change time and a deletion marker from the start, so replication and recovery need no rewrite.
4. Desktop (`S-DESK`, `S-UI`).
5. Android (`S-AND`).
6. Sync and recovery (`S-SYNC`): the SQLite stores replicate; a test wipes one device and restores it from the other.
7. Hard mode on Linux, Windows and Android (`S-HARD`).
8. Release (`S-OPS`).

## Findings from the proof

- Never register the Android context from Rust (`install_android_jni_context`): Tauri already does, and a second registration aborts the process. A restarting service turns that into a crash loop.
- A panic must not cross a JNI function: catch it there.
- At first launch the top inset is zero until the insets change (the keyboard opens), so the status bar covers the header.

## Main risks

- `tauri-plugin-gpui` is young: phase 1 decides.
- Phone makers kill background apps: permanent notification and battery exemption.
- Android Advanced Protection disables the blocking service; sideloaded apps need "restricted settings" allowed; developer verification needs the "advanced flow" from 2027.
- A bug must never lock a user out: never-block list, expiring locks, fake processes in tests.
- Changing the clock must not skip a lock.
