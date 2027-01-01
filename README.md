# Radiolet
A tiny internet radio for the Windows tray. One small exe, no installer, no runtime. There is also an Android app for phones and TVs, and a web app.

Türkçe: [README.tr.md](README.tr.md)

| Field | Value |
|---|---|
| Status | Released: Windows, Android (phone, TV), web; each has its own version |
| Modules | software (Rust), android (Kotlin), research |
| Started | 2026-12-23 |

## Install
1. Download `radiolet.exe` from the [latest release](https://github.com/kalkanozgur/radiolet/releases/latest), put it in a folder you can write to and run it. Needs 64-bit Windows 10/11; tested on Windows 11.
2. The file is not signed, so Windows may warn. You can compare its hash with the release page first: `Get-FileHash radiolet.exe`.
3. To update: ⋮ > ⓘ (About), click the version row.

Android TV: [three steps with the remote](https://kalkanozgur.github.io/radiolet/tv.html), or open `kalkanozgur.github.io/radiolet/tv.apk` in the Downloader app.

Android phone (Android 6 or later): download [radiolet.apk](https://kalkanozgur.github.io/radiolet/radiolet.apk) and open it; Android asks you to allow installs from that source. The app offers newer releases by itself (also Settings > "i" > "Check for updates").

On the phone the song on air sits above the play buttons: tap its name to open it on the service chosen in the settings (Spotify at first), hold it to copy the name or the link, tap the heart to keep it in the favorites, hold the heart to share the song with its cover. The settings offer a dark (black, for AMOLED), light or system theme, and Turkish, English or the device's language.

Loud stations are measured while they play and turned down to the level of the others (Settings > Even out the loudness; a fine adjustment is in the station's menu).

The compass button plays a station that fits your taste, and with "Smart Next" on (the bolt button, or the ↑ menu on a TV) the next button, headset and remote go on through such suggestions ([how, in Turkish](docs/discovery.md)). In the search, Enter also finds stations by genre or artist.

Dev builds: the [`dev` pre-release](https://github.com/kalkanozgur/radiolet/releases/tag/dev) is rebuilt from `main` after every merge that changes Windows or Android; the apps never offer it as an update. Each pull request gets its own build, `radiolet-pr<number>-<author>`, under Artifacts on its `ci` run (its APK is debug-signed, so uninstall the released app first).

The interface is in Turkish. To remove it, turn off "Windows ile başlat", quit, then delete the exe, `%APPDATA%\radiolet` and the "RadioLet Radyo" Start menu entry (written at each start, for the media card).

## Usage
- Left-click the tray icon: open the panel (stations, song, volume, search, and ⋮ for settings).
- Right-click a station, or a song in the player or the history, to copy a link to it, or a picture with its cover, its names and the link to paste in a chat. The link opens in the Android or Windows app where that is installed (on Windows from Chrome or Edge, which ask first), else in the web app, and plays nothing before you say so.
- Right-click the icon: play or stop the last station. The play/pause button of a headset or keyboard does the same.
- Previous and next, in the panel or on a headset or keyboard: play the station above or below in the list.
- Icon (a radio tower): grey with faint waves is stopped, green is playing, orange with the sound spreading outward is connecting, red with a cross is no connection.
- Search uses [radio-browser.info](https://www.radio-browser.info). Results come while you type; with an empty box there are two tabs, suggestions for you and the most played stations of your country. A click listens to a station, the plus at its right adds it (keyboard: Enter listens, `+` or Insert adds). Each row shows the country code, genres and bit rate; they are kept in `%APPDATA%\radiolet\info.txt`. A station you have listened to also says whether it sends song names (a ♪ at its right), kept in `songs.txt` there.
- Suggestions are off until you press "Önerileri aç" on the search page. Then the minutes heard per station and day are kept for 90 days in `%APPDATA%\radiolet\listen.txt`, on this computer only; the "Sana göre" tab then shows stations of the genres you hear most, at home and abroad, Turkish and English ones first (abroad only those). News and talk stations (unless you listen to them), stations with more than ten tags or under 48 kbps and second copies of a broadcast are left out. Of seven suggestions four fit you best, one is of a genre near yours, one from another country and one a surprise; other days show others (what was shown is kept in `shown.txt`). Until you have listened for 30 minutes it goes by the stations in your list. Turning "Öneri için geçmiş tut" off in the settings deletes the history. A second switch, "Şarkıcıyı MusicBrainz'e sor" (off by default), also counts the artists of the songs you hear and asks [MusicBrainz](https://musicbrainz.org) what kind of music the most heard ones make.
- Stations live in `%APPDATA%\radiolet\stations.txt`, one `Name | URL` per line. The pencil button edits, reorders and deletes them; "Add by address" on the search page adds one by hand.
- The stations' loudness is evened out: each is measured once while it plays and the loud ones are turned down (`%APPDATA%\radiolet\loudness.txt`). Right click a station > "Loudness…" for a fine adjustment. With the setting off, every station keeps its own volume. The speaker beside the slider mutes.
- Right click a station > "Move to group…" sorts the list into groups; previous and next stay in the group that plays. In `stations.txt` a group is a line like `# @group: Night`. Right click a song > "Add to list…" keeps it in one of up to 12 lists of your own (`%APPDATA%\radiolet\lists.txt`); click the Favorites tab again to switch between them.
- Or pick up to six of 24 styles under "Sana göre" (or in the settings): the suggestions then follow them and no listening record is needed. While a station plays that is not in your list, "Beğendim, ekle" adds it and "Beğenmedim, geç" goes on and never suggests it again (`%APPDATA%\radiolet\unwanted.txt`; the settings take it back).
- The compass button plays a station that fits your taste. With "Smart Next" on (the bolt button) the next button, the headset and a tray click set to it go on through such suggestions ([how, in Turkish](docs/discovery.md)). In the search, Enter also finds stations by genre or artist.
- The song on air sits above the play buttons with its cover: a click on it looks it up on the service chosen in the settings ("Search songs on", which can also be off), the heart keeps it in the favorites. With Spotify, Apple Music or Qobuz it first asks Deezer's open catalogue whether the song exists, and opens YouTube if not.
- The ⋮ button opens the settings, with about (ⓘ) and quit at the top: start with Windows, play on open, tray clicks, song pop-up, buffer, song search button, 
 Switches flip on a click; the other rows open a list of choices. They are saved in `%APPDATA%\radiolet\settings.txt`.
- What is playing stands above the station list: song, artist and station. A name too long for its line slides to its end once (again when the mouse comes over it); with Windows animations off a tooltip shows it instead. Windows' own media card shows the same song.
- A new song is told with a Windows notification: it stays while the mouse is over it, has a "search the song" button and opens the panel when clicked. It does not show while Do not disturb is on.
- The notification shows the song's cover with two buttons, search and add to favorites; the history has the same plus on each row (Ctrl+Enter) and a Favorites tab, kept in `%APPDATA%\radiolet\favorites.txt` and counted in the suggestions; the history adds genre and year; the current station's card shows its logo where one is known.
- On Windows 11 the icon is put beside the clock on the first run; if you move it to the hidden list, it stays there.
- The clock button beside next opens the history: station and song, the last 200, kept only on this computer in `%APPDATA%\radiolet\history.txt`. A song is listed once, where it was last heard. Click a song to look it up; the settings delete the history, after asking; turning it off only stops new entries. Its third tab, On the radio, lists what the station itself last played (Radyo Eksen, SomaFM and StreamTheWorld stations such as Metro FM and Joy); for the others, what you heard of it here.

## Web app
`web/` is the same radio as an installable page, with no server and no packages: the station list code is the Windows app's, compiled to WebAssembly. It is at **<https://kalkanozgur.github.io/radiolet/>**. To run your own copy: `sh web/build.sh` (needs `rustup target add wasm32-unknown-unknown`) and `python -m http.server --directory web/app`.

Like the other apps it can discover stations that fit your taste ([how, in Turkish](docs/discovery.md)) and find stations by artist or genre when you press Enter. It can copy your favorites into a private Spotify playlist with your own Client ID ([setup, in Turkish](docs/spotify.md)); the Spotify button among the favorites of the Windows and phone apps opens it here with theirs. The web app talks to: the station you play, radio-browser.info, station logos, MusicBrainz and the Cover Art Archive (song facts and covers) and iTunes (artist genres, only after Enter, which MusicBrainz is asked for too) — all switched off with "Cover, song and artist facts" — and Spotify, only when you connect it.
- The screens are the Android app's: the list, search with suggestions, history and favorites, sleep timer. `?tv=1` lays them out for a television, walked with the arrow keys.
- In the search a click listens and the plus adds, as on Windows. Suggestions stay off until turned on there; the minutes heard stay in the browser.
- It reads and writes the same `stations.txt` by import and export; the two do not sync by themselves.
- Song names show only where the server lets a page read them (StreamTheWorld stations and some others).
- Loudness is evened out only for stations that let pages read them, and not on iPhone.
- No tray, start with Windows or buffer setting. The interface is Turkish or English, by the browser or the settings. It connects to the station, radio-browser.info, Triton (StreamTheWorld song names), SomaFM (its last songs, when asked for) and, if on, MusicBrainz and the Cover Art Archive (cover, genre and year).

## iPhone app
`ios/` has what the Android phone app has, without its own theme and language settings (it follows the system): search, suggestions and Discover, history and favorites with covers, sharing, the list file, the sleep timer, background playback and lock screen buttons. It needs iOS 16. CI walks through it on a simulator and builds an unsigned IPA (`ios` workflow artifact) to install with Sideloadly; not yet tried on a real iPhone, and not attached to releases.

## Network
The whole of it in plain words: [privacy policy](https://kalkanozgur.github.io/radiolet/privacy) ([source](web/app/privacy.html)).

It connects only to the station you play, radio-browser.info (while the search page is open or a station is being discovered: what you type, your country, the genres suggestions are chosen by and the addresses of stations without a genre), the station logos' addresses (radio-browser.info is asked once for each station in your list, by its address and else its name, then the picture is fetched from the address it gives), MusicBrainz and the Cover Art Archive (the song name at every change, for the cover, genre and year; "Cover, song and artist facts" turns it off; artist names only with their own switch on), Deezer (the song name when you click it, to see whether shops have it), iTunes and MusicBrainz (what you search for with Enter, unless "Cover, song and artist facts" is off) and GitHub (a daily version check; "Yeni sürümü haber ver" turns it off).

If you sign in with Google in the settings (optional; not in the iPhone app), your favorites and song lists, and your listening history if you allow it, are written to a RadioLet folder in your own Google Drive, where your other devices read them. The app sees only the files it made; RadioLet has no server of its own. Without signing in, nothing is sent to Google for this. On Windows and Android those devices can also control each other on your home network, if you switch that on: play, stop, volume and station. That goes directly between them, signed but not encrypted, and through no server; the file in your Drive then also holds the name of the device and its public key.

Both the Windows and the Android app ask Triton, SomaFM or radioeksen.com for a station's last songs, only when that tab of the history is opened.

The Android app connects to the station you play, radio-browser.info (search, popular and suggested stations, station logos), MusicBrainz and the Cover Art Archive (the song name at every change for cover, genre and year, which the settings turn off; artist names for suggestions, only with "Genres of artists" on), Deezer (the song name when you tap it, to see whether shops have it), iTunes and MusicBrainz (what you search for with Enter, unless "Cover, song and artist facts" is off), the addresses of the logos and GitHub (version check; "Tell about new versions" turns it off). Suggestions are off until turned on in the search. History, favorites and listening time stay on the device unless you sign in with Google. The iPhone app connects to the same places except GitHub.

## Folder structure
```
radiolet/
├─ software/     Windows app (Rust): src, tests
├─ web/          web app: page (app), list code as WebAssembly (core)
├─ android/      Android phone and TV app (Kotlin, Media3)
├─ research/     notes, experiments, measurements
└─ docs/         requirements, rules, devlog, decisions
```

## Quick start
Needs Rust (MSVC toolchain) on Windows. Run in `software/`:
- Build: `cargo build --release`
- Test: `cargo test` (add `-- --include-ignored` for the network tests)
- End-to-end tests: `software/tests/e2e.ps1` for Windows, `node web/e2e.mjs` for the web (needs only Chrome); usage is at the top of the files

Android needs JDK 21 and the Android SDK (platform 37); put `sdk.dir` in `android/local.properties`. Run in `android/`:
- Build and install on a connected device: `./gradlew installDebug`
- Test: `./gradlew testDebugUnitTest lintDebug`

## AI agent handoff
See `HANDOFF.md` for current state and next steps. Rules live in `AGENTS.md`.

## License
[MIT](LICENSE)
