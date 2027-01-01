//! Settings and about page, drawn like the panel: every row is a setting, a click changes it.
use crate::{
    APP, CMD_PANEL, CMD_TOGGLE, account, app, command, control, history, lang,
    lang::{Text, t},
    lock, net, panel,
    panel::{Setting, Value},
    popup, post, remote, share, stations, stream, suggest,
    taste::{self, MOST_STYLES, STYLES, Taste},
    update,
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
        Graphics::Gdi::ClientToScreen,
        System::Registry::*,
        UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, Result, w},
};

const ID_OPEN: usize = 1; // IDOK, so Enter triggers it
const ID_BACK: usize = 2; // IDCANCEL, so Esc triggers it
pub const ID_LIST: usize = 50;
const ID_ABOUT: usize = 51;
const ID_QUIT: usize = 52;

pub const CMD_NEXT: usize = 17;
pub const CMD_MUTE: usize = 18;
pub const CMD_PREVIOUS: usize = 19;
/// What a click on the tray icon can do.
const CLICKS: [(Text, usize); 5] = [
    (lang::OPEN_PANEL, CMD_PANEL),
    (lang::PLAY_STOP, CMD_TOGGLE),
    (lang::NEXT, CMD_NEXT),
    (lang::MUTE, CMD_MUTE),
    (lang::NOTHING, 0),
];
const BUFFERS: [u32; 5] = [500, 1000, 3000, 5000, 8000];
const THEMES: [Text; 4] = [lang::SYSTEM, lang::DARK, lang::LIGHT, lang::AMOLED];
/// Each language is named in itself.
fn languages() -> [&'static str; 3] {
    [t(lang::SYSTEM), "English", "Türkçe"]
}
/// What the next suggestion is chosen by.
const PRIORITIES: [Text; 4] = [
    lang::BY_SMART,
    lang::BY_ARTIST,
    lang::BY_STYLE,
    lang::BY_PREFERENCES,
];
/// Where the song button searches; the song name goes at the end.
const SERVICES: [(&str, &str); 7] = [
    ("YouTube Music", "https://music.youtube.com/search?q="),
    ("YouTube", "https://www.youtube.com/results?search_query="),
    ("Spotify", "https://open.spotify.com/search/"),
    ("Apple Music", "https://music.apple.com/search?term="),
    ("Bandcamp", "https://bandcamp.com/search?q="),
    ("Discogs", "https://www.discogs.com/search/?q="),
    ("Qobuz", "https://www.qobuz.com/us-en/search/tracks/"),
];
/// These sell or stream releases only, so what no shop knows is not worth looking up there.
const SHOPS: [usize; 3] = [2, 3, 6];
const YOUTUBE: usize = 1;
const WM_ASKED: u32 = WM_APP + 5;
/// The order of the menu. Files keep positions in `SERVICES`, which therefore stays as it is.
const MENU: [usize; 7] = [2, 1, 0, 3, 4, 5, 6];
/// The menu's names, and at its end the choice of none.
fn services() -> [&'static str; MENU.len() + 1] {
    std::array::from_fn(|i| MENU.get(i).map_or_else(|| t(lang::OFF), |s| SERVICES[*s].0))
}
/// One more whenever the guide's texts tell about something new: then it opens by itself, once.
const GUIDE: usize = 2;
/// Below the version, its link and the guide, which are rows of their own.
const ABOUT: [(Text, &str, &str); 5] = [
    // Opens the form for faults and ideas and fills the version in.
    (
        lang::FEEDBACK,
        "",
        concat!(
            "https://kalkanozgur.github.io/radiolet/feedback#windows/",
            env!("CARGO_PKG_VERSION")
        ),
    ),
    (
        lang::PRIVACY,
        "",
        "https://kalkanozgur.github.io/radiolet/privacy",
    ),
    (lang::LICENSE, "MIT", ""),
    (
        lang::SOURCE,
        "GitHub",
        "https://github.com/kalkanozgur/radiolet",
    ),
    (
        lang::STATION_DATA,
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
    /// Turn loud stations down to the level of the others.
    pub even: bool,
    service: usize,
    /// Whether songs can be looked up at all.
    pub song_button: bool,
    pub autoplay: bool,
    pub popup: bool,
    /// Ask MusicBrainz for the cover, genre and year of each song.
    pub details: bool,
    /// Say when a new version is out.
    pub updates: bool,
    /// Keep what is listened to and suggest stations from it.
    pub suggest: bool,
    /// Also count the artists heard and ask MusicBrainz about them.
    pub artists: bool,
    /// Keep the songs heard, to look at later.
    pub history: bool,
    /// The next station is a suggestion, not the next one of the list.
    pub smart_next: bool,
    /// A position in `PRIORITIES`.
    priority: usize,
    /// One bit for each of `STYLES`.
    styles: usize,
    boost_favorites: bool,
    pub reduce_repeats: bool,
    /// Let the user's other devices on the network control this one.
    pub remote: bool,
    /// A position in `THEMES`.
    theme: usize,
    /// System, English or Turkish.
    language: usize,
    /// The last `GUIDE` that was shown.
    guide: usize,
}

/// What the window shows: the settings, or a page behind them.
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Settings,
    About,
    /// What is new and how the program is used; `once` when it came up by itself.
    Guide {
        once: bool,
    },
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            left: 0,
            right: 1,
            buffer: 2,
            even: true,
            service: 0,
            song_button: true,
            autoplay: false,
            popup: true,
            details: true,
            updates: true,
            suggest: false,
            artists: false,
            history: true,
            smart_next: false,
            priority: 0,
            styles: 0,
            boost_favorites: true,
            reduce_repeats: true,
            remote: false,
            theme: 0,
            language: 0,
            guide: 0,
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
                "even_loudness" => s.even = value == 1,
                "song_search" if value < SERVICES.len() => s.service = value,
                // Older files said "off" as one more service.
                "song_search" if value == SERVICES.len() => s.song_button = false,
                "song_button" => s.song_button = value == 1,
                "play_on_open" => s.autoplay = value == 1,
                "song_popup" => s.popup = value == 1,
                "song_details" => s.details = value == 1,
                "update_check" => s.updates = value == 1,
                "suggestions" => s.suggest = value == 1,
                "artist_genres" => s.artists = value == 1,
                "song_history" => s.history = value == 1,
                "smart_next" => s.smart_next = value == 1,
                "next_priority" if value < PRIORITIES.len() => s.priority = value,
                "styles" if value < 1 << STYLES.len() => s.styles = value,
                "boost_favorites" => s.boost_favorites = value == 1,
                "reduce_repeats" => s.reduce_repeats = value == 1,
                "remote" => s.remote = value == 1,
                "theme" if value < THEMES.len() => s.theme = value,
                "language" if value < 3 => s.language = value,
                "guide" => s.guide = value,
                _ => {}
            }
        }
        s.keep_panel_reachable(false);
        s
    }

    fn text(&self) -> String {
        format!(
            "left_click={}\nright_click={}\nbuffer={}\neven_loudness={}\nsong_search={}\nplay_on_open={}\nsong_popup={}\nupdate_check={}\nsuggestions={}\nsong_button={}\nartist_genres={}\nsong_history={}\ntheme={}\nlanguage={}\nsong_details={}\nsmart_next={}\nnext_priority={}\nstyles={}\nboost_favorites={}\nreduce_repeats={}\nremote={}\nguide={}\n",
            self.left,
            self.right,
            self.buffer,
            self.even as u8,
            self.service,
            self.autoplay as u8,
            self.popup as u8,
            self.updates as u8,
            self.suggest as u8,
            self.song_button as u8,
            self.artists as u8,
            self.history as u8,
            self.theme,
            self.language,
            self.details as u8,
            self.smart_next as u8,
            self.priority,
            self.styles,
            self.boost_favorites as u8,
            self.reduce_repeats as u8,
            self.remote as u8,
            self.guide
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
        s.apply();
        s
    }

    /// What other parts of the program read on their own.
    fn apply(&self) {
        stream::BUFFER_MS.store(BUFFERS[self.buffer], SeqCst);
        panel::set_theme(self.theme);
        lang::set(self.language);
    }

    pub fn click(&self, right: bool) -> usize {
        CLICKS[if right { self.right } else { self.left }].1
    }

    /// The place of the service in `services`.
    fn service_row(&self) -> usize {
        let at = MENU.iter().position(|i| *i == self.service);
        at.filter(|_| self.song_button).unwrap_or(MENU.len())
    }

    pub fn taste(&self) -> Taste {
        Taste {
            priority: self.priority,
            styles: self.styles,
            boost_favorites: self.boost_favorites,
        }
    }

    /// Styles picked by hand need nothing of what was heard.
    fn flip_smart_next(&mut self) {
        self.smart_next = !self.smart_next;
        // It has little to go by without the listening history.
        self.suggest |= self.smart_next;
    }

    pub fn suggests(&self) -> bool {
        self.suggest || self.taste().by_hand()
    }

    /// The styles picked by hand, in the program's language.
    pub fn style_names(&self) -> Vec<&'static str> {
        let on = |i: &usize| self.styles >> i & 1 == 1;
        let all = (0..STYLES.len()).filter(on);
        all.map(|i| t(lang::STYLE_NAMES[i])).collect()
    }

    /// Picked to be used; without any, what was heard counts again.
    fn love(&mut self, styles: usize) {
        self.styles = styles;
        if styles != 0 {
            self.priority = taste::PREFERENCES;
        } else if self.priority == taste::PREFERENCES {
            self.priority = 0;
        }
    }

    pub fn service_name(&self) -> &'static str {
        SERVICES[self.service].0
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
    write_text(RUN_KEY, APP, &format!("\"{}\"", exe.display()).into())
}

/// A value of the user's part of the registry.
pub fn write_text(key: PCWSTR, name: PCWSTR, text: &HSTRING) -> bool {
    let size = (text.len() as u32 + 1) * 2;
    let data = Some(text.as_ptr() as *const _);
    // SAFETY: `text` outlives the call and `size` covers its characters and closing zero.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, data, size) }.is_ok()
}

pub fn open_web(url: &str) {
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
pub fn search_words(song: &str) -> String {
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

/// A click on the card: the current song, if there is one.
pub fn search_song() {
    if app(|a| a.settings.song_button) {
        search_for(lock(&crate::SONG).clone());
    }
}

/// Looks a song up on the chosen service, or on YouTube when record shops do not know it.
pub fn search_for(song: String) {
    let (settings, hwnd) = (app(|a| a.settings), app(|a| a.options.0 as isize));
    let asking = ASKED.with_borrow(Option::is_some);
    if song.is_empty() || asking {
        return;
    }
    let (words, chosen) = (search_words(&song), settings.service);
    if !SHOPS.contains(&chosen) {
        return open_search(chosen, &words);
    }
    ASKED.set(Some((words.clone(), chosen)));
    thread::spawn(move || {
        let (answer, asked) = channel();
        thread::spawn(move || answer.send(net::is_released(&words)));
        // Slow or failed: go by the user's choice.
        let known = asked.recv_timeout(Duration::from_secs(3));
        let missing = matches!(known, Ok(Ok(false)));
        post(hwnd, WM_ASKED, missing as u32);
    });
}

fn open_search(service: usize, words: &str) {
    if let Ok(words) = Uri::EscapeComponent(&HSTRING::from(words)) {
        open_web(&format!(
            "{}{}",
            SERVICES[service].1,
            words.to_string_lossy()
        ));
    }
}

thread_local! {
    /// Words and service of a search that waits for the catalogue's answer.
    static ASKED: RefCell<Option<(String, usize)>> = const { RefCell::new(None) };
    static PAGE: Cell<Page> = const { Cell::new(Page::Settings) };
    /// The version's link was copied since the about page came up.
    static COPIED: Cell<bool> = const { Cell::new(false) };
}

/// Row heights in 96 dpi pixels: the row itself, and a group's name above its first row.
const ROW: i32 = 26;
const HEADING: i32 = 18;

fn rows() -> Vec<Setting> {
    let row = |name: Text, value, above, heading, first, last| Setting {
        name: t(name).into(),
        value,
        above,
        heading,
        first,
        last,
    };
    if let Page::Guide { .. } = PAGE.get() {
        let lines = lang::GUIDE_LINES.iter().enumerate();
        let half = lang::GUIDE_LINES.len() / 2;
        return lines
            .map(|(i, (name, words))| {
                let first = i % half == 0;
                let heading = match i / half {
                    _ if !first => "",
                    0 => t(lang::GUIDE_NEW),
                    _ => t(lang::GUIDE_HOW),
                };
                let above = if first { HEADING } else { 0 };
                let last = i % half == half - 1;
                row(*name, Value::Words(t(*words)), above, heading, first, last)
            })
            .collect();
    }
    if PAGE.get() == Page::About {
        let version = Setting {
            name: lang::with(lang::VERSION, update::VERSION),
            value: Value::Text(update::status()),
            above: 0,
            heading: "",
            first: true,
            last: false,
        };
        let copy = t(if COPIED.get() {
            lang::COPIED
        } else {
            lang::COPY
        });
        let link = row(
            lang::SHARE_VERSION,
            Value::Text(copy.into()),
            0,
            "",
            false,
            false,
        );
        let guide = Value::Text(t(lang::READ).into());
        let guide = row(lang::GUIDE, guide, 0, "", false, false);
        let mut rows = vec![version, link, guide];
        for (i, (name, value, _)) in ABOUT.iter().enumerate() {
            let value = Value::Text((*value).into());
            rows.push(row(*name, value, 0, "", false, i + 1 == ABOUT.len()));
        }
        return rows;
    }
    let s = app(|a| a.settings);
    let pick = |v: &str| Value::Choice(v.into());
    use Value::Switch;
    let unwanted = app(|a| a.unwanted.len());
    let styles = match s.style_names()[..] {
        [] => t(lang::NO_STYLES).into(),
        [one] => one.into(),
        ref many => lang::with(lang::SOME_STYLES, &many.len().to_string()),
    };
    let mut rows = vec![
        row(
            lang::START_WITH_WINDOWS,
            Switch(starts_with_windows()),
            HEADING,
            t(lang::GENERAL),
            true,
            false,
        ),
        row(lang::AUTOPLAY, Switch(s.autoplay), 0, "", false, false),
        row(lang::SONG_POPUP, Switch(s.popup), 0, "", false, false),
        row(lang::NEW_VERSIONS, Switch(s.updates), 0, "", false, false),
        row(lang::THEME, pick(t(THEMES[s.theme])), 0, "", false, false),
        row(
            lang::LANGUAGE,
            pick(languages()[s.language]),
            0,
            "",
            false,
            true,
        ),
        row(
            lang::LEFT_CLICK,
            pick(t(CLICKS[s.left].0)),
            HEADING,
            t(lang::TRAY),
            true,
            false,
        ),
        row(
            lang::RIGHT_CLICK,
            pick(t(CLICKS[s.right].0)),
            0,
            "",
            false,
            true,
        ),
        row(
            lang::BUFFER,
            pick(t(lang::SECONDS[s.buffer])),
            HEADING,
            t(lang::PLAYBACK),
            true,
            false,
        ),
        row(lang::EVEN, Switch(s.even), 0, "", false, false),
        row(
            lang::SEARCH_SERVICE,
            pick(services()[s.service_row()]),
            0,
            "",
            false,
            false,
        ),
        row(lang::KEEP_SONGS, Switch(s.history), 0, "", false, false),
        row(lang::CLEAR, Value::Text(String::new()), 0, "", false, false),
        // Turning this one off also deletes it.
        row(lang::KEEP_LISTENING, Switch(s.suggest), 0, "", false, false),
        // Names where the artists go, because they leave the computer.
        row(lang::ASK_ARTISTS, Switch(s.artists), 0, "", false, false),
        row(lang::SONG_DETAILS, Switch(s.details), 0, "", false, true),
        row(
            lang::SMART_NEXT,
            Switch(s.smart_next),
            HEADING,
            t(lang::DISCOVERY),
            true,
            false,
        ),
        row(
            lang::NEXT_PRIORITY,
            pick(t(PRIORITIES[s.priority])),
            0,
            "",
            false,
            false,
        ),
        row(lang::STYLES, pick(&styles), 0, "", false, false),
        row(
            lang::BOOST_FAVORITES,
            Switch(s.boost_favorites),
            0,
            "",
            false,
            false,
        ),
        row(
            lang::REDUCE_REPEATS,
            Switch(s.reduce_repeats),
            0,
            "",
            false,
            unwanted == 0,
        ),
    ];
    if unwanted > 0 {
        let count = pick(&unwanted.to_string());
        rows.push(row(lang::UNWANTED, count, 0, "", false, true));
    }
    if let Some(status) = account::status() {
        let (value, heading) = (pick(status), t(lang::ACCOUNT));
        let alone = account::me().is_none();
        rows.push(row(lang::SYNC_SONGS, value, HEADING, heading, true, alone));
        if !alone {
            rows.push(row(lang::REMOTE, Switch(s.remote), 0, "", false, false));
            let value = pick(remote::status());
            rows.push(row(lang::DEVICES, value, 0, "", false, true));
        }
    }
    rows
}

fn fill(hwnd: HWND, row: usize) {
    let list = control(hwnd, ID_LIST);
    // Whole sentences, because this is what a screen reader reads.
    let names: Vec<_> = rows()
        .iter()
        .map(|row| {
            let value = match &row.value {
                Value::Switch(true) => t(lang::ON),
                Value::Switch(false) => t(lang::OFF),
                Value::Choice(v) | Value::Text(v) => v,
                Value::Words(v) => v,
            };
            HSTRING::from(format!("{}: {value}", row.name))
        })
        .collect();
    panel::set_rows(list, &names);
    panel::send(list, LB_SETCURSEL, row, 0);
}

/// The state of the account changed, which its row shows.
pub fn account_changed() {
    let hwnd = app(|a| a.options);
    // SAFETY: plain query.
    if PAGE.get() == Page::Settings && unsafe { IsWindowVisible(hwnd) }.as_bool() {
        let row = panel::send(control(hwnd, ID_LIST), LB_GETCURSEL, 0, 0);
        fill(hwnd, row as usize);
    }
}

fn account_row() -> usize {
    21 + app(|a| !a.unwanted.is_empty()) as usize
}

/// Where the menu of the devices opens; none while the row is not on the screen.
pub fn devices_row() -> Option<(HWND, POINT)> {
    let hwnd = app(|a| a.options);
    // SAFETY: plain query.
    let shown = PAGE.get() == Page::Settings && unsafe { IsWindowVisible(hwnd) }.as_bool();
    (shown && account::me().is_some()).then(|| (hwnd, below(hwnd, account_row() + 2)))
}

fn show_page(hwnd: HWND, page: Page, row: usize) {
    PAGE.set(page);
    COPIED.set(false);
    // SAFETY: shows or hides our own button; the pages behind it need none to reach themselves.
    unsafe {
        let shown = if page == Page::Settings {
            SW_SHOWNA
        } else {
            SW_HIDE
        };
        let _ = ShowWindow(control(hwnd, ID_ABOUT), shown);
    }
    name_about(hwnd);
    fill(hwnd, row);
    panel::repaint(hwnd, None);
}

/// The button's name is what a screen reader says, so it tells of a new version too.
fn name_about(hwnd: HWND) {
    let name = update::available().map_or_else(
        || t(lang::ABOUT).into(),
        |tag| lang::with(lang::ABOUT_NEW, &tag),
    );
    panel::set_text(control(hwnd, ID_ABOUT), &name);
    panel::repaint(control(hwnd, ID_ABOUT), None);
}

pub fn relabel(hwnd: HWND) {
    for (id, text) in [
        (ID_LIST, lang::SETTINGS),
        (ID_BACK, lang::BACK),
        (ID_QUIT, lang::QUIT),
    ] {
        panel::set_text(control(hwnd, id), t(text));
    }
    name_about(hwnd);
}

pub fn open() {
    open_page(Page::Settings);
}

pub fn open_about() {
    open_page(Page::About);
}

/// Shows the guide in the place of the panel if its texts are new; says whether it did.
pub fn guide_once() -> bool {
    let mut s = app(|a| a.settings);
    let new = s.guide < GUIDE;
    if new {
        s.guide = GUIDE;
        store(s);
        open_page(Page::Guide { once: true });
    }
    new
}

fn open_page(page: Page) {
    let (owner, panel, hwnd) = app(|a| (a.hwnd, a.panel, a.options));
    show_page(hwnd, page, 0);
    let list = control(hwnd, ID_LIST);
    panel::show(owner, hwnd, list, list);
    panel::hide(panel);
}

/// Which entries of a menu are marked.
pub enum Marks {
    /// The entries are actions.
    None,
    One(usize),
    /// One bit for each entry, and how many may be marked.
    Any(usize, usize),
}

/// A menu under the row's value with the current one marked; none when closed without a pick.
fn choose(hwnd: HWND, row: usize, names: &[&str], current: usize) -> Option<usize> {
    menu(hwnd, below(hwnd, row), names, Marks::One(current))
}

/// The styles with a mark each, by name; the menu stays until it is closed without a pick.
fn choose_styles(hwnd: HWND, at: POINT, mut styles: usize) -> usize {
    let mut all: Vec<_> = lang::STYLE_NAMES.map(t).into_iter().enumerate().collect();
    all.sort_by_key(|(_, name)| *name);
    let names: Vec<_> = all.iter().map(|(_, name)| *name).collect();
    loop {
        let on = all.iter().map(|(style, _)| styles >> style & 1);
        let marks = on.enumerate().map(|(i, on)| on << i).sum();
        let Some(picked) = menu(hwnd, at, &names, Marks::Any(marks, MOST_STYLES)) else {
            return styles;
        };
        styles ^= 1 << all[picked].0;
    }
}

/// Those chosen here may be suggested again; the latest come first.
fn choose_unwanted(hwnd: HWND, at: POINT) {
    loop {
        let names: Vec<_> = app(|a| a.unwanted.iter().rev().map(|s| s.name.clone()).collect());
        let names: Vec<_> = names.iter().map(String::as_str).take(40).collect();
        let all = Marks::Any(usize::MAX, usize::MAX);
        if names.is_empty() {
            return;
        }
        let Some(picked) = menu(hwnd, at, &names, all) else {
            return;
        };
        app(|a| {
            a.unwanted.remove(a.unwanted.len() - 1 - picked);
            stations::save_unwanted(&a.unwanted);
        });
    }
}

/// Asked for on the search page, under one of its buttons.
pub fn pick_styles(hwnd: HWND, button: HWND) {
    let mut r = RECT::default();
    // SAFETY: `r` is a local that outlives the call.
    unsafe {
        let _ = GetWindowRect(button, &mut r);
    }
    let at = POINT {
        x: r.right,
        y: r.bottom,
    };
    let mut s = app(|a| a.settings);
    s.love(choose_styles(hwnd, at, s.styles));
    store(s);
}

/// The lower right corner of a row.
fn below(hwnd: HWND, row: usize) -> POINT {
    let list = control(hwnd, ID_LIST);
    let mut r = RECT::default();
    panel::send(list, LB_GETITEMRECT, row, &raw mut r as isize);
    let mut at = POINT {
        x: r.right,
        y: r.bottom,
    };
    // SAFETY: `at` is a local that outlives the call.
    unsafe {
        let _ = ClientToScreen(list, &mut at);
    }
    at
}

/// A menu at `at`: a choice with its top right corner there and the current one marked, or, with
/// nothing to mark, one of actions beside the mouse.
pub fn menu(hwnd: HWND, at: POINT, names: &[&str], marks: Marks) -> Option<usize> {
    // SAFETY: the menu is destroyed before returning; the names outlive their calls.
    let picked = unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (i, name) in names.iter().enumerate() {
            let flags = match marks {
                Marks::Any(bits, _) if bits >> i & 1 == 1 => MF_STRING | MF_CHECKED,
                // With enough marked, the others wait until one is taken back.
                Marks::Any(bits, most) if bits.count_ones() as usize >= most => {
                    MF_STRING | MF_GRAYED
                }
                _ => MF_STRING,
            };
            // A single one would underline the next letter instead of showing.
            let name = HSTRING::from(name.replace('&', "&&"));
            let _ = AppendMenuW(menu, flags, i + 1, &name);
        }
        let last = names.len() as u32;
        let mut flags = TPM_RETURNCMD | TPM_NONOTIFY;
        if let Marks::One(current) = marks {
            let _ = CheckMenuRadioItem(menu, 1, last, current as u32 + 1, MF_BYCOMMAND.0);
        }
        if !matches!(marks, Marks::None) {
            flags |= TPM_RIGHTALIGN;
        }
        let picked = TrackPopupMenu(menu, flags, at.x, at.y, None, hwnd, None);
        let _ = DestroyMenu(menu);
        picked.0
    };
    (picked > 0).then(|| picked as usize - 1)
}

/// A click on the group's name above a card must not change the card's first row.
fn on_heading(list: HWND) -> bool {
    let row = panel::send(list, LB_GETCURSEL, 0, 0) as usize;
    let mut r = RECT::default();
    panel::send(list, LB_GETITEMRECT, row, &raw mut r as isize);
    let y = crate::last_mouse_y();
    rows()
        .get(row)
        .is_some_and(|s| y < r.top + panel::px(s.above))
}

/// Flips a switch, asks for a choice, or opens what the row points to.
fn activate(hwnd: HWND) {
    let row = panel::send(control(hwnd, ID_LIST), LB_GETCURSEL, 0, 0) as usize;
    if let Page::Guide { .. } = PAGE.get() {
        return;
    }
    if PAGE.get() == Page::About {
        if row == 0 {
            update::go_on(hwnd);
            fill(hwnd, 0);
        } else if row == 1 {
            // Another program can hold the clipboard; the row then still offers it.
            COPIED.set(share::copy_version().is_ok());
            fill(hwnd, 1);
        } else if row == 2 {
            show_page(hwnd, Page::Guide { once: false }, 0);
        } else if let Some((_, _, url)) = ABOUT.get(row - 3).filter(|r| !r.2.is_empty()) {
            open_web(url);
        }
        return;
    }
    let mut s = app(|a| a.settings);
    match row {
        0 => {
            set_start_with_windows(!starts_with_windows());
        }
        1 => s.autoplay = !s.autoplay,
        2 => s.popup = !s.popup,
        3 => s.updates = !s.updates,
        4 => match choose(hwnd, row, &THEMES.map(t), s.theme) {
            Some(picked) => s.theme = picked,
            None => return,
        },
        5 => match choose(hwnd, row, &languages(), s.language) {
            Some(picked) => s.language = picked,
            None => return,
        },
        6 | 7 => {
            let value = if row == 6 { &mut s.left } else { &mut s.right };
            let Some(picked) = choose(hwnd, row, &CLICKS.map(|c| t(c.0)), *value) else {
                return;
            };
            *value = picked;
            s.keep_panel_reachable(row == 7);
        }
        8 => match choose(hwnd, row, &lang::SECONDS.map(t), s.buffer) {
            Some(picked) => s.buffer = picked,
            None => return,
        },
        9 => s.even = !s.even,
        10 => match choose(hwnd, row, &services(), s.service_row()) {
            Some(picked) => {
                s.song_button = picked < MENU.len();
                s.service = MENU.get(picked).copied().unwrap_or(s.service);
            }
            None => return,
        },
        11 => {
            s.history = !s.history;
            if !s.history {
                account::set_history(false);
            }
        }
        12 => {
            let sure = t(if account::shares_history() {
                lang::SURE_CLEAR_ALL
            } else {
                lang::SURE_CLEAR_HERE
            });
            if menu(hwnd, below(hwnd, row), &[sure], Marks::Any(0, usize::MAX)).is_some() {
                account::clear_history();
                history::forget();
            }
            return;
        }
        13 => {
            s.suggest = !s.suggest;
            if !s.suggest {
                s.artists = false;
                s.smart_next = false;
                suggest::forget();
            }
        }
        14 => {
            s.artists = !s.artists;
            if s.artists {
                s.suggest = true;
            } else {
                suggest::forget_artists();
            }
        }
        15 => s.details = !s.details,
        16 => {
            s.flip_smart_next();
        }
        17 => match choose(hwnd, row, &PRIORITIES.map(t), s.priority) {
            Some(picked) => {
                s.priority = picked;
                if picked == taste::PREFERENCES && s.styles == 0 {
                    s.love(choose_styles(hwnd, below(hwnd, row + 1), 0));
                }
            }
            None => return,
        },
        18 => {
            s.love(choose_styles(hwnd, below(hwnd, row), s.styles));
        }
        19 => s.boost_favorites = !s.boost_favorites,
        20 => s.reduce_repeats = !s.reduce_repeats,
        21 if app(|a| !a.unwanted.is_empty()) => choose_unwanted(hwnd, below(hwnd, row)),
        _ if row == account_row() => return account::open(hwnd, below(hwnd, row)),
        _ if row == account_row() + 1 => s.remote = !s.remote,
        _ => {
            remote::find();
            return account_changed();
        }
    }
    s.apply();
    store(s);
    remote::refresh();
    if row == 9 {
        crate::even_out(app(|a| a.hwnd));
    }
    if row == 4 {
        panel::apply_theme(hwnd, Some(control(hwnd, ID_LIST)));
        panel::repaint_all(hwnd);
    }
    if row == 5 {
        crate::relabel();
        panel::repaint_all(hwnd);
    }
    fill(hwnd, row);
}

fn store(s: Settings) {
    app(|a| a.settings = s);
    // Losing a setting is harmless, so a failed write is ignored.
    let _ = fs::write(path(), s.text());
}

/// The button on the panel; whether Next goes to suggestions now.
pub fn flip_smart_next() -> bool {
    let mut s = app(|a| a.settings);
    s.flip_smart_next();
    store(s);
    s.smart_next
}

/// Asked for on the search page.
pub fn allow_suggestions() {
    let mut s = app(|a| a.settings);
    s.suggest = true;
    store(s);
}

extern "system" fn settings_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            match id {
                ID_OPEN
                    if [ID_BACK, ID_ABOUT, ID_QUIT]
                        .iter()
                        .any(|b| focus == control(hwnd, *b)) =>
                {
                    panel::send(focus, BM_CLICK, 0, 0);
                }
                ID_OPEN => activate(hwnd),
                // Arrow keys also change the selection; only a mouse click should act.
                ID_LIST if code == LBN_SELCHANGE && crate::last_message() == WM_LBUTTONUP => {
                    if !on_heading(control(hwnd, ID_LIST)) {
                        activate(hwnd)
                    }
                }
                ID_LIST if code == LBN_DBLCLK => activate(hwnd),
                ID_BACK if code == BN_CLICKED => match PAGE.get() {
                    Page::About => show_page(hwnd, Page::Settings, 0),
                    Page::Guide { once: false } => show_page(hwnd, Page::About, 2),
                    _ => panel::open(),
                },
                ID_ABOUT if code == BN_CLICKED => show_page(hwnd, Page::About, 0),
                ID_QUIT if code == BN_CLICKED => command(crate::CMD_QUIT),
                _ => {}
            }
        }
        update::WM_UPDATE => {
            name_about(hwnd);
            if PAGE.get() == Page::About {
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
            if let Some((words, chosen)) = ASKED.take() {
                open_search(if wp.0 == 1 { YOUTUBE } else { chosen }, &words);
            }
        }
        WM_MEASUREITEM => {
            // SAFETY: WM_MEASUREITEM always carries a valid MEASUREITEMSTRUCT.
            let item = unsafe { &mut *(lp.0 as *mut MEASUREITEMSTRUCT) };
            let rows = rows();
            let row = rows.get(item.itemID as usize);
            item.itemHeight = panel::px(row.map_or(0, |r| r.above) + ROW) as u32;
            if let Some(Value::Words(words)) = row.map(|r| &r.value) {
                item.itemHeight += panel::words_height(hwnd, words) as u32;
            }
        }
        // SAFETY: WM_DRAWITEM always carries a valid DRAWITEMSTRUCT.
        WM_DRAWITEM => match unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) } {
            item if item.CtlID as usize == ID_LIST => {
                panel::draw_setting(item, rows().get(item.itemID as usize))
            }
            item => {
                // A newer version lights the button up.
                let (glyph, look) = match item.CtlID as usize {
                    ID_ABOUT if update::available().is_some() => ("\u{E946}", panel::Look::Accent),
                    ID_ABOUT => ("\u{E946}", panel::Look::Plain),
                    ID_QUIT => ("\u{E7E8}", panel::Look::Plain),
                    _ => ("\u{E72B}", panel::Look::Plain),
                };
                panel::draw_button(item, glyph, false, look)
            }
        },
        WM_PAINT => panel::paint(hwnd, |dc| {
            let title = t(match PAGE.get() {
                Page::Settings => lang::SETTINGS,
                Page::About => lang::ABOUT,
                Page::Guide { .. } => lang::GUIDE,
            });
            panel::draw_title(dc, title, [52, 8, 232, 44]);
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
                w!(""),
                ID_LIST,
                panel::ROWS,
                [12, 48, 308, 478],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_BACK,
                panel::BUTTON,
                [12, 8, 44, 44],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_ABOUT,
                panel::BUTTON,
                [240, 8, 272, 40],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_QUIT,
                panel::BUTTON,
                [276, 8, 308, 40],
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
            even: false,
            service: 6,
            song_button: false,
            autoplay: true,
            popup: false,
            updates: false,
            suggest: true,
            artists: true,
            history: false,
            smart_next: true,
            priority: 2,
            styles: 5,
            boost_favorites: false,
            reduce_repeats: false,
            remote: true,
            theme: 3,
            language: 1,
            guide: 7,
            details: false,
        };
        assert_eq!(Settings::parse(&s.text()), s);
        let old = Settings::parse("song_search=7");
        assert_eq!((old.song_button, old.service), (false, 0));
        let bad = Settings::parse("left_click=99\nbuffer=-1\nsong_search=x\nyok\n=\n");
        assert_eq!(bad, Settings::default());
        // Never both clicks without the panel.
        assert_eq!(
            Settings::parse("left_click=1\nright_click=2").click(true),
            CMD_PANEL
        );
    }
}
