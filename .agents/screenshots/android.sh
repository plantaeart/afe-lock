# shellcheck shell=bash disable=SC2034
# Scenes of the phone app for the afe-screenshots skill (`just phone-shots`). A debug build shows any of them by name,
# on made-up data, so they are the same on every phone and no personal data is pictured.
PACKAGE=io.github.plantaeart.afelock.test
ACTIVITY=io.github.plantaeart.afelock.MainActivity

setup() { adbd install --user current -r "$ROOT/crates/android/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk" >/dev/null; }
teardown() {
	open --es picture live
	ash input keyevent KEYCODE_HOME
}

# The names are those of `fake::PAGES`, and two that only a phone has.
scenes() {
	local page
	for page in "$@"; do
		open --es picture "$page"
		await_front && pause 1 && snap "$page"
	done
}

shot_home() {
	scenes 01-home-locked 02-home-waiting 03-home-ready 04-home-first-run 23-home-lock 25-home-unlocked \
		30-home-unlockable 37-home-several
}
shot_groups() {
	scenes 05-groups 06-group-name 07-group-list 08-group-grid 09-group-icons 10-group-review 33-group-list-paired
}
shot_profiles() {
	scenes 11-profiles 12-guide-name 13-guide-groups 14-guide-blocking 15-guide-unlock 16-guide-summary \
		17-profile-review 18-profile-edit 28-guide-type 29-guide-limits 34-profiles-paired 36-profile-wheel \
		38-profiles-opened
}
shot_focus() { scenes 19-focus 20-focus-new 21-focus-review 22-focus-running; }
shot_settings() { scenes 24-settings 31-settings-paired 32-settings-code 35-settings-success 39-settings-update; }
shot_phone() { scenes 26-block 27-permissions; }
