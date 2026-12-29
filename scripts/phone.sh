#!/usr/bin/env bash
# Starts the virtual phone and waits for it; extra arguments go to the emulator.
# Run in the emulator shell: `just phone` (add `-window` to see it).
set -euo pipefail
cd "$(dirname "$0")/.."

export ANDROID_USER_HOME="$PWD/target/android-home"
export ANDROID_AVD_HOME="$ANDROID_USER_HOME/avd"
mkdir -p "$ANDROID_AVD_HOME"

if [ ! -e "$ANDROID_AVD_HOME/afe-lock.ini" ]; then
  echo no | avdmanager create avd --name afe-lock --device pixel_7 \
    --package "system-images;android-36;google_apis;x86_64"
fi

window=-no-window
if [ "${1:-}" = -window ]; then
  window=
  shift
fi

# Its daemon would otherwise keep our output open for ever.
adb start-server >/dev/null 2>&1

# The default graphics crash the emulator here, and without guest Vulkan GPUI cannot draw.
# shellcheck disable=SC2086 # an empty $window must vanish
nohup emulator -avd afe-lock $window -no-audio -no-boot-anim -no-snapshot \
  -gpu swangle_indirect "$@" >"$ANDROID_USER_HOME/emulator.log" 2>&1 &
# -e: the virtual phone, also with a real one plugged in.
until [ "$(timeout 3 adb -e shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do
  kill -0 $! 2>/dev/null || { tail "$ANDROID_USER_HOME/emulator.log"; exit 1; }
  sleep 2
done
echo "phone ready"
