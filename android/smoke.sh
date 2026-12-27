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
playing() { # the station the session is on, and optionally a pattern for its state
    adb shell dumpsys media_session | grep -A 25 "package=$app" > "$out/session.txt" || true
    grep -E 'description=|state=' "$out/session.txt" || true
    grep "description=.*$1" "$out/session.txt" > /dev/null || { echo "expected $1"; failed=1; }
    [ -z "${2:-}" ] || grep "PlaybackState.*$2" "$out/session.txt" > /dev/null || { echo "expected $2"; failed=1; }
}
shows() { # a text on the screen; the dump comes back empty when something moves meanwhile
    for _ in 1 2 3 4; do
        adb exec-out uiautomator dump /dev/tty > "$out/screen.xml" || true
        if grep -F "$1" "$out/screen.xml" > /dev/null; then return 0; fi
        sleep 2
    done
    echo "not on the screen: $1"; head -c 300 "$out/screen.xml"; failed=1
}
failed=0
# After a crash at launch the wait for the first picture never ends.
launch() { timeout 60 adb shell am start -W -n "$1" || { echo "did not start"; failed=1; }; }

adb logcat -b crash -c
# Found the way the TV launcher finds it.
screen=$(adb shell cmd package resolve-activity --brief -a android.intent.action.MAIN \
    -c android.intent.category.LEANBACK_LAUNCHER "$app" | tail -1 | tr -d '\r')
launch "$screen"
# The first start tells how the app is used, once; the remote walks its lines to the OK at the end.
shows 'How to use it'
picture 0-guide
for _ in 1 2 3 4 5 6 7 8 9; do key DPAD_DOWN; done
picture 0-guide-end
key DPAD_CENTER
expect MainActivity
picture 1-start
# The arrows work the radio itself: one press each to play, for the next station and back again.
key DPAD_CENTER; sleep 5
playing 'Radio Paradise Rock'
picture 2-playing
key DPAD_RIGHT; sleep 2
playing 'ROCK FM'
key DPAD_LEFT; sleep 2
playing 'Radio Paradise Rock'
key DPAD_UP
picture 3-menu
key BACK
# Down opens the stations at the one that is on; right runs over the end of the row to the fifth.
key DPAD_DOWN; for _ in 1 2 3 4; do key DPAD_RIGHT; done
picture 4-stations
key MENU
expect PopupWindow
key BACK
expect MainActivity
key DPAD_CENTER; sleep 2
playing 'SomaFM Underground 80s'
# Walking the stations changes nothing, and Back returns to what is on: there OK stops it.
key DPAD_DOWN; key DPAD_UP; key BACK; key DPAD_CENTER; sleep 2
playing 'SomaFM Underground 80s' 'state=[0-2],'
# Stopped, the favorite has nothing to do but keeps its place, so the search is always the second.
key DPAD_UP; key DPAD_CENTER
expect MainActivity
key DPAD_UP; key DPAD_RIGHT; key DPAD_CENTER
picture 5-search
expect SearchActivity
key BACK; key BACK
expect MainActivity

# Leaving the app writes its row on the home screen: three buttons and the stations.
key HOME; sleep 8
adb logcat -d -s Radiolet | grep -E 'home row: [0-9]{2} cards' || { echo "expected the home row"; failed=1; }

# Android 9 cannot hold a key from here, so the long press is a touch on the first station.
adb shell am force-stop "$app"
launch "$screen"
sleep 2
key DPAD_DOWN; sleep 1
adb shell input swipe 200 230 200 230 1000
picture 6-long-press
expect PopupWindow
key BACK
expect MainActivity

# A shared station asks first, and the remote can answer.
adb shell "am start -W -n $app/.MainActivity -a android.intent.action.VIEW -d 'https://kalkanozgur.github.io/radiolet/#station=Radyo+Eksen'"
picture 7-shared
shows 'Shared station · Radyo Eksen'
key BACK
expect MainActivity

# Holding OK mutes. Again a touch, and last, because the first key after a touch is lost.
key BACK; key MEDIA_PLAY; sleep 5
adb shell input swipe 960 880 960 880 1000
picture 8-muted
shows Muted

# About shows the address of the feedback form as a code for the phone.
tap() {
    shows "$1"
    at=$(sed -n "s|.*$1[^>]*bounds=\"\[\([0-9]*\),\([0-9]*\)\].*|\1 \2|p" "$out/screen.xml")
    [ -z "$at" ] || adb shell input tap $((${at% *} + 20)) $((${at#* } + 20))
    sleep 2
}
key MENU; sleep 1
tap 'id/menu"'
tap 'id/about"'
tap 'text="Report a fault'
picture 9-feedback
shows 'Scan this'

# The emulator's own TV apps crash too, so only this app counts.
adb logcat -d -b crash > "$out/crash.txt"
if grep -A 20 "Process: $app" "$out/crash.txt"; then exit 1; fi
adb shell pidof "$app"
exit $failed
