<img src="assets/logo/afe-lock.svg" alt="afe-lock: a roaring padlock guard" width="128">

# afe-lock

Block distracting apps for a chosen period, on Linux, Windows and Android. Simple, local, no account.

**Status: early development.** There is nothing to install yet.

## Planned

- Profiles of apps, with weekly schedules, "lock now" and daily time limits.
- Unlock by waiting for the end, after a delay, or with a printed code. Unlock everything until the next period, or only for a few minutes.
- Desktop and phone paired by scanning a QR code, then synced directly and encrypted.
- Two strengths: Medium (survives a reboot) and Hard (also resists stop and uninstall).
- AFE color palettes, light and dark.
- Built in Rust with [GPUI](https://gpui.rs). Android releases through [Obtainium](https://github.com/ImranR98/Obtainium).

Scope, decisions and phases: [docs/plan.md](docs/plan.md).

## Development

```bash
direnv allow        # or: nix develop
just verify         # every check
```

Entering the shell accepts the Android SDK licence. `AGENTS.md` holds the layout and rules; `specs/` says what the app does.

## License

[MIT](LICENSE). Bundled agent skills keep their own licences: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
