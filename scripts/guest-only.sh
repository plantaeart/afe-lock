#!/usr/bin/env bash
# A real phone is only tested in its Guest user (AGENTS.md). Run this, or source it and call
# `guest_only` before each adb command. The virtual phone always passes.

guest_only() {
	local serial user flags
	serial=$(adb get-serialno </dev/null) || return 1
	case "$serial" in emulator-*) return 0 ;; esac
	user=$(adb shell am get-current-user </dev/null | tr -d '\r')
	# A Guest is told by flag 4, not by its name, which the phone translates.
	flags=$(adb shell pm list users </dev/null | tr -d '\r' |
		sed -n "s/.*UserInfo{$user:.*:\([0-9a-fA-F]*\)}.*/\1/p")
	if [ -n "$flags" ] && (((16#$flags & 4) != 0)); then return 0; fi
	echo "refused: the phone $serial is not on its Guest user (user ${user:-unknown}). Run: just phone-guest on" >&2
	return 1
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then guest_only; fi
