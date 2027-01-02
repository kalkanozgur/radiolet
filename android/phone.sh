#!/usr/bin/env bash
# Walks through the release build on a phone emulator by touch, as smoke.sh does on a television.
# Needs smoke.sh to have run before, for its signed APK. The search asks the real station directory;
# when that does not answer, the steps that need it are left out.
set -euo pipefail
cd "$(dirname "$0")"

app=io.github.kalkanozgur.radiolet
image='system-images;android-34;default;x86_64'
tools=$ANDROID_HOME/cmdline-tools/latest/bin
out=build/smoke/phone
export PATH="$ANDROID_HOME/platform-tools:$PATH" ANDROID_AVD_HOME="$PWD/build/avd"
mkdir -p "$out" "$ANDROID_AVD_HOME"

"$tools/sdkmanager" emulator "$image" < <(yes 2> /dev/null) > /dev/null
timeout 30 adb wait-for-disconnect || true # the television of smoke.sh
echo no | "$tools/avdmanager" create avd --force --name phone --device pixel_5 --package "$image"
"$ANDROID_HOME/emulator/emulator" -avd phone -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect > "$out/emulator.txt" 2>&1 &
trap 'adb logcat -d > "$out/log.txt" || true; adb emu kill || true' EXIT
timeout 300 adb wait-for-device shell 'while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 2; done'
adb install build/smoke/app.apk
adb logcat -b crash -c

failed=0
launch() { timeout 60 adb shell am start -W -n "$app/.MainActivity" || { echo "did not start"; exit 1; }; }
picture() { adb exec-out screencap -p > "$out/$1.png"; }
# One line for each thing on the screen, words and place.
screen() { adb exec-out uiautomator dump /dev/tty 2> /dev/null | tr '>' '\n' || true; }
# Waits up to $2 seconds for words on the screen.
wait_for() {
    for _ in $(seq "${2:-10}"); do
        if screen | grep -i -- "$1" > "$out/found.txt"; then return 0; fi
        sleep 1
    done
    return 1
}
see() { if wait_for "$1"; then echo "ok    $1"; else echo "MISSING $1"; picture "missing-$((++failed))"; fi; }
gone() { if screen | grep -iF "$1" > /dev/null; then echo "STILL THERE $1"; picture "still-$((++failed))"; else echo "ok    no $1"; fi; }
# A finger on the words $1, for $2 milliseconds.
tap() {
    if ! wait_for "$1"; then echo "NOTHING TO TAP $1"; picture "untapped-$((++failed))"; return; fi
    read -r x1 y1 x2 y2 < <(head -1 "$out/found.txt" | sed -E 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/')
    local at="$(((x1 + x2) / 2)) $(((y1 + y2) / 2))"
    adb shell input swipe $at $at "${2:-50}"
}
# Whether Android asks which app to share with.
asked_where() {
    for _ in $(seq 15); do
        if adb shell dumpsys activity activities | grep -iE 'resumed.*(chooser|resolver)'; then return; fi
        sleep 1
    done
    echo "nothing to share with: $1"; picture "missing-$((++failed))"
}
# What can be pressed but has no words for a screen reader, which uiautomator marks itself.
named() { if screen | grep 'NAF="true"'; then echo "NO WORDS on the page $1"; picture "wordless-$((++failed))"; fi; }
# Whether the app gives sound; nothing when the device does not say.
sounds() {
    local pid players
    pid=$(adb shell pidof "$app") && players=$(adb shell dumpsys audio) && [ -n "$pid" ] || return 0
    case $players in
        *"/$pid state:started"*) echo yes ;;
        *'players:'*) echo no ;;
    esac
}
# Waits until the app gives sound, or does not, twice in a row: sound yes|no 'why'.
sound() {
    local same=0
    for _ in $(seq 20); do
        if [ "$(sounds)" = "$1" ]; then : $((++same)); else same=0; fi
        if [ "$same" = 2 ]; then echo "ok    sound $1: $2"; return 0; fi
        sleep 1
    done
    echo "SOUND is not $1: $2"; picture "sound-$((++failed))"
}

# The first start tells how the app is used, once.
launch
see 'How to use it'
picture 0-guide
named guide
adb shell input keyevent BACK
see 'Radio Paradise Rock'
picture 1-main
named main
gone 'I like it, add'

# A shared link asks first; what is in the list is played, the rest is searched for.
link='https://kalkanozgur.github.io/radiolet/'
share() { adb shell "am start -W -n $app/.MainActivity -a android.intent.action.VIEW -d '$link$1'" > /dev/null; }
adb shell "cmd package query-activities --brief -a android.intent.action.VIEW -c android.intent.category.BROWSABLE -d '$link'" \
    | grep -F "$app/" || { echo 'the link does not lead here'; : $((++failed)); }
share '#station=Radyo+Eksen'
see 'Shared station · Radyo Eksen'
see 'text="Play"'
picture 1-shared
tap 'text="Close"'
gone 'Playing'
share '#song=Air+-+Kelly'
see 'Open on Spotify'
tap 'text="Close"'
share '#station=Radio+Bergamo'
tap 'text="Find'
see 'text="Radio Bergamo"'
adb shell am force-stop "$app"
launch
tap 'Radio Paradise Rock: options'
tap 'text="Share"'
asked_where 'a station'
sleep 2
picture 1-share
adb shell input keyevent BACK
adb shell am force-stop "$app"
launch

tap 'text="Search radio stations"'
see 'Add by stream address'
see 'Turn on' # suggestions wait for a yes
picture 2-asked
named search
adb shell input text bergam
if wait_for 'Radio Bergamo' 25; then
    see 'Stations: '
    # A tap listens and changes nothing else.
    tap 'text="Radio Bergamo'
    see 'Playing ·'
    picture 2-listening
    adb shell input keyevent BACK
    wait_for 'I like it, add' 3 || adb shell input keyevent BACK # the first one closed the keyboard
    see 'I like it, add'
    picture 3-unlisted
    tap 'I like it, add'
    sleep 1
    gone 'I like it, add'
    # Added from the search the page stays, and the row says so.
    tap 'text="Search radio stations"'
    sleep 2
    adb shell input text virgin
    if wait_for ': add to the list' 25; then
        tap ': add to the list'
        see 'In the list: '
        picture 4-added
    fi
    tap 'text="United States'
    see 'text="US"'
    picture 5-home
    adb shell input keyevent DEL DEL DEL DEL DEL DEL
    # The styles picked by hand choose the suggestions without a record of the listening.
    tap 'Choose the styles you love'
    tap 'text="Blues"'
    tap 'text="Classical"'
    picture 6-styles
    tap 'text="Save"'
    see 'Styles you love: Blues, Classical'
    see 'From the styles you love'
    see 'Match: blues'
    see 'Match: classical'
    gone 'Turn on'
    picture 6-loved
    tap 'Styles you love: Blues'
    sleep 1 # a tap while the window still opens is lost
    tap 'text="Blues"'
    tap 'text="Classical"'
    tap 'text="Save"'
    tap 'Turn on'
    see 'From your stations: '
    picture 6-suggested
    # Discovery plays something that is not in the list, and so does Next once the setting says so.
    adb shell am force-stop "$app"
    launch
    tap 'content-desc="Discover a station"'
    see 'I like it, add'
    sleep 5
    picture 6-discovered
    tap 'Not for me, next'
    sleep 6
    see 'Not for me, next' # of the station that came instead
    tap 'content-desc="Settings"'
    tap 'text="Suggestions and Smart Next"'
    tap 'text="Smart Next"'
    tap 'text="Suggestions by"'
    see 'My preferences'
    picture 6-priority
    adb shell input keyevent BACK
    tap 'text="Not suggested"'
    picture 6-unwanted
    tap 'checked="true"'
    tap 'text="Save"'
    see 'text="0"'
    see 'Boost favorite artists' # a key sent while the dialog closes is lost
    adb shell input keyevent BACK
    see 'text="Look and language"'
    adb shell input keyevent BACK
    tap 'content-desc="Next recommendation"'
    sleep 6
    see 'I like it, add'
    picture 6-smart-next
    # What Enter adds: the genre itself, not only names.
    tap 'text="Search radio stations"'
    sleep 1
    adb shell input text jazz
    adb shell input keyevent ENTER
    see 'Stations: '
    see ' · jazz'
    picture 6-genre
else
    echo 'the directory did not answer: search not tried'
    picture 2-no-answer
fi

adb shell am force-stop "$app"
launch
tap 'content-desc="Settings"'
see 'text="Look and language"'
see 'text="Account and devices"'
picture 7-settings
named settings
# Each row opens its own page.
for section in 'Playback and data' 'Songs and history' 'Suggestions and Smart Next' 'Account and devices'; do
    tap "text=\"$section\""
    sleep 1
    picture "7-$(echo "$section" | cut -d' ' -f1 | tr 'A-Z' 'a-z')"
    if [ "$section" = 'Playback and data' ]; then see 'text="Mobile data this month"'; see 'text="500 MB"'; fi
    if [ "$section" = 'Songs and history' ]; then see 'Search songs on'; fi
    adb shell input keyevent BACK
    see 'text="Look and language"'
done
tap 'text="Station list"'
# The list goes to a file and comes back from it.
tap 'text="Save the list to a file"'
wait_for 'text="stations.txt"' 20 || true
picture 7-export
tap 'text="SAVE"'
see 'text="Open a list file"'
sleep 2
adb shell cat /sdcard/Download/stations.txt | grep -F 'Radio Paradise Rock | https://' || { echo 'the list is not in the file'; : $((++failed)); }
tap 'text="Open a list file"'
sleep 3
picture 7-import
tap 'text="stations.txt"'
see 'Stations in the file: '
picture 7-import-asked
tap 'text="Add to the end"'
see 'text="Open a list file"'
adb shell input keyevent BACK
tap 'content-desc="About"'
see 'radio-browser.info'
see 'text="Share this version"'
picture 8-about
adb shell input keyevent BACK
tap 'text="Look and language"'
tap 'text="Theme"'
tap 'text="Dark"'
sleep 2
tap 'text="Language / Dil"'
tap 'text="Türkçe"'
see 'text="Görünüm ve dil"'
adb shell input keyevent BACK
see 'text="Ayarlar"'
picture 9-dark-turkish
adb shell input keyevent BACK
# The screen in the back follows too.
see 'text="Radyo istasyonu ara"'
# The list stands at the station played last, near its end.
tap 'text="SomaFM Left Coast 70s"'
if wait_for 'Favorilere ekle' 30; then
    tap 'Favorilere ekle'
    see 'Favorilerden çıkar'
    # Held, the heart shares the song with its picture.
    tap 'Favorilerden çıkar' 900
    asked_where 'a song'
    sleep 2
    picture 10-share-song
    adb shell input keyevent BACK
    see 'Favorilerden çıkar'
else
    echo 'no song came: the heart was not tried'
fi
sleep 4
picture 10-playing
tap 'content-desc="Geçmiş"'
sleep 2
picture 11-history
named history
tap 'text="Listeler"'
see 'content-desc="Favoriler: seçenekler"'
picture 12-favorites
# A list of one's own; the songs heard before are offered for it at once.
tap 'text="Yeni"'
see 'Liste adı'
adb shell input text Yolculuk
tap 'text="Kaydet"'
picture 12-list-new
if wait_for 'Yolculuk: şarkı ekle' 5; then
    tap 'checkable="true"'
    picture 12-add-songs
    tap 'text="Ekle"'
    see 'Yolculuk · 1'
    tap ' - .*: seçenekler"'
    tap 'Listeye ekle'
    see 'text="Bitti"'
    named list-sheet
    picture 12-sheet
    tap 'text="Bitti"'
fi
see 'content-desc="Yolculuk: seçenekler"'
see 'text="Şarkı ekle"'
named lists
picture 12-list
# A swipe over the songs goes along: all, favorites, the own list, on air; and it stops at the end.
swipe() { adb shell input swipe $1 $y $2 $y 150; sleep 1; }
read -r w h <<< "$(adb shell wm size | tr -dc '0-9x\n' | tail -1 | tr x ' ')"
y=$((h * 6 / 10))
left() { swipe $((w * 8 / 10)) $((w * 2 / 10)); }
right() { swipe $((w * 2 / 10)) $((w * 8 / 10)); }
right
see 'content-desc="Favoriler: seçenekler"'
left
see 'content-desc="Yolculuk: seçenekler"'
left
see 'SomaFM Left Coast 70s: '
left
see 'SomaFM Left Coast 70s: '
right
see 'content-desc="Yolculuk: seçenekler"'
picture 12-swiped

# A group of stations folds up and opens again with a press on its title.
adb shell am force-stop "$app"
launch
adb shell input swipe $((w / 2)) $((h / 2)) $((w / 2)) $((h / 10)) 300
tap 'text="Yeni grup"'
see 'Grup adı'
adb shell input text Gece
tap 'text="Kaydet"'
tap 'checkable="true"'
tap 'text="Taşı"'
see 'content-desc="Gece, Grubu kapat"'
named groups
tap 'content-desc="Gece, Grubu kapat"'
see 'text="Gece · 1'
picture 12-group-closed
tap 'Grubu aç"'
see 'content-desc="Gece, Grubu kapat"'
tap 'content-desc="Gece: seçenekler"'
see 'text="Grubun adını değiştir"'
picture 12-group-menu
tap 'text="Grubu sil"'
tap 'text="Grubu sil"'
gone 'Gece'

# What happens to a radio in a pocket: headset buttons, a call, a headset that goes away.
adb shell am force-stop "$app"
launch
tap 'text="SomaFM Left Coast 70s"'
sound yes 'a tap on a station'
tap 'content-desc="Uyku zamanlayıcısı"'
tap 'text="15 dakika"'
sleep 1
screen | grep -E 'uyku [0-9]' || { echo 'no time to sleep at'; : $((++failed)); }
picture 13-sleep
tap 'content-desc="Uyku zamanlayıcısı"'
tap 'text="Kapalı"'
sleep 1
if screen | grep -E 'uyku [0-9]'; then echo 'still going to sleep'; : $((++failed)); fi
adb shell cmd media_session dispatch pause
sound no 'pause on the headset'
adb shell cmd media_session dispatch play
sound yes 'play on the headset'
adb emu gsm call 5551234
sound no 'the phone rings'
see 'Bekliyor'
picture 14-call
adb emu gsm cancel 5551234
sound yes 'the call is over'
# Only the system may say this, so as root. The device is away for a moment, whatever adb answers.
adb root || true
sleep 3
timeout 60 adb wait-for-device
if [ "$(adb shell id -u | tr -d '\r')" = 0 ]; then
    adb shell am broadcast -a android.media.AUDIO_BECOMING_NOISY > /dev/null
    sound no 'the headset went away'
fi

# The largest text of Android 14: what matters is still there.
adb shell settings put system font_scale 2.0
sleep 3
launch
see 'text="SomaFM Left Coast 70s"'
see 'content-desc="Çal"'
picture 15-large-main
tap 'text="Radyo istasyonu ara"'
see 'Sevdiğin tarzları seç'
picture 15-large-search
adb shell input keyevent BACK
adb shell input keyevent BACK
launch
tap 'content-desc="Ayarlar"'
see 'text="Görünüm ve dil"'
picture 15-large-settings
adb shell settings put system font_scale 1.0

# What a tester would send: the screens and the station are in it.
adb pull "/sdcard/Android/data/$app/files/test-log.txt" "$out/test-log.txt"
for word in 'open MainActivity' 'station SomaFM Left Coast 70s' 'player ready' 'search: '; do
    grep -q "$word" "$out/test-log.txt" || { echo "not in the test log: $word"; failed=1; }
done

adb logcat -d -b crash > "$out/crash.txt"
if grep -A 20 "Process: $app" "$out/crash.txt"; then exit 1; fi
exit $((failed > 0))
