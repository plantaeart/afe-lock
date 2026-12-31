<img src="assets/logo/afe-lock.svg" alt="AFE lock: a roaring padlock guard" width="128">

# AFE lock

Lock your distracting apps for a while, on your Android phone and your Linux computer.
No account, no ads, no tracking.

<img src="docs/screenshots/home.png" alt="Home: a locked profile with the time left, today's time limits and two profiles to lock" width="100%">

<p>
<img src="docs/screenshots/focus.png" alt="Focus: saved and ready-made focus sessions" width="49%">
<img src="docs/screenshots/profiles.png" alt="Profiles: locked and waiting profiles with their schedules" width="49%">
</p>

*The computer app, on made-up data. The phone shows the same screens.*

## What it does

- **Profiles** lock groups of apps: on a weekly schedule, once a daily time is used up, or right now.
- **Getting out takes effort.** Unlock by waiting, or with a barcode or NFC tag you keep far away (not yet tried on a real phone). An emergency unlock is there once a week.
- **Focus** sessions: timer, Pomodoro or stopwatch, with three ready-made ones.
- **English or French**, following your device or chosen in Settings.
- **Phone and computer together:** pair them from Settings with a QR code and they share profiles, locks and time used. Run the same version on both.

## Install

Downloads are on the [releases page](https://github.com/plantaeart/afe-lock/releases/latest).

### Android phone

Tried on one phone so far (OnePlus 13, Android 17). Only 64-bit ARM phones, which is nearly all recent ones.

1. Install [Obtainium](https://github.com/ImranR98/Obtainium/releases/latest), an app that installs and updates apps from GitHub.
2. [Add AFE lock to Obtainium](https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/plantaeart/afe-lock), or paste `https://github.com/plantaeart/afe-lock` into its "Add app" page, then install.
3. Open AFE lock and follow "What AFE lock needs". If Android calls the accessibility switch a restricted setting: open the app's info page, the three dots, "Allow restricted settings".

### Linux computer

Needs GNOME on Wayland, the [Window Calls](https://extensions.gnome.org/extension/4724/window-calls/) extension (install and enable it first), and a distribution from 2024 or later (glibc 2.39). With the [AppIndicator](https://extensions.gnome.org/extension/615/appindicator-support/) extension, AFE lock also shows an icon in the top bar.

Download `afe-lock-…-linux-x86_64.tar.gz` from the releases page, then:

```bash
mkdir afe-lock && tar -xzf afe-lock-*-linux-x86_64.tar.gz -C afe-lock
./afe-lock/afe-lock install
```

AFE lock is now in your app menu, and keeps locking with its window closed. To remove it, run `~/.local/bin/afe-lock uninstall`; what you set up is kept.

### Windows

Written, but never run on a Windows computer, so there is no download yet.

## Updates

The end of Settings shows your version and a "Check for updates" button. When a newer version is out, Settings gets a dot, and the computer's window an "Update" button in its header. On Linux it installs in one press, then "Restart AFE lock"; on the phone, Obtainium installs it.

## Good to know

- **Every lock ends at its end time**, and the phone dialer, launcher and system settings are never blocked.
- **It is a speed bump, not a prison.** Uninstalling AFE lock, or turning its accessibility service off on the phone, ends the blocking.
- **Privacy:** your data stays on your devices. The app uses the network for two things only: the app asks GitHub for the newest version when it opens, every 6 hours while open and when you press "Check for updates", and paired devices talk to each other, encrypted end to end, finding each other through the public servers of [iroh](https://www.iroh.computer).

## Build it yourself

With [Nix](https://nixos.org):

```bash
nix develop --command just install           # Linux: build and install
nix develop --command just android-release   # the phone app
nix develop --command just verify            # every check
```

The shell accepts the Android SDK licence. `AGENTS.md` holds the layout and rules, `specs/` says what the app does, [docs/plan.md](docs/plan.md) where it goes.

## License

[MIT](LICENSE). Each release ships the licences of the libraries it bundles. Bundled agent skills keep their own: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
