//! Settings and about page, drawn like the panel: every row is a setting, a click changes it.
use crate::{
    APP, CMD_PANEL, CMD_TOGGLE, app, command, control, lock, net, panel, popup, post, stations,
    stream, update,
};
use std::{
    cell::{Cell, RefCell},
    fs,
    sync::{atomic::Ordering::SeqCst, mpsc::channel},
    thread,
    time::Duration,
};
use windows::{
    Foundation::Uri,
    Win32::{
        Foundation::*,
        System::Registry::*,
        UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, Result, w},
};

const ID_OPEN: usize = 1; // IDOK, so Enter triggers it
const ID_BACK: usize = 2; // IDCANCEL, so Esc triggers it
pub const ID_LIST: usize = 50;

pub const CMD_NEXT: usize = 17;
pub const CMD_MUTE: usize = 18;
pub const CMD_PREVIOUS: usize = 19;
/// What a click on the tray icon can do.
const CLICKS: [(&str, usize); 5] = [
    ("Paneli aç", CMD_PANEL),
    ("Çal / durdur", CMD_TOGGLE),
    ("Sonraki istasyon", CMD_NEXT),
    ("Sesi kapat / aç", CMD_MUTE),
    ("Hiçbir şey", 0),
];
const BUFFERS: [(&str, u32); 5] = [
    ("0,5 sn", 500),
    ("1 sn", 1000),
    ("3 sn", 3000),
    ("5 sn", 5000),
    ("8 sn", 8000),
];
/// Where the song button searches; the song name goes at the end.
const SERVICES: [(&str, &str); 8] = [
    ("YouTube Music", "https://music.youtube.com/search?q="),
    ("YouTube", "https://www.youtube.com/results?search_query="),
    ("Spotify", "https://open.spotify.com/search/"),
    ("Apple Music", "https://music.apple.com/search?term="),
    ("Bandcamp", "https://bandcamp.com/search?q="),
    ("Discogs", "https://www.discogs.com/search/?q="),
    ("Qobuz", "https://www.qobuz.com/us-en/search/tracks/"),
    ("Kapalı", ""),
];
/// These sell or stream releases only, so what no shop knows is not worth looking up there.
const SHOPS: [usize; 3] = [2, 3, 6];
const YOUTUBE: usize = 1;
const WM_ASKED: u32 = WM_APP + 5;
/// Below the version, which is a row of its own.
const ABOUT: [(&str, &str, &str); 3] = [
    ("Lisans", "MIT", ""),
    (
        "Kaynak kod",
        "GitHub",
        "https://github.com/kalkanozgur/radiolet",
    ),
    (
        "İstasyon verisi",
        "radio-browser.info",
        "https://www.radio-browser.info",
    ),
];

/// Lists are kept as positions in the tables above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    left: usize,
    right: usize,
    buffer: usize,
    service: usize,
    pub autoplay: bool,
    pub popup: bool,
    /// Say when a new version is out.
    pub updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            left: 0,
            right: 1,
            buffer: 2,
            service: 0,
            autoplay: false,
            popup: true,
            updates: true,
        }
    }
}

impl Settings {
    /// Anything missing or out of range keeps its default.
    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let Ok(value) = value.trim().parse::<usize>() else {
                continue;
            };
            match key.trim() {
                "left_click" if value < CLICKS.len() => s.left = value,
                "right_click" if value < CLICKS.len() => s.right = value,
                "buffer" if value < BUFFERS.len() => s.buffer = value,
                "song_search" if value < SERVICES.len() => s.service = value,
                "play_on_open" => s.autoplay = value == 1,
                "song_popup" => s.popup = value == 1,
                "update_check" => s.updates = value == 1,
                _ => {}
            }
        }
        s.keep_panel_reachable(false);
        s
    }

    fn text(&self) -> String {
        format!(
            "left_click={}\nright_click={}\nbuffer={}\nsong_search={}\nplay_on_open={}\nsong_popup={}\nupdate_check={}\n",
            self.left,
            self.right,
            self.buffer,
            self.service,
            self.autoplay as u8,
            self.popup as u8,
            self.updates as u8
        )
    }

    /// One of the two clicks has to open the panel, or there is no way back to this page.
    fn keep_panel_reachable(&mut self, right_changed: bool) {
        if self.left != 0 && self.right != 0 {
            *(if right_changed {
                &mut self.left
            } else {
                &mut self.right
            }) = 0;
        }
    }

    pub fn load() -> Self {
        let s = Self::parse(&fs::read_to_string(path()).unwrap_or_default());
        stream::BUFFER_MS.store(BUFFERS[s.buffer].1, SeqCst);
        s
    }

    pub fn click(&self, right: bool) -> usize {
        CLICKS[if right { self.right } else { self.left }].1
    }

    pub fn searches(&self) -> bool {
        !SERVICES[self.service].1.is_empty()
    }
}

fn path() -> std::path::PathBuf {
    stations::dir().join("settings.txt")
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

fn starts_with_windows() -> bool {
    // SAFETY: only asks whether the value exists; no buffer is passed.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            APP,
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
    }
    .is_ok()
}

fn set_start_with_windows(on: bool) -> bool {
    if !on {
        // SAFETY: static strings only.
        return unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, APP) }.is_ok();
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let line = HSTRING::from(format!("\"{}\"", exe.display()));
    let size = (line.len() as u32 + 1) * 2;
    let data = Some(line.as_ptr() as *const _);
    // SAFETY: `line` outlives the call and `size` covers its characters and closing zero.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, APP, REG_SZ.0, data, size) }.is_ok()
}

fn open_web(url: &str) {
    // SAFETY: the string outlives the call; callers pass https addresses of our own.
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

/// The song without what keeps a search from finding it: "(Official Video)", "[HD]", the dash.
fn search_words(song: &str) -> String {
    let mut depth = 0;
    let kept: String = song
        .chars()
        .filter(|c| {
            depth += matches!(c, '(' | '[') as i32;
            let keep = depth == 0;
            depth = (depth - matches!(c, ')' | ']') as i32).max(0);
            keep
        })
        .collect();
    let words = |text: &str| {
        let words = text
            .split_whitespace()
            .filter(|w| !["-", "\u{2013}"].contains(w));
        words.collect::<Vec<_>>().join(" ")
    };
    Some(words(&kept))
        .filter(|w| !w.is_empty())
        .unwrap_or_else(|| words(song))
}

/// The service after this one. The last entry of the table means "off".
fn next_service(service: usize) -> usize {
    (service + 1) % (SERVICES.len() - 1)
}

/// Looks the current song up on the chosen service, or on YouTube when record shops do not know
/// it. Asked again for the same song, goes on to the next service.
pub fn search_song() {
    let (song, chosen, hwnd) = (
        lock(&crate::SONG).clone(),
        app(|a| a.settings.service),
        app(|a| a.options.0 as isize),
    );
    if song.is_empty() || SERVICES[chosen].1.is_empty() {
        return;
    }
    let last = SEARCHED.with_borrow(|l| (l.0 == song && l.1 == chosen).then_some(l.2));
    match last {
        Some(None) => {} // still asking
        Some(Some(opened)) => open_search(next_service(opened)),
        None => {
            let words = search_words(&song);
            SEARCHED.set((song, chosen, None));
            if !SHOPS.contains(&chosen) {
                return open_search(chosen);
            }
            thread::spawn(move || {
                let (answer, asked) = channel();
                thread::spawn(move || answer.send(net::is_released(&words)));
                // Slow or failed: go by the user's choice.
                let known = asked.recv_timeout(Duration::from_secs(3));
                let missing = matches!(known, Ok(Ok(false)));
                post(hwnd, WM_ASKED, missing as u32);
            });
        }
    }
}

fn open_search(service: usize) {
    let words = SEARCHED.with_borrow_mut(|last| {
        last.2 = Some(service);
        search_words(&last.0)
    });
    if let Ok(words) = Uri::EscapeComponent(&HSTRING::from(words)) {
        open_web(&format!(
            "{}{}",
            SERVICES[service].1,
            words.to_string_lossy()
        ));
    }
}

thread_local! {
    /// Song, chosen service and the service opened last; none while still asking.
    static SEARCHED: RefCell<(String, usize, Option<usize>)> =
        const { RefCell::new((String::new(), 0, None)) };
    static IN_ABOUT: Cell<bool> = const { Cell::new(false) };
}

fn rows() -> Vec<(String, String)> {
    if IN_ABOUT.get() {
        let version = (format!("Sürüm {}", update::VERSION), update::status());
        let rest = ABOUT.iter().map(|r| (r.0.into(), r.1.into()));
        return [version].into_iter().chain(rest).collect();
    }
    let s = app(|a| a.settings);
    let on = |v| if v { "Açık" } else { "Kapalı" };
    let about = update::available().map_or("\u{203A}".into(), |tag| format!("{tag} çıktı"));
    [
        ("Windows ile başlat", on(starts_with_windows())),
        ("Açılınca çal", on(s.autoplay)),
        ("Simgeye sol tık", CLICKS[s.left].0),
        ("Simgeye sağ tık", CLICKS[s.right].0),
        ("Şarkı değişince bildir", on(s.popup)),
        ("Tampon", BUFFERS[s.buffer].0),
        ("Şarkıyı ara", SERVICES[s.service].0),
        ("Yeni sürümü haber ver", on(s.updates)),
        ("Hakkında", about.as_str()),
    ]
    .map(|(name, value)| (name.into(), value.into()))
    .to_vec()
}

fn fill(hwnd: HWND, row: usize) {
    let list = control(hwnd, ID_LIST);
    // Whole sentences, because this is what a screen reader reads.
    let names: Vec<_> = rows()
        .iter()
        .map(|(n, v)| HSTRING::from(format!("{n}: {v}")))
        .collect();
    panel::set_rows(list, &names);
    panel::send(list, LB_SETCURSEL, row, 0);
}

fn show_page(hwnd: HWND, about: bool) {
    IN_ABOUT.set(about);
    fill(hwnd, 0);
    panel::repaint(hwnd, None);
}

pub fn open() {
    open_page(false);
}

pub fn open_page(about: bool) {
    let (owner, panel, hwnd) = app(|a| (a.hwnd, a.panel, a.options));
    show_page(hwnd, about);
    let list = control(hwnd, ID_LIST);
    panel::show(owner, hwnd, list, list);
    panel::hide(panel);
}

/// Moves the chosen row to its next value, or opens what it points to.
fn activate(hwnd: HWND) {
    let row = panel::send(control(hwnd, ID_LIST), LB_GETCURSEL, 0, 0) as usize;
    if IN_ABOUT.get() {
        if row == 0 {
            update::go_on(hwnd);
            fill(hwnd, 0);
        } else if let Some((_, _, url)) = ABOUT.get(row - 1).filter(|r| !r.2.is_empty()) {
            open_web(url);
        }
        return;
    }
    let next = |value: &mut usize, count| *value = (*value + 1) % count;
    let mut s = app(|a| a.settings);
    match row {
        0 => {
            set_start_with_windows(!starts_with_windows());
        }
        1 => s.autoplay = !s.autoplay,
        2 | 3 => {
            next(
                if row == 2 { &mut s.left } else { &mut s.right },
                CLICKS.len(),
            );
            s.keep_panel_reachable(row == 3);
        }
        4 => s.popup = !s.popup,
        5 => next(&mut s.buffer, BUFFERS.len()),
        6 => next(&mut s.service, SERVICES.len()),
        7 => s.updates = !s.updates,
        8 => return show_page(hwnd, true),
        _ => return,
    }
    stream::BUFFER_MS.store(BUFFERS[s.buffer].1, SeqCst);
    app(|a| a.settings = s);
    // Losing a setting is harmless, so a failed write is ignored.
    let _ = fs::write(path(), s.text());
    fill(hwnd, row);
}

extern "system" fn settings_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            match id {
                ID_OPEN if focus == control(hwnd, ID_BACK) => {
                    panel::send(focus, BM_CLICK, 0, 0);
                }
                ID_OPEN => activate(hwnd),
                // Arrow keys also change the selection; only a mouse click should act.
                ID_LIST if code == LBN_SELCHANGE && crate::last_message() == WM_LBUTTONUP => {
                    activate(hwnd)
                }
                ID_LIST if code == LBN_DBLCLK => activate(hwnd),
                ID_BACK if code == BN_CLICKED && IN_ABOUT.get() => show_page(hwnd, false),
                ID_BACK if code == BN_CLICKED => panel::open(),
                _ => {}
            }
        }
        update::WM_UPDATE => {
            if IN_ABOUT.get() {
                fill(hwnd, 0);
            }
            match (wp.0 as u32, update::available()) {
                (update::INSTALLED, _) => {
                    crate::RESUME.set(app(|a| a.playing));
                    command(crate::CMD_QUIT);
                }
                (update::FOUND_BY_ITSELF, Some(tag)) => popup::new_version(&tag),
                _ => {}
            }
        }
        WM_ASKED => {
            let (chosen, opened) = SEARCHED.with_borrow(|last| (last.1, last.2));
            if opened.is_none() {
                open_search(if wp.0 == 1 { YOUTUBE } else { chosen });
            }
        }
        // SAFETY: WM_DRAWITEM always carries a valid DRAWITEMSTRUCT.
        WM_DRAWITEM => match unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) } {
            item if item.CtlID as usize == ID_LIST => {
                panel::draw_setting(item, rows().get(item.itemID as usize))
            }
            item => panel::draw_button(item, "\u{E72B}", false, panel::Look::Plain),
        },
        WM_PAINT => panel::paint(hwnd, |dc| {
            let title = if IN_ABOUT.get() {
                "Hakkında"
            } else {
                "Ayarlar"
            };
            panel::draw_title(dc, title, [56, 42, 300, 74]);
        }),
        _ => return panel::flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    panel::create_flyout(
        instance,
        w!("RadioletSettings"),
        w!("Radiolet: ayarlar"),
        settings_proc,
        &[
            (
                w!("LISTBOX"),
                w!("Ayarlar"),
                ID_LIST,
                panel::LIST,
                [12, 82, 308, 466],
            ),
            (
                w!("BUTTON"),
                w!("Geri"),
                ID_BACK,
                panel::BUTTON,
                [12, 42, 48, 74],
            ),
        ],
    )
}

pub fn click(right: bool) {
    command(app(|a| a.settings.click(right)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn song_search() {
        assert_eq!(
            search_words("Tarkan - Kuzu Kuzu (Official [HD] Video)"),
            "Tarkan Kuzu Kuzu"
        );
        assert_eq!(search_words("Jay-Z\tEncore) [Live"), "Jay-Z Encore)");
        assert_eq!(search_words("(Intro)"), "(Intro)");
        // Asking again goes through every service once, never "off", and starts over.
        let order: Vec<_> = std::iter::successors(Some(6), |s| Some(next_service(*s)))
            .take(8)
            .collect();
        assert_eq!(order, [6, 0, 1, 2, 3, 4, 5, 6]);
        assert!(order.iter().all(|s| !SERVICES[*s].1.is_empty()));
        assert_eq!(
            SHOPS.map(|s| SERVICES[s].0),
            ["Spotify", "Apple Music", "Qobuz"]
        );
        assert_eq!(SERVICES[YOUTUBE].0, "YouTube");
    }

    #[test]
    fn settings_survive_a_round_trip_and_bad_input() {
        let s = Settings {
            left: 3,
            right: 0,
            buffer: 4,
            service: 7,
            autoplay: true,
            popup: false,
            updates: false,
        };
        assert_eq!(Settings::parse(&s.text()), s);
        assert!(!s.searches());
        let bad = Settings::parse("left_click=99\nbuffer=-1\nsong_search=x\nyok\n=\n");
        assert_eq!(bad, Settings::default());
        // Never both clicks without the panel.
        assert_eq!(
            Settings::parse("left_click=1\nright_click=2").click(true),
            CMD_PANEL
        );
    }
}
