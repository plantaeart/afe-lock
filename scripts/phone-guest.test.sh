#!/usr/bin/env bash
# phone-guest.sh against a pretend phone: what it creates, installs, and deletes, and when.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -r "$tmp"' EXIT # rm-ok: our own temporary folder
export PHONE="$tmp" APK="$tmp/app.apk" PATH="$tmp:$PATH"
: >"$APK"

cat >"$tmp/adb" <<'FAKE'
#!/usr/bin/env bash
echo "$*" >>"$PHONE/calls"
case "$*" in
"shell am get-current-user") cat "$PHONE/current" ;;
"shell am switch-user "*) echo "${!#}" >"$PHONE/current" ;;
"shell pm get-max-users") echo "Maximum supported users: $(cat "$PHONE/max")" ;;
"shell pm list users")
	printf 'Users:\r\n\tUserInfo{0:Owner:4c13} running\r\n'
	[ ! -e "$PHONE/guest" ] || printf '\tUserInfo{11:Invitado:404}\r\n' ;;
"shell pm create-user --guest Guest") : >"$PHONE/guest" ;;
"shell pm remove-user 11") rm "$PHONE/guest" ;; # rm-ok: the pretend user
"shell pm list packages --user 0") [ ! -e "$PHONE/owners" ] || echo package:io.github.plantaeart.afelock.test ;;
"install "*) [ ! -e "$PHONE/broken" ] ;;
esac
FAKE
chmod +x "$tmp/adb"

phone() { # phone <most users>: a fresh phone on its owner
	echo "$1" >"$tmp/max"
	echo 0 >"$tmp/current"
	: >"$tmp/calls"
	rm -f "$tmp/guest" "$tmp/broken" "$tmp/owners" # rm-ok: the pretend phone's state
}
run() { bash "$here/phone-guest.sh" "$@" >/dev/null 2>&1; }
called() { grep -qF -- "$1" "$tmp/calls"; }
check() {
	echo "FAIL: $1" >&2
	exit 1
}

phone 4
run on || check "on failed"
[ "$(cat "$tmp/current")" = 11 ] || check "on did not switch to the Guest"
called "install --user 11 -r -g" || check "the app was not installed for the Guest alone"
called "settings --user 11 put system screen_off_timeout" || check "the screen timeout was not raised"
! called "settings put global" || check "a setting of the whole phone was changed"
run off || check "off failed"
[ "$(cat "$tmp/current")" = 0 ] && [ ! -e "$tmp/guest" ] || check "off did not go back and delete the Guest"
[ "$(grep -n 'switch-user 0' "$tmp/calls" | cut -d: -f1)" -lt "$(grep -n 'remove-user' "$tmp/calls" | cut -d: -f1)" ] ||
	check "the Guest was removed before leaving it"
called "uninstall io.github.plantaeart.afelock.test" || check "the app's code was left on the phone"

phone 4
run on || check "on failed"
: >"$tmp/owners"
run off || check "off failed"
! called uninstall || check "the owner's own test app was removed"

phone 4
run off || check "off without a Guest failed"
! called remove-user || check "off removed a user that is not a Guest"

phone 4
: >"$tmp/broken"
! run on || check "a failed install was not reported"
[ "$(cat "$tmp/current")" = 0 ] && [ ! -e "$tmp/guest" ] || check "a failed setup was left behind"

phone 1
! run on || check "a phone with one user was accepted"
! called create-user || check "a user was created on a phone with one user"

echo "phone-guest: ALL OK"
