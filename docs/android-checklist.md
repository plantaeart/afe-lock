# Android checklist (manual)

**afe-lock has been tried on one real phone, not with this whole checklist. Treat a phone as unproven until this is run on it and its result column is filled in.**

The rules are `specs/android/`, `specs/core/`, `specs/safe/` and `specs/ui/`. A failed check is a bug: add a failing test that carries the spec code, fix it, run the whole table again, and keep the failure text in the table.

## What is already known

- On an Android 16 virtual phone, `just phone` then `just android-e2e` passes: a free app stays, a locked one is left for the block screen, also after an update and a restart.
- The virtual phone has no NFC, and its camera shows a made-up scene: **no barcode or tag has ever been read**.
- How OnePlus and Samsung stop background apps is unknown.

## Install

On the phone: enable Developer options, then USB debugging, plug it in and accept the computer's key.

```bash
nix develop --command just android aarch64
nix develop --command adb install -r crates/android/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
```

If Android calls the accessibility switch a restricted setting: the app's info page, the three dots, "Allow restricted settings".

Lock **Calculator** and **Clock** only. To remove afe-lock and all it holds, uninstall it from the phone.

## Run these first

The same on every phone, with the screen unlocked. They try the debug build, "AFE lock TEST", a package of its own: the app in use and its data are not touched. Both leave the phone as they found it: other accessibility services stay on, and the test app's own data is put back.

```bash
nix develop --command just phone-check   # blocking, staying on, cost: target/phone-check/<model>/report.md
nix develop --command just phone-shots   # every screen on made-up data, dark and light
# On a real phone both refuse to run outside its Guest user: `just phone-guest on` first,
# read that it succeeded, and `just phone-guest off` when done.
```

`phone-check` locks the calculator for 10 minutes at most. Its last minute is measured with the screen off: leave the phone alone until it ends; a phone with a PIN ends locked. It reads the cost with the cable in, which is not how a phone is used: for real battery use, unplug it, use it for an hour, plug it back and read `adb shell dumpsys batterystats io.github.plantaeart.afelock.test`.

## Checks by hand

| Check | Expected | OnePlus 13 Pro | Galaxy S22 |
| --- | --- | --- | --- |
| First start | one list: accessibility, no battery limit, and "Starts by itself" (OnePlus, Samsung), each green, red or "not checked yet"; its steps match the phone's menus | | |
| Restart the phone, open afe-lock, then Settings, "What afe-lock needs" | "Starts by itself" is green; with auto launch (OnePlus) or never sleeping (Samsung) off before the restart, note whether it is red | | |
| Look | the header is below the status bar, light and dark follow the phone, lists scroll smoothly | | |
| App picker | the apps of the launcher with their names and icons | | |
| Group and profile | made by touch with the keyboard, still there after closing the app | | |
| Back in an editor with changes | asks before dropping them | | |
| Lock now, then open Calculator | left within 2 seconds for the block screen, which gives the free time and the message | | |
| Open a locked app twice by its icon, leaving the block screen each time | the block screen shows and stays both times; "Back to work" and Back go home | | |
| Lock with a warning while Calculator is in front | countdown above it, touches go through, then it is left | | |
| Daily time of 1 minute | counts only while the app is in front and the screen is on | | |
| Phone, home screen, Settings, keyboard and afe-lock in the locked group | none is ever left | | |
| Settings, "Pair with a computer", scan the code on the computer | each lists the other in Settings | | |
| Paired: "Lock now" on the computer, then open Calculator on the phone | left within 10 seconds; unlocking on either opens both | | |
| Unlock by waiting | wait, confirm: unlockable, still blocked; pick 5 min: the app opens and locks again after | | |
| "Unlock for good", then "Relock" on another run | for good: stays open; Relock: blocked again at once | | |
| Emergency unlock | offered to confirm 1 hour after asking; refused again within 7 days | | |
| Register a barcode | the camera opens upright and reads a product | | |
| Unlock with the barcode | another barcode is refused, the registered one makes the profile unlockable | | |
| Register an NFC tag | held to the phone, it is kept; a bank card is refused | | |
| Unlock with the tag | with NFC off it says so; the registered tag makes the profile unlockable | | |
| Swipe the app away from recents, during a lock | still left | | |
| 30 minutes with the screen off, then open Calculator | still left | | |
| A night unused, then open Calculator | still left | | |
| Restart the phone during a lock | left without opening afe-lock | | |
| Change the clock by hand during a lock | the lock keeps its real duration | | |
| Tap the edge of a name or search box, then Back, then tap it again | the keyboard opens each time | | |
| Hold a word in a box, drag each end of the selection | the selection follows the finger | | |
| First start after install: hold a word in a box | the word is highlighted | | |
| Turn the screen off on a block screen, then on and unlock | the block screen is still there; Back goes home, not to the locked app | | |
| First start on Android 13 or later, then allow notifications; lock the calculator, wait it out | one silent notification: "Nothing is locked", then "Locked: <profile>, Free at …", then "Nothing is locked"; swiped away, it comes back | | |
| Lock the calculator, then open it in a floating window (recents, ••• on its card) | the window closes by itself and the block screen shows; no thumbnail is left in a corner | | |
| The calculator in split view beside a free app | its half is covered, the other works; a tap on the cover opens the block screen | | |
| During a lock, leave the phone in normal use for a day, then plug it in: `adb shell dumpsys activity exit-info <package>` | the calculator is never usable for more than 10 s after a kill (`o-kill`) | | |
| Slide a finger along a box that has the cursor, with and without a selection | the cursor follows the finger; the page still scrolls up and down | | |
