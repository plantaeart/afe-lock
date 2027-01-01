#!/usr/bin/env bash
# Tries the app on a real phone in its Guest user, so nothing of the owner's is ever on screen.
# Usage: phone-guest.sh on|off     (the phone named by ANDROID_SERIAL, or the only one plugged in)
#   on   creates or reuses the Guest, switches to it, keeps its screen on, installs the test app
#        for the Guest alone and lets it see the app in front. On any failure it goes back to
#        the owner and says so: nothing must be tested then.
#   off  goes back to the owner and DELETES the Guest user, with all its data.
set -euo pipefail

# A name of its own: a plain APK left in the shell would install another app.
APK="${GUEST_APK:-$(cd "$(dirname "$0")/.." && pwd)/crates/android/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk}"
APP=io.github.plantaeart.afelock.test
SERVICE=$APP/io.github.plantaeart.afelock.BlockService

die() { echo "$*" >&2; exit 1; }
ash() { adb shell "$@" </dev/null | tr -d '\r'; }
current() { ash am get-current-user; }
# A Guest is told by flag 4, not by its name, which the phone translates.
guest() {
	ash pm list users | sed -n 's/.*UserInfo{\([0-9]*\):.*:\([0-9a-fA-F]*\)}.*/\1 \2/p' |
		while read -r id flags; do
			if (((16#$flags & 4) != 0)); then echo "$id"; fi
		done
}
switch_to() {
	ash am switch-user "$1"
	for _ in $(seq 30); do
		if [ "$(current)" = "$1" ]; then return; fi
		sleep 1
	done
	die "the phone did not switch to user $1"
}

# Just after an install the phone may drop the write without a word: written until it is kept.
allow() {
	for _ in 1 2 3 4 5; do
		ash settings --user "$1" put secure enabled_accessibility_services "$SERVICE"
		ash settings --user "$1" put secure accessibility_enabled 1
		sleep 3
		if [ "$(ash settings --user "$1" get secure enabled_accessibility_services)" = "$SERVICE" ]; then
			return 0
		fi
	done
	return 1
}

off() {
	local id
	id=$(guest)
	if [ -z "$id" ]; then
		echo "no Guest user: nothing to delete"
		return
	fi
	# shortcut: back to the owner (user 0), not to another user who may have started this.
	if [ "$(current)" != 0 ]; then switch_to 0; fi
	ash pm remove-user "$id" >/dev/null
	[ -z "$(guest)" ] || die "the Guest user $id is still there: remove it in Settings, Users"
	# Its code stays on the phone after its only user is gone. Removing it says it failed, and
	# works: what is left is what counts.
	if ! ash pm list packages --user 0 | grep -qx "package:$APP"; then
		adb uninstall "$APP" >/dev/null 2>&1 || true
		! ash pm list packages -u | grep -qx "package:$APP" || die "$APP is still on the phone: adb uninstall $APP"
	fi
	echo "Guest deleted; the phone is back on the owner (unlock it)"
}

on() {
	local max id
	[ -f "$APK" ] || die "no app to install: $APK (build it: just android aarch64)"
	max=$(ash pm get-max-users | grep -o '[0-9]*$')
	[ "${max:-1}" -gt 1 ] || die "this phone has no multiple users"
	# A half-made setup is taken down again.
	trap 'off; echo "phone-guest on FAILED: the phone is back on its owner, test nothing" >&2' EXIT
	id=$(guest)
	if [ -z "$id" ]; then
		ash pm create-user --guest Guest >/dev/null
		id=$(guest)
		[ -n "$id" ] || die "the phone refused a Guest user: allow it in Settings, Users"
	fi
	switch_to "$id"
	ash input keyevent KEYCODE_WAKEUP
	ash wm dismiss-keyguard
	# The longest there is; it goes away with the Guest.
	ash settings --user "$id" put system screen_off_timeout 2147483647
	adb install --user "$id" -r -g "$APK" >/dev/null
	allow "$id" || die "the accessibility permission did not turn on"
	ash am start -n "$APP/io.github.plantaeart.afelock.MainActivity" >/dev/null
	trap - EXIT
	echo "the phone is on the Guest user ($id) with the test app; when done: just phone-guest off"
}

case "${1:-}" in
on) on ;;
off) off ;;
*) die "usage: phone-guest.sh on|off" ;;
esac
