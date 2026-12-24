#!/bin/bash
# Starts a pretend phone and tries the app on it, see screens/app.ts.
# Usage: scripts/try-app.sh <APK for trying> <APK for publishing>. Needs the Android tools at ANDROID_HOME.
set -euo pipefail
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
# one place for both tools: on GitHub they would look for the pretend phone in two
export ANDROID_AVD_HOME="$HOME/.android/avd"
image="system-images;android-36;google_apis;x86_64"

(yes || true) | sdkmanager --install emulator platform-tools "$image" > /dev/null
mkdir -p "$ANDROID_AVD_HOME"
echo no | avdmanager create avd --force --name phone --package "$image" --device pixel_6
# The camera of the pretend phone looks into a room. This hangs its picture right in front, where the code will be.
cat > "$ANDROID_HOME/emulator/resources/Toren1BD.posters" <<'POSTERS'
poster wall
size 1 1
position 0 0 -1.4
rotation 0 0 0
default poster.png
POSTERS

mkdir -p test-results
emulator -avd phone -no-window -no-audio -no-boot-anim -no-snapshot -no-metrics -gpu swiftshader_indirect -camera-back virtualscene > test-results/phone.log 2>&1 &
phone=$!
trap 'kill $phone 2> /dev/null || true' EXIT
for second in $(seq 1 420); do
  [ "$(adb shell getprop sys.boot_completed 2> /dev/null || true)" = 1 ] && break
  if [ "$second" = 420 ] || ! kill -0 $phone 2> /dev/null; then
    echo "The pretend phone did not start. Its last words:"
    tail -n 40 test-results/phone.log
    exit 1
  fi
  sleep 1
done
echo "The pretend phone started after about $second seconds"
adb shell input keyevent KEYCODE_MENU
node screens/app.ts "$@"
