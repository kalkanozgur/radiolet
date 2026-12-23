#![windows_subsystem = "windows"]
mod net;
mod panel;
mod stations;

use net::Found;
use stations::Station;
use std::{
    cell::{Cell, RefCell},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU32, Ordering::SeqCst},
    },
    thread,
    time::Duration,
};
use windows::{
    Foundation::{TypedEventHandler, Uri},
    Media::{
        Core::MediaSource,
        Playback::{MediaPlaybackState, MediaPlayer},
    },
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::CreateMutexW,
            WinRT::{RO_INIT_SINGLETHREADED, RoInitialize},
        },
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, Result, w},
};

const APP: PCWSTR = w!("Radiolet");
const WM_TRAY: u32 = WM_APP;
const WM_SONG: u32 = WM_APP + 1;
const WM_FOUND: u32 = WM_APP + 2;
const WM_STATE: u32 = WM_APP + 3;

const TIMER_WATCHDOG: usize = 1;
const TIMER_BLINK: usize = 2;

const CMD_TOGGLE: usize = 10;
const CMD_SEARCH: usize = 11;
const CMD_EDIT: usize = 12;
const CMD_QUIT: usize = 13;
const CMD_PANEL: usize = 14;
const CMD_VOLUME: usize = 100; // + 0..=100
const CMD_STATION: usize = 1000; // + index

const ID_FIND: usize = 1; // IDOK, so Enter triggers it
const ID_CLOSE: usize = 2; // IDCANCEL, so Esc triggers it
const ID_QUERY: usize = 20;
const ID_LIST: usize = 21;
const ID_ADD: usize = 22;
const ID_STATUS: usize = 23;

/// Bumped on every play/stop and every search, so late worker threads know they are stale.
static PLAY_ID: AtomicU32 = AtomicU32::new(0);
static SEARCH_ID: AtomicU32 = AtomicU32::new(0);
static SONG: Mutex<String> = Mutex::new(String::new());
static FOUND: Mutex<Option<std::result::Result<Vec<Found>, String>>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

struct App {
    hwnd: HWND,
    search: HWND,
    panel: HWND,
    player: MediaPlayer,
    stations: Vec<Station>,
    results: Vec<Found>,
    current: Option<Station>,
    playing: bool,
    volume: u32,
    waited: u32,
    /// Audio is really coming through, not just requested.
    connected: bool,
    blink: bool,
    icons: [HICON; 3],
}

thread_local! {
    static APP_STATE: RefCell<Option<App>> = const { RefCell::new(None) };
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

impl App {
    fn play(&mut self, station: Station) {
        self.current = Some(station);
        self.playing = true;
        self.connect();
        self.save();
    }

    /// Also used to reconnect after a drop.
    fn connect(&mut self) {
        let Some(station) = &self.current else { return };
        self.waited = 0;
        self.connected = false;
        let id = PLAY_ID.fetch_add(1, SeqCst) + 1;
        lock(&SONG).clear();
        let start = || -> Result<()> {
            let uri = Uri::CreateUri(&HSTRING::from(&station.url))?;
            self.player.SetSource(&MediaSource::CreateFromUri(&uri)?)?;
            self.player.Play()
        };
        // On error stay in the playing state, so the watchdog tries again.
        let _ = start();
        let (url, hwnd) = (station.url.clone(), self.hwnd.0 as isize);
        thread::spawn(move || watch_song(id, &url, hwnd));
    }

    fn stop(&mut self) {
        PLAY_ID.fetch_add(1, SeqCst);
        self.playing = false;
        lock(&SONG).clear();
        // Dropping the source closes the connection; Pause would keep buffering old audio.
        let _ = self.player.SetSource(None);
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
        let _ = self.player.SetVolume(volume as f64 / 100.0);
        if save {
            self.save();
        }
    }

    fn save(&self) {
        stations::save_state(self.current.as_ref().map_or("", |s| &s.url), self.volume);
    }

    fn state(&self) -> Result<MediaPlaybackState> {
        self.player.PlaybackSession()?.PlaybackState()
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
            Ok(MediaPlaybackState::Playing) => self.waited = 0,
            Ok(MediaPlaybackState::Opening | MediaPlaybackState::Buffering) => self.waited += 1,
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
        if song.is_empty() {
            format!("Çalıyor: {}", s.name)
        } else {
            format!("{song}\n{}", s.name)
        }
    }

    fn update_tray(&self, action: NOTIFY_ICON_MESSAGE) {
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
        // SAFETY: `data` is fully initialised, has its size set and outlives the call.
        unsafe {
            let _ = Shell_NotifyIconW(action, &data);
        }
    }
}

fn post(hwnd: isize, msg: u32, id: u32) {
    // SAFETY: posting is allowed from any thread; a dead window only makes it fail.
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(id as usize), LPARAM(0));
    }
}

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
    let (hwnd, panel, connecting) = app(|a| {
        a.update_tray(NIM_MODIFY);
        (a.hwnd, a.panel, a.connecting())
    });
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
    }
}

fn play(station: Station) {
    app(|a| a.play(station));
    refresh();
    panel::refresh_list(app(|a| a.panel));
}

fn command(cmd: usize) {
    match cmd {
        CMD_TOGGLE => {
            app(App::toggle);
            refresh();
            panel::refresh_list(app(|a| a.panel));
        }
        CMD_PANEL => {
            let (hwnd, panel) = app(|a| (a.hwnd, a.panel));
            panel::toggle(hwnd, panel);
        }
        CMD_SEARCH => {
            let search = app(|a| a.search);
            // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
            unsafe {
                let _ = ShowWindow(search, SW_SHOWNORMAL);
                let _ = SetForegroundWindow(search);
                let _ = SetFocus(Some(control(search, ID_QUERY)));
            }
        }
        // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
        CMD_EDIT => unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &HSTRING::from(stations::list_path().as_path()),
                None,
                None,
                SW_SHOWNORMAL,
            );
        },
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
            WM_LBUTTONUP => command(CMD_PANEL),
            WM_RBUTTONUP => command(CMD_TOGGLE),
            _ => {}
        },
        WM_COMMAND => command(wp.0 & 0xffff),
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
            app(|a| a.connected = a.state() == Ok(MediaPlaybackState::Playing));
            refresh();
        }
        WM_SONG if wp.0 as u32 == PLAY_ID.load(SeqCst) => refresh(),
        WM_DESTROY => {
            app(|a| {
                a.stop();
                a.update_tray(NIM_DELETE);
            });
            // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
            unsafe { PostQuitMessage(0) }
        }
        // Explorer restarted and forgot our icon.
        m if m != 0 && m == TASKBAR_CREATED.load(SeqCst) => app(|a| a.update_tray(NIM_ADD)),
        // SAFETY: forwards the arguments Windows gave this window procedure.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

fn control(parent: HWND, id: usize) -> HWND {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe { GetDlgItem(Some(parent), id as i32).unwrap_or_default() }
}

fn set_status(hwnd: HWND, text: &str) {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        let _ = SetWindowTextW(control(hwnd, ID_STATUS), &HSTRING::from(text));
    }
}

fn start_search(hwnd: HWND) {
    let mut buf = [0u16; 200];
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    let len = unsafe { GetWindowTextW(control(hwnd, ID_QUERY), &mut buf) } as usize;
    let query = String::from_utf16_lossy(&buf[..len]).trim().to_owned();
    if query.is_empty() {
        return;
    }
    set_status(hwnd, "Aranıyor...");
    let id = SEARCH_ID.fetch_add(1, SeqCst) + 1;
    let target = hwnd.0 as isize;
    thread::spawn(move || {
        let found = net::search(&query).map_err(|e| e.message().to_string());
        let mut slot = lock(&FOUND);
        if SEARCH_ID.load(SeqCst) == id {
            *slot = Some(found);
            post(target, WM_FOUND, id);
        }
    });
}

fn show_found(hwnd: HWND) {
    let Some(found) = lock(&FOUND).take() else {
        return;
    };
    let (items, status) = match found {
        Ok(v) if v.is_empty() => (v, "Sonuç yok.".into()),
        Ok(v) => {
            let n = v.len();
            (v, format!("{n} istasyon bulundu."))
        }
        Err(e) => (Vec::new(), format!("Arama başarısız: {e}")),
    };
    let list = control(hwnd, ID_LIST);
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        SendMessageW(list, LB_RESETCONTENT, None, None);
        for f in &items {
            let label = HSTRING::from(&f.label);
            SendMessageW(
                list,
                LB_ADDSTRING,
                None,
                Some(LPARAM(label.as_ptr() as isize)),
            );
        }
    }
    app(|a| a.results = items);
    set_status(hwnd, &status);
}

fn add_selected(hwnd: HWND) {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    let index = unsafe { SendMessageW(control(hwnd, ID_LIST), LB_GETCURSEL, None, None) }.0;
    let Some(station) = app(|a| a.results.get(index as usize).map(|f| f.station.clone())) else {
        return set_status(hwnd, "Önce listeden bir istasyon seç.");
    };
    match stations::add(&station) {
        Ok(()) => set_status(hwnd, &format!("Listede, çalınıyor: {}", station.name)),
        Err(e) => set_status(hwnd, &format!("Listeye yazılamadı: {e}")),
    }
    play(station);
}

extern "system" fn search_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
            let in_list = unsafe { GetFocus() } == control(hwnd, ID_LIST);
            match id {
                ID_FIND if in_list => add_selected(hwnd),
                ID_FIND => start_search(hwnd),
                ID_ADD => add_selected(hwnd),
                ID_LIST if code == LBN_DBLCLK => add_selected(hwnd),
                // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
                ID_CLOSE => unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                },
                _ => {}
            }
        }
        WM_FOUND => show_found(hwnd),
        // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
        WM_CLOSE => unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        },
        // SAFETY: forwards the arguments Windows gave this window procedure.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

fn create_search_window(instance: HINSTANCE, icon: HICON) -> Result<HWND> {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        let class = w!("RadioletSearch");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(search_proc),
            hInstance: instance,
            lpszClassName: class,
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as usize as _),
            ..Default::default()
        });
        let px = panel::px;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: px(440),
            bottom: px(380),
        };
        AdjustWindowRect(&mut r, style, false)?;
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        let hwnd = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class,
            w!("Radiolet: istasyon ara"),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let font = panel::font(12, 400, w!("Segoe UI"));
        let tab = WS_TABSTOP.0;
        let border = WS_EX_CLIENTEDGE;
        let none = WINDOW_EX_STYLE(0);
        for (kind, text, id, extra, ex, x, y, w, h) in [
            (
                w!("STATIC"),
                w!("İstasyon adı:"),
                0,
                0,
                none,
                10,
                14,
                80,
                20,
            ),
            (
                w!("EDIT"),
                w!(""),
                ID_QUERY,
                tab | ES_AUTOHSCROLL as u32,
                border,
                92,
                10,
                250,
                24,
            ),
            (
                w!("BUTTON"),
                w!("Ara"),
                ID_FIND,
                tab | BS_DEFPUSHBUTTON as u32,
                none,
                350,
                9,
                80,
                26,
            ),
            (
                w!("LISTBOX"),
                w!(""),
                ID_LIST,
                tab | WS_VSCROLL.0 | LBS_NOTIFY as u32,
                border,
                10,
                44,
                420,
                290,
            ),
            (
                w!("STATIC"),
                w!("Adı yaz, Enter'a bas."),
                ID_STATUS,
                SS_NOPREFIX_ELLIPSIS,
                none,
                10,
                350,
                310,
                20,
            ),
            (
                w!("BUTTON"),
                w!("Ekle ve çal"),
                ID_ADD,
                tab,
                none,
                330,
                344,
                100,
                28,
            ),
        ] {
            let c = CreateWindowExW(
                ex,
                kind,
                text,
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(extra),
                px(x),
                px(y),
                px(w),
                px(h),
                Some(hwnd),
                Some(HMENU(id as _)),
                Some(instance),
                None,
            )?;
            SendMessageW(c, WM_SETFONT, Some(WPARAM(font.0 as usize)), None);
        }
        Ok(hwnd)
    }
}
const SS_NOPREFIX_ELLIPSIS: u32 = 0x80 | 0x4000;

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
        let _mutex = CreateMutexW(None, false, &HSTRING::from(mutex))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let stations = stations::load().unwrap_or_else(|e| {
            error_box(&format!("İstasyon listesi okunamadı: {e}"));
            Vec::new()
        });
        let (last, volume) = stations::load_state();
        let player = MediaPlayer::new()?;
        // Media keys would pause a live stream and fight the reconnect watchdog.
        player.CommandManager()?.SetIsEnabled(false)?;
        player.SetVolume(volume as f64 / 100.0)?;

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
        let search = create_search_window(instance, icons[1])?;
        let panel = panel::create(instance)?;
        let target = hwnd.0 as isize;
        player
            .PlaybackSession()?
            .PlaybackStateChanged(&TypedEventHandler::new(move |_, _| {
                post(target, WM_STATE, 0);
                Ok(())
            }))?;
        let current = stations.iter().find(|s| s.url == last).cloned();
        APP_STATE.set(Some(App {
            hwnd,
            search,
            panel,
            player,
            stations,
            results: Vec::new(),
            current,
            playing: false,
            volume,
            waited: 0,
            connected: false,
            blink: false,
            icons,
        }));
        app(|a| a.update_tray(NIM_ADD));
        SetTimer(Some(hwnd), TIMER_WATCHDOG, 5000, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            LAST_MESSAGE.set(msg.message);
            if !IsDialogMessageW(search, &msg).as_bool() && !IsDialogMessageW(panel, &msg).as_bool()
            {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        error_box(&format!("Radiolet başlatılamadı: {}", e.message()));
    }
}
