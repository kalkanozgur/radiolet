#![windows_subsystem = "windows"]
mod account;
mod art;
mod ask;
mod card;
mod devices;
mod discover;
mod edit;
mod explore;
mod history;
mod icon;
mod lang;
mod link;
mod lists;
mod logos;
mod loudness;
mod marquee;
mod net;
mod panel;
mod played;
mod popup;
mod remote;
mod search;
mod settings;
mod share;
mod stations;
mod stream;
mod suggest;
mod sync;
mod taste;
mod titles;
mod tray;
mod update;
mod variety;

use net::Found;
use settings::Settings;
use stations::Station;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::SeqCst},
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Foundation::{TypedEventHandler, Uri},
    Media::{
        Core::MediaSource,
        MediaPlaybackStatus, MediaPlaybackType,
        Playback::{MediaPlaybackSession, MediaPlaybackState, MediaPlayer},
        SystemMediaTransportControlsButton as Button,
        SystemMediaTransportControlsButtonPressedEventArgs as ButtonPressed,
    },
    Win32::{
        Foundation::*,
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::CreateMutexW,
            WinRT::{RO_INIT_SINGLETHREADED, RoInitialize},
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, Result, w},
};

const APP: PCWSTR = w!("Radiolet");
const WM_TRAY: u32 = WM_APP;
const WM_SONG: u32 = WM_APP + 1;
const WM_FOUND: u32 = WM_APP + 2;
const WM_STATE: u32 = WM_APP + 3;
const WM_SOURCE: u32 = WM_APP + 4;
const WM_MEDIA_KEY: u32 = WM_APP + 5;
const WM_TOAST: u32 = WM_APP + 6;
const WM_ART: u32 = WM_APP + 7;
const WM_LOGOS: u32 = WM_APP + 8;
/// The playing station sends no song names at all.
const WM_NO_SONG: u32 = WM_APP + 9;
const WM_DISCOVERED: u32 = WM_APP + 10;
const WM_LINK: u32 = WM_APP + 11;
const WM_LEVEL: u32 = WM_APP + 12;
// WM_APP + 13 is account::WM_SYNC, 14 remote::WM_REMOTE; the timer 6 is account::TIMER_SYNC.

const TIMER_WATCHDOG: usize = 1;
const TIMER_BLINK: usize = 2;
const TIMER_UPDATE: usize = 3;
const TIMER_DISCOVER: usize = 4;
const TIMER_LEVEL: usize = 5;

const CMD_TOGGLE: usize = 10;
const CMD_SEARCH: usize = 11;
const CMD_EDIT: usize = 12;
const CMD_QUIT: usize = 13;
const CMD_PANEL: usize = 14;
const CMD_SETTINGS: usize = 15;
const CMD_SONG: usize = 16;
const CMD_HISTORY: usize = 21;
const CMD_LIKE: usize = 22;
const CMD_DISCOVER: usize = 23;
const CMD_KEEP: usize = 24;
const CMD_NEVER: usize = 25;
const CMD_DEVICES: usize = 27;
const CMD_SMART: usize = 26;
const CMD_VOLUME: usize = 100; // + 0..=100
const CMD_STATION: usize = 1000; // + index

/// Bumped on every play/stop and every search, so late worker threads know they are stale.
static PLAY_ID: AtomicU32 = AtomicU32::new(0);
/// The last `MediaPlaybackState` the player reported.
static STATE: AtomicI32 = AtomicI32::new(0);
static SEARCH_ID: AtomicU32 = AtomicU32::new(0);
static SONG: Mutex<String> = Mutex::new(String::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

struct App {
    hwnd: HWND,
    search: HWND,
    edit: HWND,
    options: HWND,
    devices: HWND,
    history: HWND,
    settings: Settings,
    panel: HWND,
    player: Sender<Job>,
    stations: Vec<Station>,
    /// The names of the groups and where each begins in `stations`; the first is the main list.
    groups: Vec<(String, usize)>,
    ask: HWND,
    /// Country and genres by station address.
    info: HashMap<String, stations::Info>,
    /// Never to be suggested again.
    unwanted: Vec<Station>,
    results: Vec<Found>,
    current: Option<Station>,
    playing: bool,
    volume: u32,
    /// By station address, so every station keeps its own; not used while the loudness is evened out.
    volumes: HashMap<String, u32>,
    levels: loudness::Levels,
    /// How far the station is turned down now, in dB.
    gain: f64,
    muted: bool,
    waited: u32,
    /// Watchdog rounds with sound, towards the next minute of history.
    heard: u32,
    /// Audio is really coming through, not just requested.
    connected: bool,
    /// Since when it does, without a break.
    since: Option<Instant>,
    /// Said on the card in the place of the state.
    note: Option<lang::Text>,
    /// The step of the connecting animation.
    frame: u8,
    /// The sound broke off or the station did not answer; still trying.
    lost: bool,
    /// As in `ICONS`: for the tray and for the panel.
    icons: [HICON; ICONS.len()],
    logos: [HICON; ICONS.len()],
}

thread_local! {
    static APP_STATE: RefCell<Option<App>> = const { RefCell::new(None) };
    /// It was playing when an update asked for a restart.
    static RESUME: Cell<bool> = const { Cell::new(false) };
    static LAST_MESSAGE: Cell<(u32, isize)> = const { Cell::new((0, 0)) };
}

/// The message the main loop is dispatching right now.
fn last_message() -> u32 {
    LAST_MESSAGE.get().0
}

/// How far down in its window the mouse was, when that message is a mouse message.
fn last_mouse_x() -> i32 {
    LAST_MESSAGE.get().1 as i16 as i32
}

fn last_mouse_y() -> i32 {
    (LAST_MESSAGE.get().1 >> 16) as i16 as i32
}

/// Keep closures short: a window message sent from inside one must not come back here.
fn app<T>(f: impl FnOnce(&mut App) -> T) -> T {
    APP_STATE.with_borrow_mut(|a| f(a.as_mut().expect("app state")))
}

/// The player was given an address instead of our own stream.
static WINDOWS_OPENED: AtomicBool = AtomicBool::new(false);

type Job = Box<dyn FnOnce(&MediaPlayer) -> Result<()> + Send>;

fn start_player(volume: u32, hwnd: isize) -> Result<Sender<Job>> {
    let (jobs, todo) = channel::<Job>();
    let (ready, started) = channel::<Result<()>>();
    thread::spawn(move || {
        let create = || -> Result<MediaPlayer> {
            let player = MediaPlayer::new()?;
            // Left to Windows, media keys would pause a live stream and fight the reconnect
            // watchdog. So they come here, and do what a click on the tray icon does.
            player.CommandManager()?.SetIsEnabled(false)?;
            let keys = player.SystemMediaTransportControls()?;
            keys.SetIsEnabled(true)?;
            keys.SetIsPlayEnabled(true)?;
            keys.SetIsPauseEnabled(true)?;
            keys.SetIsStopEnabled(true)?;
            keys.SetIsNextEnabled(true)?;
            keys.SetIsPreviousEnabled(true)?;
            keys.ButtonPressed(&TypedEventHandler::new(
                move |_, pressed: windows::core::Ref<ButtonPressed>| {
                    post(hwnd, WM_MEDIA_KEY, pressed.ok()?.Button()?.0 as u32);
                    Ok(())
                },
            ))?;
            player.SetVolume(volume as f64 / 100.0)?;
            let session = player.PlaybackSession()?;
            session.PlaybackStateChanged(&TypedEventHandler::new(
                move |session: windows::core::Ref<MediaPlaybackSession>, _| {
                    STATE.store(session.ok()?.PlaybackState()?.0, SeqCst);
                    post(hwnd, WM_STATE, 0);
                    Ok(())
                },
            ))?;
            Ok(player)
        };
        let mut player = match create() {
            Ok(player) => player,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        let _ = ready.send(Ok(()));
        for job in todo {
            let _ = job(&player);
            // Windows decodes the picture of a television's stream too, and the player keeps
            // some 20 MB of that for good; a new one starts without.
            if WINDOWS_OPENED.load(SeqCst) && player.Source().is_err() {
                WINDOWS_OPENED.store(false, SeqCst);
                if let Ok(new) = create() {
                    let _ = player.Volume().and_then(|volume| new.SetVolume(volume));
                    let _ = player.IsMuted().and_then(|muted| new.SetIsMuted(muted));
                    let _ = std::mem::replace(&mut player, new).Close();
                }
            }
        }
    });
    started.recv().unwrap_or_else(|_| Err(E_FAIL.into()))?;
    Ok(jobs)
}

impl App {
    fn play(&mut self, station: Station) {
        discover::cancel(self);
        let mut volume = self.volume;
        if !self.settings.even {
            volume = *self.volumes.entry(station.url.clone()).or_insert(volume);
        }
        self.current = Some(station);
        self.gain = self.wanted_gain();
        self.set_volume(volume, false);
        self.playing = true;
        self.lost = false;
        popup::NEW_STATION.store(true, SeqCst);
        self.connect();
        self.save();
    }

    /// What the next press of a headset button should do, and the name shown beside the
    /// volume keys. "Paused" even though we hang up: the next press has to come back to us.
    fn tell_windows(&self) {
        let status = if self.playing {
            MediaPlaybackStatus::Playing
        } else {
            MediaPlaybackStatus::Paused
        };
        let station = self.current.as_ref().map_or("Radiolet", |s| &s.name);
        let song = lock(&SONG);
        // The song while there is one to hear, with the station beside the artist.
        let (title, artist) = match song.split_once(" - ") {
            _ if !self.playing || song.is_empty() => (station, String::new()),
            Some((artist, title)) => (title, format!("{artist} \u{b7} {station}")),
            None => (song.as_str(), station.into()),
        };
        let (title, artist) = (HSTRING::from(title), HSTRING::from(artist));
        self.player(move |p| {
            let keys = p.SystemMediaTransportControls()?;
            keys.SetPlaybackStatus(status)?;
            let shown = keys.DisplayUpdater()?;
            shown.SetType(MediaPlaybackType::Music)?;
            shown.MusicProperties()?.SetTitle(&title)?;
            shown.MusicProperties()?.SetArtist(&artist)?;
            shown.Update()
        });
    }

    /// Also used to reconnect after a drop.
    fn connect(&mut self) {
        let Some(station) = &self.current else { return };
        self.waited = 0;
        self.connected = false;
        self.since = None;
        let id = PLAY_ID.fetch_add(1, SeqCst) + 1;
        lock(&SONG).clear();
        self.silence();
        // The player may be a new one, which Windows knows nothing of yet.
        self.tell_windows();
        let (url, hwnd) = (station.url.clone(), self.hwnd.0 as isize);
        let unknown = self.settings.even && !self.levels.of(&url).is_final();
        let tap = unknown.then(|| loudness::Tap::new(&url, hwnd));
        thread::spawn(move || stream::run(id, url, hwnd, tap));
    }

    /// The stream is open: play it, or without a source let Windows open the address itself.
    fn start(&mut self, id: u32, source: Option<MediaSource>) {
        let Some(station) = self.current.as_ref().filter(|_| self.playing) else {
            return;
        };
        let (url, hwnd) = (station.url.clone(), self.hwnd.0 as isize);
        self.player(move |p| {
            if PLAY_ID.load(SeqCst) != id {
                return Ok(());
            }
            // `stream` keeps the reserve, so the player need not build one of its own first.
            p.SetRealTimePlayback(source.is_some())?;
            let source = match source {
                Some(source) => source,
                None => {
                    let uri = Uri::CreateUri(&HSTRING::from(&url))?;
                    thread::spawn(move || watch_song(id, &url, hwnd));
                    WINDOWS_OPENED.store(true, SeqCst);
                    MediaSource::CreateFromUri(&uri)?
                }
            };
            p.SetSource(&source)?;
            p.Play()
        });
    }

    /// Runs on the player's own thread: on this one Windows lets other window messages in while
    /// the player works, and they would find the app state in use.
    fn player(&self, job: impl FnOnce(&MediaPlayer) -> Result<()> + Send + 'static) {
        // A failed job leaves the app in the playing state, so the watchdog tries again.
        let _ = self.player.send(Box::new(job));
    }

    fn stop(&mut self) {
        discover::cancel(self);
        self.since = None;
        PLAY_ID.fetch_add(1, SeqCst);
        self.playing = false;
        lock(&SONG).clear();
        self.silence();
        self.tell_windows();
    }

    fn silence(&self) {
        self.player(|p| {
            stream::close();
            // Dropping the source closes the connection; Pause would keep buffering old audio.
            p.SetSource(None)
        });
    }

    fn toggle(&mut self) {
        if self.playing {
            self.stop();
        } else if let Some(s) = self
            .current
            .clone()
            .or_else(|| self.stations.first().cloned())
        {
            self.play(s);
        }
    }

    fn set_volume(&mut self, volume: u32, save: bool) {
        self.volume = volume;
        self.send_volume();
        self.mute(false);
        if save {
            if let Some(s) = self.current.as_ref().filter(|_| !self.settings.even) {
                self.volumes.insert(s.url.clone(), volume);
            }
            self.save();
        }
    }

    fn send_volume(&self) {
        let volume = self.volume as f64 / 100.0 * loudness::factor(self.gain);
        self.player(move |p| p.SetVolume(volume));
    }

    fn wanted_gain(&self) -> f64 {
        let station = self.current.as_ref().filter(|_| self.settings.even);
        station.map_or(0.0, |s| self.levels.of(&s.url).gain())
    }

    /// Goes towards the wanted loudness, at once while there is no sound; false when it is there.
    fn step_gain(&mut self) -> bool {
        let left = self.wanted_gain() - self.gain;
        let most = if self.connected { 0.5 } else { f64::INFINITY };
        self.gain += left.clamp(-most, most);
        self.send_volume();
        left.abs() > most
    }

    fn mute(&mut self, muted: bool) {
        self.muted = muted;
        self.player(move |p| p.SetIsMuted(muted));
    }

    /// Plays the next (1) or previous (-1) station of its group; past the end comes the other end.
    fn step(&mut self, by: isize) {
        let at = self.stations.iter().position(|s| self.is_current(s));
        let to = at.map_or(0, |i| {
            let (_, group) = self.group_of(i);
            let (row, len) = ((i - group.start) as isize, group.len() as isize);
            group.start + (row + by).rem_euclid(len) as usize
        });
        if let Some(station) = self.stations.get(to).cloned() {
            self.play(station);
        }
    }

    fn take_list(&mut self, list: Vec<stations::Group>) {
        self.stations.clear();
        self.groups.clear();
        for group in list {
            self.groups.push((group.name, self.stations.len()));
            self.stations.extend(group.stations);
        }
    }

    /// The group of a station in the list, and which rows it has there.
    fn group_of(&self, row: usize) -> (&str, std::ops::Range<usize>) {
        let all = self.stations.len();
        let Some(at) = self.groups.iter().rposition(|(_, start)| *start <= row) else {
            return ("", 0..all);
        };
        let end = self.groups.get(at + 1).map_or(all, |(_, start)| *start);
        (&self.groups[at].0, self.groups[at].1..end)
    }

    /// The group's name to stand above its first station.
    fn heading(&self, row: usize) -> Option<&str> {
        let (name, rows) = self.group_of(row);
        (rows.start == row && !name.is_empty()).then_some(name)
    }

    /// The country shown in a station's badge; its first letter when unknown.
    fn badge(&self, s: &Station) -> String {
        match self.info.get(&s.url) {
            Some(i) if !i.country.is_empty() => i.country.clone(),
            _ => s.name.chars().take(1).collect(),
        }
    }

    fn save(&self) {
        let url = self.current.as_ref().map_or("", |s| &s.url);
        stations::save_state(url, self.volume, &self.volumes);
    }

    fn state(&self) -> MediaPlaybackState {
        MediaPlaybackState(STATE.load(SeqCst))
    }

    fn connecting(&self) -> bool {
        self.playing && !self.connected
    }

    /// Index into `ICONS`.
    fn icon_index(&self) -> usize {
        match (self.playing, self.connecting()) {
            (false, _) => 0,
            (true, true) if self.lost => 2,
            (true, true) => 3 + self.frame as usize,
            _ => 1,
        }
    }

    /// Every 5 s: reconnect when a stream ended or failed (5-10 s) or is stuck (15 s).
    fn watchdog(&mut self) {
        if !self.playing {
            return;
        }
        match self.state() {
            MediaPlaybackState::Playing => {
                self.waited = 0;
                self.note_listening();
            }
            MediaPlaybackState::Opening | MediaPlaybackState::Buffering => self.waited += 1,
            _ => self.waited += 2, // ended or failed: no point in waiting as long
        }
        if self.waited >= 3 {
            self.lost = true;
            self.connect();
        }
    }

    /// Every twelfth round of sound is a minute of history.
    fn note_listening(&mut self) {
        if !self.settings.suggest || self.muted || self.volume == 0 {
            return;
        }
        self.heard += 1;
        if let Some(s) = self.current.as_ref().filter(|_| self.heard >= 12) {
            self.heard = 0;
            suggest::record(&s.url);
        }
    }

    fn note_song(&self) {
        if self.muted || self.volume == 0 {
            return;
        }
        let Some(s) = self.current.as_ref().filter(|_| self.playing) else {
            return;
        };
        let song = lock(&SONG);
        if self.settings.history && !song.is_empty() {
            history::add(&s.name, &song);
        }
        if self.settings.artists {
            suggest::record_song(&song, &s.name);
        }
    }

    fn status(&self) -> String {
        let Some(s) = self.current.as_ref().filter(|_| self.playing) else {
            return lang::t(lang::STOPPED).into();
        };
        if !self.connected {
            let state = lang::t(if self.lost {
                lang::LOST
            } else {
                lang::CONNECTING
            });
            return format!("{state}: {}", s.name);
        }
        let song = lock(&SONG);
        if self.muted {
            format!("{}: {}", lang::t(lang::MUTED), s.name)
        } else if song.is_empty() {
            format!("{}: {}", lang::t(lang::PLAYING), s.name)
        } else {
            format!("{song}\n{}", s.name)
        }
    }

    /// The two lines of the panel's card: what is on, or what a press of play would start,
    /// and how it is doing.
    fn card(&self) -> (String, String) {
        let (first, state) = self.lines();
        (first, self.note.map_or(state, |n| lang::t(n).into()))
    }

    fn lines(&self) -> (String, String) {
        let next = self.current.as_ref().or_else(|| self.stations.first());
        let name = next.map_or_else(|| lang::t(lang::NO_STATION).into(), |s| s.name.clone());
        let song = lock(&SONG);
        let playing = |state| (song.clone(), format!("{name} \u{b7} {}", lang::t(state)));
        let state = match (self.playing, self.connected) {
            (false, _) => lang::STOPPED,
            (true, false) if self.lost => lang::LOST,
            // The station may name its song before there is enough to play.
            (true, false) if !song.is_empty() => return playing(lang::CONNECTING),
            (true, false) => lang::CONNECTING,
            _ if self.muted => lang::MUTED,
            _ if !song.is_empty() => return playing(lang::PLAYING),
            _ => lang::PLAYING,
        };
        (name, lang::t(state).into())
    }

    fn tray(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icons[self.icon_index()],
            ..Default::default()
        };
        let tip: Vec<u16> = self
            .status()
            .encode_utf16()
            .take(data.szTip.len() - 1)
            .collect();
        data.szTip[..tip.len()].copy_from_slice(&tip);
        data
    }
}

/// Must not be called from inside `app()`.
fn update_tray(action: NOTIFY_ICON_MESSAGE) {
    let data = app(|a| a.tray());
    // SAFETY: `data` is fully initialised, has its size set and outlives the call.
    unsafe {
        let _ = Shell_NotifyIconW(action, &data);
    }
}

fn post(hwnd: isize, msg: u32, id: u32) {
    // SAFETY: posting is allowed from any thread; a dead window only makes it fail.
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(id as usize), LPARAM(0));
    }
}

/// Only for what `stream` cannot play.
/// shortcut: polls a second short connection every 20 s, switch to one shared stream if a station bans it.
fn watch_song(id: u32, url: &str, hwnd: isize) {
    while PLAY_ID.load(SeqCst) == id {
        match net::song_title(url) {
            Ok(None) => return post(hwnd, WM_NO_SONG, id),
            Ok(Some(title)) => {
                let mut song = lock(&SONG);
                if PLAY_ID.load(SeqCst) == id && *song != title {
                    *song = title;
                    post(hwnd, WM_SONG, id);
                }
            }
            Err(_) => {}
        }
        thread::sleep(Duration::from_secs(20));
    }
}

fn error_box(text: &str) {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), APP, MB_ICONERROR);
    }
}

/// Shows the player state in the tray and the panel, and blinks while there is no sound yet.
/// Must not be called from inside `app()`.
/// Gives every control its text in the chosen language; it is also their name to a screen reader.
fn relabel() {
    let [panel, search, edit, options, history, ask, devices] = app(|a| a.flyouts());
    panel::relabel(panel);
    search::relabel(search);
    edit::relabel(edit);
    settings::relabel(options);
    history::relabel(history);
    ask::relabel(ask);
    devices::relabel(devices);
    refresh();
}

fn refresh() {
    if !panel::animates() {
        app(|a| a.frame = STILL);
    }
    update_tray(NIM_MODIFY);
    let (hwnd, panel, flyouts, connecting) =
        app(|a| (a.hwnd, a.panel, a.flyouts(), a.connecting()));
    // SAFETY: Win32 calls on the UI thread without pointers.
    unsafe {
        if connecting {
            if panel::animates() {
                SetTimer(Some(hwnd), TIMER_BLINK, 300, None);
            }
        } else {
            let _ = KillTimer(Some(hwnd), TIMER_BLINK);
        }
        if IsWindowVisible(panel).as_bool() {
            panel::refresh(panel);
        }
        for hwnd in flyouts {
            if IsWindowVisible(hwnd).as_bool() {
                panel::refresh_logo(hwnd);
            }
        }
    }
}

fn play(station: Station) {
    app(|a| a.play(station));
    refresh();
    panel::refresh_lists();
}

/// To the station before or after in the list.
fn step(cmd: usize) {
    app(|a| a.step(if cmd == settings::CMD_NEXT { 1 } else { -1 }));
    refresh();
    panel::refresh_lists();
    panel::select_current();
}

fn command(cmd: usize) {
    match cmd {
        CMD_TOGGLE => {
            app(App::toggle);
            refresh();
            panel::refresh_lists();
        }
        CMD_PANEL => panel::toggle(),
        CMD_SEARCH => search::open(),
        CMD_EDIT => edit::open(),
        CMD_SETTINGS => settings::open(),
        CMD_DEVICES => devices::open(false),
        CMD_HISTORY => history::open(),
        CMD_SONG => settings::search_song(),
        CMD_LIKE => {
            let song = lock(&SONG).clone();
            let station = app(|a| a.current.as_ref().map(|s| s.name.clone()));
            if let Some(station) = station.filter(|_| !song.is_empty()) {
                history::toggle_like(&station, &song);
                refresh();
            }
        }
        settings::CMD_NEXT if app(|a| a.settings.smart_next) => discover::start(true),
        settings::CMD_NEXT | settings::CMD_PREVIOUS => step(cmd),
        // Suggestions are switched on where they show.
        CMD_DISCOVER if !app(|a| a.settings.suggests()) => search::open_suggestions(),
        CMD_DISCOVER => discover::start(false),
        CMD_KEEP => {
            // The button stays when the list cannot be written.
            if let Some(station) = app(|a| a.tried())
                && stations::add(&station, "").is_ok()
            {
                app(|a| stations::save_info(&a.info));
                panel::fill_list(app(|a| a.panel));
                refresh();
            }
        }
        // Goes on to another suggestion; this one comes back only through the settings.
        CMD_NEVER => {
            if let Some(station) = app(|a| a.tried()) {
                app(|a| {
                    a.unwanted.push(station);
                    stations::save_unwanted(&a.unwanted);
                });
                refresh();
                discover::start(false);
            }
        }
        CMD_SMART => {
            let on = settings::flip_smart_next();
            refresh();
            discover::tell(if on { lang::SMART_ON } else { lang::SMART_OFF });
        }
        settings::CMD_MUTE => {
            app(|a| a.mute(!a.muted));
            refresh();
        }
        // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
        CMD_QUIT => unsafe {
            let _ = DestroyWindow(app(|a| a.hwnd));
        },
        CMD_VOLUME..=200 => {
            app(|a| a.set_volume((cmd - CMD_VOLUME) as u32, true));
            refresh();
        }
        CMD_STATION.. => {
            if let Some(s) = app(|a| a.stations.get(cmd - CMD_STATION).cloned()) {
                play(s);
            }
        }
        _ => {}
    }
}

/// Brings the sound to the loudness that fits what is now known and set, a little every tenth of a second.
pub fn even_out(hwnd: HWND) {
    let more = app(App::step_gain);
    // SAFETY: a timer of our own window, started on its thread.
    unsafe {
        if more {
            SetTimer(Some(hwnd), TIMER_LEVEL, 100, None);
        } else {
            let _ = KillTimer(Some(hwnd), TIMER_LEVEL);
        }
    }
}

/// Remembers what the playing station does about song names, for the search results.
fn note_titles(sends: bool) {
    let url = app(|a| a.current.as_ref().map(|s| s.url.clone()));
    if url.is_some_and(|url| titles::mark(&url, sends)) {
        let search = app(|a| a.search);
        search::relabel_rows(search);
        panel::refresh_lists();
    }
}

extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
    match msg {
        // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
        WM_CREATE => unsafe {
            TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), SeqCst)
        },
        WM_TRAY => match lp.0 as u32 {
            WM_LBUTTONUP => settings::click(false),
            WM_RBUTTONUP => settings::click(true),
            _ => {}
        },
        WM_COMMAND => command(wp.0 & 0xffff),
        WM_COPYDATA => return LRESULT(link::receive(hwnd, lp) as isize),
        WM_LINK => link::greet(),
        WM_TIMER if wp.0 == TIMER_UPDATE => {
            // SAFETY: our own timer; from the first check on, once a day.
            unsafe { SetTimer(Some(hwnd), TIMER_UPDATE, 24 * 60 * 60 * 1000, None) };
            let (options, wanted) = app(|a| (a.options, a.settings.updates));
            if wanted {
                update::check(options, false);
            }
        }
        WM_TIMER if wp.0 == TIMER_DISCOVER => discover::timed_out(),
        WM_TIMER if wp.0 == TIMER_LEVEL => even_out(hwnd),
        WM_TIMER if wp.0 == account::TIMER_SYNC => account::on_timer(),
        account::WM_SYNC => return LRESULT(account::on_message(wp.0) as isize),
        remote::WM_REMOTE => remote::on_message(wp.0),
        WM_LEVEL => {
            app(|a| a.levels.take_measured());
            even_out(hwnd);
        }
        WM_TIMER if wp.0 == TIMER_BLINK => {
            app(|a| a.frame = (a.frame + 1) % STEPS);
            refresh();
        }
        WM_TIMER => {
            app(App::watchdog);
            if app(|a| a.connecting()) {
                refresh();
            }
        }
        WM_STATE => {
            app(|a| {
                let now = a.state() == MediaPlaybackState::Playing;
                // `connect` clears `connected` itself, so this is sound that broke off.
                a.lost = !now && (a.lost || a.connected);
                a.since = a.since.filter(|_| now).or(now.then(Instant::now));
                a.connected = now;
            });
            refresh();
        }
        WM_SOURCE => {
            let offered = lock(&stream::SOURCE).take();
            if let Some((id, source)) = offered.filter(|(id, _)| *id == PLAY_ID.load(SeqCst)) {
                app(|a| a.start(id, source));
            }
        }
        WM_MEDIA_KEY => match Button(wp.0 as i32) {
            Button::Next => command(settings::CMD_NEXT),
            Button::Previous => command(settings::CMD_PREVIOUS),
            // Some headsets send the same button twice; the second one must not undo the first.
            b if app(|a| a.playing) != (b == Button::Play) => command(CMD_TOGGLE),
            _ => {}
        },
        WM_SONG if wp.0 as u32 == PLAY_ID.load(SeqCst) => {
            // Between songs some stations send their own name; that is not a song.
            if let Some(name) = app(|a| a.current.as_ref().map(|s| s.name.clone())) {
                let mut song = lock(&SONG);
                if stations::is_name(&song, &name) {
                    song.clear();
                }
            }
            let (details, hwnd) = app(|a| {
                a.note_song();
                a.tell_windows();
                (a.settings.details, a.hwnd.0 as isize)
            });
            refresh();
            let song = lock(&SONG).clone();
            // A dash marks a song; a slogan alone proves nothing.
            if song.contains(" - ") {
                note_titles(true);
            }
            // Station names and slogans have no dash; only songs are worth asking about.
            if details && song.contains(" - ") {
                art::fetch(wp.0 as u32, song, hwnd);
            } else {
                popup::song_changed(false);
            }
        }
        WM_NO_SONG if wp.0 as u32 == PLAY_ID.load(SeqCst) => note_titles(false),
        WM_ART if wp.0 as u32 == PLAY_ID.load(SeqCst) => {
            let found = std::mem::take(&mut *lock(&art::FOUND));
            let current = lock(&SONG).clone();
            // The next song may have begun while this one was looked up.
            for (id, art) in found {
                if id != wp.0 as u32 || art.song != current {
                    continue;
                }
                if let Some(picture) = &art.cover {
                    history::keep_cover(&art.song, picture);
                    panel::repaint(control(app(|a| a.panel), CMD_SONG), None);
                }
                if !art.facts.is_empty() && app(|a| a.settings.history) {
                    history::describe(&art.song, &art.facts);
                }
                if art.tell {
                    let cover = art
                        .cover
                        .is_some_and(|p| std::fs::write(art::cover(), p).is_ok());
                    popup::song_changed(cover);
                }
            }
        }
        WM_DISCOVERED => discover::answered(wp.0 as u32),
        WM_LOGOS => {
            let panel = app(|a| a.panel);
            panel::refresh_logo(panel);
            panel::repaint(panel, None);
            panel::repaint(control(panel, CMD_SONG), None);
        }
        WM_TOAST => {
            popup::clicked(wp.0);
            refresh();
        }
        WM_DESTROY => {
            app(App::stop);
            popup::forget();
            update_tray(NIM_DELETE);
            // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
            unsafe { PostQuitMessage(0) }
        }
        // Explorer restarted and forgot our icon.
        m if m != 0 && m == TASKBAR_CREATED.load(SeqCst) => update_tray(NIM_ADD),
        // SAFETY: forwards the arguments Windows gave this window procedure.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

fn control(parent: HWND, id: usize) -> HWND {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe { GetDlgItem(Some(parent), id as i32).unwrap_or_default() }
}

/// The tower in each state's colour, `size` pixels square.
/// A wave that is not there yet, or is quiet.
const DIM: u8 = 100;
/// Colour, the strength of the inner and outer wave, and the cross: stopped, playing, lost, then
/// the three steps of connecting, in which the sound spreads outward.
const ICONS: [(usize, u8, u8, bool); 6] = [
    (0, DIM, DIM, false),
    (1, 255, 255, false),
    (3, DIM, DIM, true),
    (2, DIM, DIM, false),
    (2, 255, DIM, false),
    (2, 255, 255, false),
];
/// The step shown when Windows is set to show no animations: one that no other state has.
const STILL: u8 = 1;
const STEPS: u8 = 3;

fn state_icons(size: i32) -> Result<[HICON; ICONS.len()]> {
    let mask = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
    let mut icons = [HICON::default(); ICONS.len()];
    for (icon, (color, inner, outer, cross)) in icons.iter_mut().zip(ICONS) {
        let style = icon::Style::State {
            color: panel::STATE_COLORS[color],
            inner,
            outer,
            cross,
        };
        let pixels = icon::draw(size as usize, style);
        // SAFETY: the mask has a word-aligned row per line and `pixels` 4 bytes per point; both
        // outlive the call.
        *icon = unsafe { CreateIcon(None, size, size, 1, 32, mask.as_ptr(), pixels.as_ptr())? };
    }
    Ok(icons)
}

fn run() -> Result<()> {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        // One instance per data folder, so a test copy can run beside the real one.
        let mutex = format!("Local\\{}", stations::dir().display())
            .replace('\\', "/")
            .replacen('/', "\\", 1);
        update::start();
        // First, for the language of anything said below.
        let settings = Settings::load();
        let mutex = CreateMutexW(None, false, &HSTRING::from(mutex))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Some(link) = link::given() {
                link::hand_over(&link);
            }
            return Ok(());
        }
        popup::identify();
        let list = stations::load_groups().unwrap_or_else(|e| {
            error_box(&lang::with(lang::LIST_UNREADABLE, &e.to_string()));
            Vec::new()
        });
        let (last, volume, volumes) = stations::load_state();

        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        // The size the tray wants at this screen's scale.
        let icons = state_icons(GetSystemMetrics(SM_CXSMICON))?;
        let logos = state_icons(panel::px(panel::LOGO_SIZE))?;
        let class = w!("Radiolet");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(main_proc),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            APP,
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        let panel = panel::create(instance)?;
        let search = search::create(instance)?;
        let edit = edit::create(instance)?;
        let options = settings::create(instance)?;
        let history = history::create(instance)?;
        let devices = devices::create(instance)?;
        let ask = ask::create(instance)?;
        popup::register();
        link::register();
        let player = start_player(volume, hwnd.0 as isize)?;
        let mut all = list.iter().flat_map(|g| &g.stations);
        let current = all.find(|s| s.url == last).cloned();
        APP_STATE.set(Some(App {
            hwnd,
            search,
            edit,
            options,
            settings,
            history,
            devices,
            panel,
            player,
            stations: Vec::new(),
            groups: Vec::new(),
            ask,
            info: stations::load_info(),
            unwanted: stations::load_unwanted(),
            results: Vec::new(),
            current,
            playing: false,
            volume,
            volumes,
            levels: loudness::Levels::load(),
            gain: 0.0,
            muted: false,
            waited: 0,
            heard: 0,
            connected: false,
            since: None,
            note: None,
            frame: 0,
            lost: false,
            icons,
            logos,
        }));
        app(|a| a.take_list(list));
        relabel();
        update_tray(NIM_ADD);
        tray::show_beside_clock();
        app(|a| a.tell_windows());
        account::start(hwnd);
        remote::start(hwnd);
        devices::account_changed();
        if app(|a| a.settings.autoplay) || std::env::args().any(|a| a == "--play") {
            command(CMD_TOGGLE);
        }
        if let Some(link) = link::given() {
            link::greet_later(hwnd, link);
        }
        SetTimer(Some(hwnd), TIMER_WATCHDOG, 5000, None);
        SetTimer(Some(hwnd), TIMER_UPDATE, 60_000, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            LAST_MESSAGE.set((msg.message, msg.lParam.0));
            if ![panel, search, edit, options, history, ask, devices]
                .iter()
                .any(|w| IsDialogMessageW(*w, &msg).as_bool())
            {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        // A new copy would take this one for a running Radiolet and leave.
        let _ = CloseHandle(mutex);
        update::restart(RESUME.get());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        error_box(&lang::with(lang::CANNOT_START, &e.message().to_string()));
    }
}
