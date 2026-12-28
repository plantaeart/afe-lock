# Plan

## Scope

| Topic | Decision |
| --- | --- |
| Platforms | Linux (GNOME/Wayland first), Windows, Android |
| UI | GPUI; on Android inside Tauri through `tauri-plugin-gpui` |
| Blocks | apps only, no websites |
| Triggers | weekly schedule, "lock now", daily limits |
| Limits | time in front; per device or a budget shared by a group of desktop and mobile apps |
| Unlock | wait until the end, delay then confirm, printed QR code (phone scans it, or type the code under it); per profile |
| Unlock effect | until the next lock period, or for X minutes then relock |
| Already-open apps | user's choice: warn then close (default), close now, or cover/minimise |
| Strength | Medium or Hard, per profile, on all three platforms |
| Sync | QR pairing, encrypted peer-to-peer (iroh), no account; profiles and lock state |
| Releases | signed APK (Obtainium), Windows installer, Linux AppImage |

## Platform limits

- Android cannot force-close another app: "close" goes to the home screen, "cover" draws over it. Hard mode uses device admin and guards the app's own settings pages.
- GNOME/Wayland needs the Window Calls extension to cover, minimise or politely close windows and to count time in front.
- A shared budget can overshoot while a device is offline; devices sync only when both are online.

## Pinned versions

`gpui-pre` 0.3.9, `gpui-component` 0.8.0, `tauri-plugin-gpui` 0.1.1. Change them together.

## Phases

0. Setup.
1. Throwaway proof. Passes only if, on a flagship and a low-end Android phone: GPUI draws, takes touch and keyboard input and scrolls a 100-app list smoothly; the Kotlin service sends a blocked app home with the afe-lock screen closed and gets the verdict from Rust; a QR code scans; "lock now" still arrives after 30 minutes with the screen off; and the same GPUI version opens a window on Linux. If it fails, stop and decide.
2. Logo.
3. Core (`S-CORE`, `S-SAFE`).
4. Desktop (`S-DESK`, `S-UI`).
5. Android (`S-AND`).
6. Sync (`S-SYNC`).
7. Hard mode on Linux, Windows and Android (`S-HARD`).
8. Release (`S-OPS`).

## Main risks

- `tauri-plugin-gpui` is young: phase 1 decides.
- Phone makers kill background apps: permanent notification and battery exemption.
- Android Advanced Protection disables the blocking service; sideloaded apps need "restricted settings" allowed; developer verification needs the "advanced flow" from 2027.
- A bug must never lock a user out: never-block list, expiring locks, fake processes in tests.
- Changing the clock must not skip a lock.
