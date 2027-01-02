# Changelog

The format is [Keep a Changelog](https://keepachangelog.com); versions follow
[semver](https://semver.org). Settings shows the version on each device.

## [Unreleased]

## [0.8.0] - 2027-01-02

### Added

- On the phone, the notification says which profile is about to lock and at what hour, during
  the warning time before its set hours.

### Changed

- The warning names the profiles or Focus about to lock, no longer each app.

### Fixed

- A blocked browser closes even while one of its web apps is open, when that web app runs in a
  data folder of its own. That web app is left alone, and can be opened during the lock.

## [0.7.0] - 2027-01-01

### Added

- "Stay locked" beside a running or finished unlock wait, on Home and Focus: the wait is
  dropped, and a given-up emergency unlock is not used up.
- On the phone, a locked app in the floating window you use is closed, then its block screen
  shows. In split view, or in a window you are not using, it is covered.

### Changed

- The phone's notification names the locked profiles instead of the apps.
- On the phone, AFE lock stays in the foreground during a lock.

### Fixed

- On the phone, when Android or the phone maker kills AFE lock, it blocks again within about
  10 seconds instead of minutes.
- On the phone, after a restart without its screens, the notification and the first block
  screen speak the phone's language instead of English.

## [0.6.1] - 2026-12-31

### Added

- A short message after each action (save, delete, lock, unlock, Focus, settings, pairing,
  keys) and after a refusal, with a line that empties as its time runs out.
- A "×" in the app search that empties it.
- On the phone, the notification shows the guard's face for the state: nothing locked, locked,
  a running Focus, or unlocked for a while.

### Changed

- On a computer, the icons to pick stand ten to a line across the page, and the picked one is
  bigger, in line with them.
- On a 12 hour clock, AM and PM are two buttons beside each hour of a schedule.
- On a computer, pages no longer show the guard at the top right; phones keep it.

## [0.6.0] - 2026-12-31

### Added

- French, beside English: AFE lock follows the device's language, or the one chosen in
  Settings, "Language". This covers every screen, the warning and block screens, the tray menu,
  phone notifications and the menu of a text field.
- On a computer, "Pick time" unfolds wheels for the start and end of a schedule's hours.
- On a computer, a typed hour takes its ":" by itself: `1945` reads `19:45`, and an impossible
  digit is refused.

### Changed

- On a computer, a wheel on a page is dimmed and lets the page scroll until it is clicked.
- Wheels for a length of your own unfold in the middle of the page, and fold away by their
  button, Escape or Enter.

### Fixed

- One click of a mouse wheel moves a wheel by one value, not three.

## [0.5.0] - 2026-12-31

### Added

- Settings ends with a version card: the guard, the version and "Check for updates". The app
  also checks when it opens and every 6 hours.
- A newer version puts a dot on Settings, and on a computer a button in the window's header.
  After updating, "Restart AFE lock" starts the new one.
- 20 more icons for groups, profiles and Focus.
- On Linux, the guard sits in the top bar while AFE lock runs: a click opens the app.
- On a phone, a silent notification says what is locked and until when, or that nothing is.

### Changed

- Every icon is redrawn like the guard.
- What a lock does with an open app reads "Close" or "Minimize" (it read "Fold").

### Fixed

- A paired device's new version shows at its next exchange, not only once data changes.
- On a phone, text fields behave like the phone's own: a tap anywhere opens the keyboard,
  a selection is highlighted with two ends to drag, and a finger slid along the field moves
  the cursor.
- On a phone, "Check for updates" shows that it is looking and what it found, and a lost
  connection no longer hides a release already found.
- A lock started on a paired device warns an app open here first: it could be closed at once.
- A Windows app from the Store is asked to close at once, and "Check for updates" says on
  Windows where new versions are.
- On Linux, the block screen has the app's logo in the dock, not a gear, and the warning has
  no place in the dock at all.
- On a computer, the warning opens in the top right corner: it no longer shows in the middle
  of the screen first.
- On a phone, the block screen covers a locked app at once and stays: it could close itself
  right away when the app was already in memory.
- On a phone, Back on the block screen leaves it, instead of moving through the pages under
  it.
- An app added to a lock that is already running is closed at once, without a new warning.
- On a computer, a locked app is ended without being asked to close, so it cannot stay open
  behind an "are you sure". A browser that also runs a free web app is asked once, and
  minimized.

## [0.4.0] - 2026-12-30

The first release to download.

### Added

- While a paired device's icons arrive, each one spins and a bar counts them, as 34/137,
  then turns green once they are all there.
- The phone asks to use your Wi-Fi when pairing, so sharing goes straight to the computer.
  Settings keeps saying whether it does, with an On or Off badge, a button to turn it on or
  off, and help saying how.
- On the phone, Settings shows beside "What AFE lock needs" which steps are done, off or
  waiting for a restart.
- Ready-made Focus: Pomodoro Work, Pomodoro Study and Wind down. Starting one makes groups of
  the social, games, video, shopping, messaging or news apps found on your devices.
- On a computer, the window's header shows only the logo, in the middle.
- Releases to download: a signed app for Android and a program for Linux. Settings says when
  a newer one is out; a Linux computer installs it in one press, a phone opens Obtainium.

### Changed

- Icons of a paired device are fetched in small batches, one after the other without pauses.
- The left menu of the computer's window is square on the window's side.
- The emergency unlock's wait and open time are chosen per profile (20 min, 30 min or 1 hour,
  1 hour at first) and shown on its card. Confirmed, it opens everything for that time, then
  locks again, instead of staying open until the next lock.

### Fixed

- On the phone, opening the app right after an update could show an empty screen or close it.
- Chosen apps shown as icons alone no longer touch each other.
- After importing a backup with no phone paired, groups looked empty: their apps are now
  shown, with a red cross, under the names and icons the backup carries.

## [0.3.0] - 2026-12-30

### Added

- A backup now keeps this device's colours and clock.

### Changed

- The app is shown as "AFE lock", with its mark and version number in Settings.
- Lock times, daily times and the time to confirm within are rolled on hour and minute
  wheels instead of typed.
- The guard stands at the top right, after the page's button; on a phone that button is a "+".
- A profile's Edit, Lock and Delete are icons on one line.
- The phone's step bar is easier to hit.

### Fixed

- Export and Import did nothing on the phone.
- The laptop's app icons never reached a paired phone on a slow connection, and the phone
  kept an old address for the computer.
- The guard was jagged.

## [0.2.0] - 2026-12-30

### Added

- Pair a phone with a computer by QR code, and share profiles, groups, locks and app icons.
- A card for the paired device with its name, maker, model and version; it can be renamed.
- Phone and computer marks on apps and groups, and an All / Phone / Computer filter.
- Hour wheels on the phone, and a 12 or 24 hour clock setting.
- The version in Settings.

### Changed

- Unlocking: after the wait and the confirm, the profile is "Unlockable": still locked
  until you open it for 5, 15 or 30 minutes, unlock it for good, or relock it. "Unlock
  until the next lock" and the profile's unlock time are gone.
- The time to confirm within can be your own.
- Removing a paired device removes its apps from your groups; only one phone and one
  computer can be paired.
- New groups, profiles and Focus no longer put the keyboard in their name.
- The guard is at the top of every page.
- Home shows what is running first (a ring for one profile, equal cards for several), then
  today's time with each line's app icons, then the profiles that are not running.
- Profiles are rows, the running ones first; tap one for its details, Edit, Lock and Delete.
- Waiting to unlock fills a button smoothly instead of showing a second ring, and cards fold
  open and away as profiles start and stop.
- The phone app is an optimised build, and its long app list scrolls much faster.

### Fixed

- The logo shows in the app menu even when another app left an old icon index.
