#![windows_subsystem = "windows"]
mod edit;
mod net;
mod panel;
mod popup;
mod search;
mod settings;
mod stations;
mod stream;
mod update;

use net::Found;
use settings::Settings;
use stations::Station;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicI32, AtomicU32, Ordering::SeqCst},
        mpsc::{Sender, channel},
    },
    thread,
    time::Duration,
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

const TIMER_WATCHDOG: usize = 1;
const TIMER_BLINK: usize = 2;
const TIMER_UPDATE: usize = 3;

const CMD_TOGGLE: usize = 10;
const CMD_SEARCH: usize = 11;
const CMD_EDIT: usize = 12;
const CMD_QUIT: usize = 13;
const CMD_PANEL: usize = 14;
const CMD_SETTINGS: usize = 15;
const CMD_SONG: usize = 16;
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
    popup: HWND,
    settings: Settings,
    panel: HWND,
    player: Sender<Job>,
    stations: Vec<Station>,
    results: Vec<Found>,
    current: Option<Station>,
    playing: bool,
    volume: u32,
    /// By station address, so every station keeps its own.
    volumes: HashMap<String, u32>,
    muted: bool,
    waited: u32,
    /// Audio is really coming through, not just requested.
    connected: bool,
    blink: bool,
    icons: [HICON; 3],
}

thread_local! {
    static APP_STATE: RefCell<Option<App>> = const { RefCell::new(None) };
    /// It was playing when an update asked for a restart.
    static RESUME: Cell<bool> = const { Cell::new(false) };
    static LAST_MESSAGE: Cell<u32> = const { Cell::new(0) };
}

/// The message the main loop is dispatching right now.
fn last_message() -> u32 {
    LAST_MESSAGE.get()
}

/// Keep closures short: a window message sent from inside one must not come back here.
fn app<T>(f: impl FnOnce(&mut App) -> T) -> T {
    APP_STATE.with_borrow_mut(|a| f(a.as_mut().expect("app state")))
}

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
        let player = match create() {
            Ok(player) => player,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        let _ = ready.send(Ok(()));
        for job in todo {
            let _ = job(&player);
        }
    });
    started.recv().unwrap_or_else(|_| Err(E_FAIL.into()))?;
    Ok(jobs)
}

impl App {
    fn play(&mut self, station: Station) {
        let last = self.volume;
        let volume = *self.volumes.entry(station.url.clone()).or_insert(last);
        self.set_volume(volume, false);
        self.current = Some(station);
        self.playing = true;
        self.connect();
        self.tell_windows();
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
        let name = HSTRING::from(self.current.as_ref().map_or("Radiolet", |s| &s.name));
        self.player(move |p| {
            let keys = p.SystemMediaTransportControls()?;
            keys.SetPlaybackStatus(status)?;
            let shown = keys.DisplayUpdater()?;
            shown.SetType(MediaPlaybackType::Music)?;
            shown.MusicProperties()?.SetTitle(&name)?;
            shown.Update()
        });
    }

    /// Also used to reconnect after a drop.
    fn connect(&mut self) {
        let Some(station) = &self.current else { return };
        self.waited = 0;
        self.connected = false;
        let id = PLAY_ID.fetch_add(1, SeqCst) + 1;
        lock(&SONG).clear();
        self.silence();
        let (url, hwnd) = (station.url.clone(), self.hwnd.0 as isize);
        thread::spawn(move || stream::run(id, url, hwnd));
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
        self.player(move |p| p.SetVolume(volume as f64 / 100.0));
        self.mute(false);
        if save {
            if let Some(s) = &self.current {
                self.volumes.insert(s.url.clone(), volume);
            }
            self.save();
        }
    }

    fn mute(&mut self, muted: bool) {
        self.muted = muted;
        self.player(move |p| p.SetIsMuted(muted));
    }

    /// Plays the next (1) or previous (-1) station; past the end of the list comes the other end.
    fn step(&mut self, by: isize) {
        let len = self.stations.len() as isize;
        let at = self.stations.iter().position(|s| self.is_current(s));
        let to = at.map_or(0, |i| (i as isize + by).rem_euclid(len));
        if let Some(station) = self.stations.get(to as usize).cloned() {
            self.play(station);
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

    /// Index into `icons` and `STATE_COLORS`: stopped, playing, or the orange blink phase.
    fn icon_index(&self) -> usize {
        match (self.playing, self.connecting() && self.blink) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        }
    }

    /// Every 5 s: reconnect when a stream ended or failed (5-10 s) or is stuck (15 s).
    fn watchdog(&mut self) {
        if !self.playing {
            return;
        }
        match self.state() {
            MediaPlaybackState::Playing => self.waited = 0,
            MediaPlaybackState::Opening | MediaPlaybackState::Buffering => self.waited += 1,
            _ => self.waited += 2, // ended or failed: no point in waiting as long
        }
        if self.waited >= 3 {
            self.connect();
        }
    }

    fn status(&self) -> String {
        let Some(s) = self.current.as_ref().filter(|_| self.playing) else {
            return "Durdu".into();
        };
        if !self.connected {
            return format!("Bağlanıyor: {}", s.name);
        }
        let song = lock(&SONG);
        if self.muted {
            format!("Sessiz: {}", s.name)
        } else if song.is_empty() {
            format!("Çalıyor: {}", s.name)
        } else {
            format!("{song}\n{}", s.name)
        }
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
            Ok(None) => return,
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
fn refresh() {
    update_tray(NIM_MODIFY);
    let (hwnd, panel, flyouts, connecting) =
        app(|a| (a.hwnd, a.panel, a.flyouts(), a.connecting()));
    // SAFETY: Win32 calls on the UI thread without pointers.
    unsafe {
        if connecting {
            SetTimer(Some(hwnd), TIMER_BLINK, 500, None);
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
        CMD_SONG => settings::search_song(),
        settings::CMD_NEXT | settings::CMD_PREVIOUS => {
            app(|a| a.step(if cmd == settings::CMD_NEXT { 1 } else { -1 }));
            refresh();
            panel::refresh_lists();
            panel::select_current();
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
        WM_TIMER if wp.0 == TIMER_UPDATE => {
            // SAFETY: our own timer; from the first check on, once a day.
            unsafe { SetTimer(Some(hwnd), TIMER_UPDATE, 24 * 60 * 60 * 1000, None) };
            let (options, wanted) = app(|a| (a.options, a.settings.updates));
            if wanted {
                update::check(options, false);
            }
        }
        WM_TIMER if wp.0 == TIMER_BLINK => {
            app(|a| a.blink = !a.blink);
            refresh();
        }
        WM_TIMER => {
            app(App::watchdog);
            if app(|a| a.connecting()) {
                refresh();
            }
        }
        WM_STATE => {
            app(|a| a.connected = a.state() == MediaPlaybackState::Playing);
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
            refresh();
            popup::song_changed();
        }
        WM_DESTROY => {
            app(App::stop);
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

/// Draws a small radio, so no icon file or resource compiler is needed.
fn make_icon(rgb: [u8; 3]) -> Result<HICON> {
    let mut pixels = [0u8; 32 * 32 * 4];
    for y in 0..32i32 {
        for x in 0..32i32 {
            let body = (1..31).contains(&x) && (10..30).contains(&y);
            let antenna = y < 10 && (x - (26 - 2 * y)).abs() <= 1;
            let speaker = (x - 11).pow(2) + (y - 20).pow(2) <= 36;
            let dial = (20..28).contains(&x) && ((14..17).contains(&y) || (21..24).contains(&y));
            let color = if body && (speaker || dial) {
                [255; 3]
            } else {
                rgb
            };
            if body || antenna {
                let i = ((y * 32 + x) * 4) as usize;
                pixels[i..i + 4].copy_from_slice(&[color[2], color[1], color[0], 255]);
            }
        }
    }
    let mask = [0u8; 32 * 4];
    // SAFETY: both buffers match the 32x32 sizes passed and outlive the call.
    unsafe { CreateIcon(None, 32, 32, 1, 32, mask.as_ptr(), pixels.as_ptr()) }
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
        let mutex = CreateMutexW(None, false, &HSTRING::from(mutex))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let stations = stations::load().unwrap_or_else(|e| {
            error_box(&format!("İstasyon listesi okunamadı: {e}"));
            Vec::new()
        });
        let (last, volume, volumes) = stations::load_state();

        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let [stopped, playing, connecting] = panel::STATE_COLORS;
        let icons = [
            make_icon(stopped)?,
            make_icon(playing)?,
            make_icon(connecting)?,
        ];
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
        let popup = popup::create(instance)?;
        let player = start_player(volume, hwnd.0 as isize)?;
        let current = stations.iter().find(|s| s.url == last).cloned();
        APP_STATE.set(Some(App {
            hwnd,
            search,
            edit,
            options,
            popup,
            settings: Settings::load(),
            panel,
            player,
            stations,
            results: Vec::new(),
            current,
            playing: false,
            volume,
            volumes,
            muted: false,
            waited: 0,
            connected: false,
            blink: false,
            icons,
        }));
        update_tray(NIM_ADD);
        app(|a| a.tell_windows());
        if app(|a| a.settings.autoplay) || std::env::args().any(|a| a == "--play") {
            command(CMD_TOGGLE);
        }
        SetTimer(Some(hwnd), TIMER_WATCHDOG, 5000, None);
        SetTimer(Some(hwnd), TIMER_UPDATE, 60_000, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            LAST_MESSAGE.set(msg.message);
            if ![panel, search, edit, options]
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
        error_box(&format!("Radiolet başlatılamadı: {}", e.message()));
    }
}
