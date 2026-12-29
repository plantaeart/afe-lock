<img src="assets/logo/afe-lock.svg" alt="afe-lock: a roaring padlock guard" width="128">

# afe-lock

Block distracting apps for a chosen period, on Linux, Windows and Android. Simple, local, no account.

**Status: early development.** Proven on Linux (GNOME on Wayland) only, built from source with [Nix](https://nixos.org).

## Planned

- Profiles of apps: locked on a weekly schedule or once a daily time is used up, with "lock now".
- Unlock by waiting for the end, after a delay, or with a printed code. Unlock everything until the next period, or only for a few minutes.
- Desktop and phone paired by scanning a QR code, then synced directly and encrypted.
- Two strengths: Medium (survives a reboot) and Hard (also resists stop and uninstall).
- AFE color palettes, light and dark.
- Built in Rust with [GPUI](https://gpui.rs). Android releases through [Obtainium](https://github.com/ImranR98/Obtainium).

Scope, decisions and phases: [docs/plan.md](docs/plan.md).

## Try it on Linux

afe-lock sees windows through the [Window Calls](https://extensions.gnome.org/extension/4724/window-calls/) GNOME extension: install and enable it first.

```bash
nix develop --command just install     # build, start the service, add the menu entry
nix develop --command just uninstall   # remove both; what you set up is kept
```

Then open afe-lock from the app menu. The service keeps locking with the window closed.

The Windows build is written but **has never run on a Windows computer**: [docs/windows-checklist.md](docs/windows-checklist.md) says how to try it.

The Android app is written but **has only run on a virtual phone**: [docs/android-checklist.md](docs/android-checklist.md) says how to try it.

## Development

```bash
direnv allow        # or: nix develop
just verify         # every check
```

Entering the shell accepts the Android SDK licence. `AGENTS.md` holds the layout and rules; `specs/` says what the app does.

## License

[MIT](LICENSE). Bundled agent skills keep their own licences: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
