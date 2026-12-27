#!/usr/bin/env bash
# Starts the release build on an Android TV emulator, walks through it with remote keys and takes pictures.
# Needs Linux with KVM and the Android SDK; made for CI. Fails when the app does not start or crashes.
set -euo pipefail
cd "$(dirname "$0")"

app=io.github.kalkanozgur.radiolet
image='system-images;android-28;android-tv;x86' # Android 9, what the older TV sticks run
tools=$ANDROID_HOME/cmdline-tools/latest/bin
out=build/smoke
export PATH="$ANDROID_HOME/platform-tools:$PATH" ANDROID_AVD_HOME="$PWD/build/avd"
mkdir -p "$out" "$ANDROID_AVD_HOME"

"$tools/sdkmanager" emulator "$image" < <(yes 2> /dev/null) > /dev/null
echo no | "$tools/avdmanager" create avd --force --name tv --device tv_1080p --package "$image"
"$ANDROID_HOME/emulator/emulator" -avd tv -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect > "$out/emulator.txt" 2>&1 &
trap 'adb logcat -d > "$out/log.txt" || true; adb emu kill || true' EXIT

rm -f "$out/key"
keytool -genkeypair -keystore "$out/key" -storepass android -alias test -keyalg RSA -dname CN=test
"$ANDROID_HOME/build-tools/37.0.0/apksigner" sign --ks "$out/key" --ks-pass pass:android \
    --out "$out/app.apk" app/build/outputs/apk/release/app-release-unsigned.apk
rm "$out/key"

timeout 300 adb wait-for-device shell 'while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 2; done'
adb install "$out/app.apk"

picture() { sleep 3; adb exec-out screencap -p > "$out/$1.png"; }
key() { adb shell input keyevent "$1"; }
expect() { # the screen that must have the focus now
    sleep 1
    adb shell dumpsys window | grep mCurrentFocus | tee "$out/focus.txt"
    grep "$1" "$out/focus.txt" > /dev/null || { echo "expected $1"; failed=1; }
}
failed=0
# After a crash at launch the wait for the first picture never ends.
launch() { timeout 60 adb shell am start -W -n "$1" || { echo "did not start"; failed=1; }; }

adb logcat -b crash -c
# Found the way the TV launcher finds it.
screen=$(adb shell cmd package resolve-activity --brief -a android.intent.action.MAIN \
    -c android.intent.category.LEANBACK_LAUNCHER "$app" | tail -1 | tr -d '\r')
launch "$screen"
picture 1-start
key DPAD_DOWN; key DPAD_CENTER; sleep 5
picture 2-playing
key MENU
picture 3-menu
expect PopupWindow
key BACK
expect MainActivity
key DPAD_UP; key DPAD_UP; key DPAD_CENTER # from the first row up to the search button
picture 4-search
expect SearchActivity

# Android 9 cannot hold a key from here, so the long press is a touch on the first row.
adb shell am force-stop "$app"
launch "$screen"
sleep 2
adb shell input swipe 960 510 960 510 1000
picture 5-long-press
expect PopupWindow
key BACK
expect MainActivity

# A shared station asks first, and the remote can answer.
adb shell "am start -W -n $app/.MainActivity -a android.intent.action.VIEW -d 'https://kalkanozgur.github.io/radiolet/#station=Radyo+Eksen'"
picture 6-shared
adb exec-out uiautomator dump /dev/tty | grep -F 'Shared station · Radyo Eksen' > /dev/null || { echo 'no shared station'; failed=1; }
key BACK
expect MainActivity

# The emulator's own TV apps crash too, so only this app counts.
adb logcat -d -b crash > "$out/crash.txt"
if grep -A 20 "Process: $app" "$out/crash.txt"; then exit 1; fi
adb shell pidof "$app"
exit $failed
