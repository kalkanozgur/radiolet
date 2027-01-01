//! What was heard: songs and their stations, kept on this computer, and the page that lists them.
use crate::{
    account, app, control, lang, lists, lock, panel, played, post, settings, share, stations,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Mutex,
    thread,
};
use windows::{
    Win32::{
        Foundation::*,
        Globalization::{NormalizationC, NormalizeString},
        Graphics::Gdi::ScreenToClient,
        System::SystemInformation::GetLocalTime,
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};

const ID_OPEN: usize = 1; // IDOK, so Enter triggers it
const ID_BACK: usize = 2; // IDCANCEL, so Esc triggers it
const ID_CLEAR: usize = 61;
const ID_ALL: usize = 63;
const ID_LIKED: usize = 64;
const ID_SPOTIFY: usize = 65;
const ID_ON_AIR: usize = 66;
const TABS: [usize; 3] = [ID_ALL, ID_LIKED, ID_ON_AIR];
/// A station answered what it played.
const WM_PLAYED: u32 = WM_APP + 7;
pub const ID_LIST: usize = 60;
pub const ID_STATUS: usize = 62;
const KEPT: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// Local time, "2026-12-25 15:04".
    pub when: String,
    pub station: String,
    pub song: String,
    /// Genre and year, once they are known.
    pub facts: String,
}

pub fn path() -> std::path::PathBuf {
    stations::dir().join("history.txt")
}

pub fn parse(text: &str) -> Vec<Heard> {
    let line = |line: &str| {
        let mut parts = line.splitn(4, '\t');
        Some(Heard {
            when: parts.next()?.into(),
            station: parts.next()?.into(),
            song: parts.next()?.into(),
            facts: parts.next().unwrap_or_default().into(),
        })
    };
    text.lines().filter_map(line).collect()
}

/// Letters that came as a base and a mark become one character (NFC).
fn composed(text: &str) -> String {
    if text.is_ascii() {
        return text.into();
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    // Composing never makes it more than three times as long.
    let mut to = vec![0; wide.len() * 3];
    // SAFETY: both slices outlive the call, which knows their lengths.
    let len = unsafe { NormalizeString(NormalizationC, &wide, Some(&mut to)) };
    if len > 0 {
        String::from_utf16_lossy(&to[..len as usize])
    } else {
        text.into()
    }
}

/// What makes two titles the same song: stations differ in capitals and spaces.
pub fn same_as(song: &str) -> String {
    // In lower case the Turkish capital would become two characters.
    let song = composed(song).replace('İ', "i");
    let words: Vec<_> = song.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// The oldest first, one line each; a song heard again moves to the end and keeps its facts.
fn added(text: &str, when: &str, station: &str, song: &str) -> Option<String> {
    let clean = |s: &str| s.replace(char::is_control, " ");
    let (station, song) = (clean(station), clean(song));
    let mut all = parse(text);
    if all
        .last()
        .is_some_and(|h| h.song == song && h.station == station)
    {
        return None;
    }
    let key = same_as(&song);
    let before = all.iter().rev().find(|h| same_as(&h.song) == key);
    let facts = before.map(|h| h.facts.clone()).unwrap_or_default();
    all.push(Heard {
        when: when.into(),
        station,
        song,
        facts,
    });
    // Copies written by older versions go too.
    let mut seen = HashSet::new();
    all.reverse();
    all.retain(|h| seen.insert(same_as(&h.song)));
    all.reverse();
    let skip = all.len().saturating_sub(KEPT);
    Some(written(&all[skip..]))
}

pub fn written(all: &[Heard]) -> String {
    let line = |h: &Heard| match h.facts.as_str() {
        "" => format!("{}\t{}\t{}\n", h.when, h.station, h.song),
        facts => format!("{}\t{}\t{}\t{facts}\n", h.when, h.station, h.song),
    };
    all.iter().map(line).collect()
}

/// Adds genre and year to the last time the song was heard.
fn described(text: &str, song: &str, facts: &str) -> Option<String> {
    let mut all = parse(text);
    let heard = all.iter_mut().rev().find(|h| h.song == song)?;
    heard.facts = facts.replace(char::is_control, " ");
    Some(written(&all))
}

/// Genre and year of a song in the history, if they were found.
pub fn facts_of(song: &str) -> String {
    let (key, all) = (same_as(song), songs());
    let known = all.into_iter().rev().find(|h| same_as(&h.song) == key);
    known.map(|h| h.facts).unwrap_or_default()
}

pub fn describe(song: &str, facts: &str) {
    let old = fs::read_to_string(path()).unwrap_or_default();
    // The history keeps the song with its control characters turned into spaces.
    let song = song.replace(char::is_control, " ");
    if let Some(text) = described(&old, &song, facts) {
        let _ = stations::replace(&path(), &text);
        account::changed();
    }
}

fn now() -> String {
    // SAFETY: only returns the time.
    let t = unsafe { GetLocalTime() };
    format!(
        "{}-{:02}-{:02} {:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute
    )
}

pub fn add(station: &str, song: &str) {
    let when = now();
    let old = fs::read_to_string(path()).unwrap_or_default();
    if let Some(text) = added(&old, &when, station, song) {
        // A lost line does no harm, so a failed write is ignored.
        let _ = stations::replace(&path(), &text);
        account::changed();
    }
}

pub fn forget() {
    let _ = fs::remove_file(path());
    if let Some(songs) = kept_songs() {
        prune_covers(&covers(), &songs);
    }
}

fn covers() -> std::path::PathBuf {
    stations::dir().join("covers")
}

/// Where the cover of a song in the history or the favorites lies, if one was found for it.
fn cover_in(dir: &std::path::Path, song: &str) -> std::path::PathBuf {
    let mut hash = DefaultHasher::new();
    song.replace(char::is_control, " ").hash(&mut hash);
    dir.join(format!("{:016x}", hash.finish()))
}

pub fn cover_of(song: &str) -> std::path::PathBuf {
    cover_in(&covers(), song)
}

/// None when the lists cannot be read, so that their covers stay.
fn kept_songs() -> Option<Vec<String>> {
    let all = read(path()).into_iter().chain(read(liked_path()));
    let lists = lists::songs().ok()?;
    Some(all.map(|h| h.song).chain(lists).collect())
}

/// Removes the pictures of songs that are in no list any more.
fn prune_covers(dir: &std::path::Path, songs: &[String]) {
    let wanted: HashSet<_> = songs.iter().map(|s| cover_in(dir, s)).collect();
    let Ok(files) = fs::read_dir(dir) else { return };
    for file in files.flatten().filter(|f| !wanted.contains(&f.path())) {
        let _ = fs::remove_file(file.path());
    }
}

/// Keeps the song's cover for its row on this page.
pub fn keep_cover(song: &str, picture: &[u8]) {
    let dir = covers();
    let _ = fs::create_dir_all(&dir);
    if let Some(songs) = kept_songs() {
        prune_covers(&dir, &songs);
    }
    // Without it the row shows the station's letter.
    let _ = fs::write(cover_in(&dir, song), picture);
}

fn read(file: std::path::PathBuf) -> Vec<Heard> {
    parse(&fs::read_to_string(file).unwrap_or_default())
}

/// Favorites are kept apart, so they outlive the history's limit and its switch.
pub fn liked_path() -> std::path::PathBuf {
    stations::dir().join("favorites.txt")
}

pub fn songs() -> Vec<Heard> {
    read(path())
}

pub fn favorites() -> Vec<Heard> {
    read(liked_path())
}

/// The favorites with the song added, or taken out; a song is in them once.
fn toggled(mut all: Vec<Heard>, entry: Heard) -> Vec<Heard> {
    let before = all.len();
    let key = same_as(&entry.song);
    all.retain(|h| same_as(&h.song) != key);
    if all.len() == before {
        all.push(entry);
    }
    all
}

fn toggle(entry: Heard) {
    let all = toggled(read(liked_path()), entry);
    // A lost favorite can be added again, so a failed write is ignored.
    let _ = stations::replace(&liked_path(), &written(&all));
    account::changed();
}

pub fn entry(station: &str, song: &str) -> Heard {
    let clean = |s: &str| s.replace(char::is_control, " ");
    let song = clean(song);
    let known = songs().into_iter().rfind(|h| h.song == song);
    Heard {
        when: now(),
        station: clean(station),
        song,
        facts: known.map(|h| h.facts).unwrap_or_default(),
    }
}

pub fn is_liked(song: &str) -> bool {
    let key = same_as(&song.replace(char::is_control, " "));
    read(liked_path()).iter().any(|h| same_as(&h.song) == key)
}

/// The heart on the card: adds, or takes out again.
pub fn toggle_like(station: &str, song: &str) {
    toggle(entry(station, song));
}

/// From the notification: adds, never takes out.
pub fn like(station: &str, song: &str) {
    if !is_liked(song) {
        toggle_like(station, song);
    }
}

/// The answer of a station and the question it is for.
static ANSWER: Mutex<Option<(u32, Option<Vec<Heard>>)>> = Mutex::new(None);

thread_local! {
    /// What the station played, and the line above it.
    static ON_AIR: RefCell<(Vec<Heard>, String)> = const { RefCell::new((Vec::new(), String::new())) };
    /// The last question to a station.
    static ASKED: Cell<u32> = const { Cell::new(0) };
    /// The rows of the page as it was filled: a song that starts meanwhile must not shift them.
    static SHOWN: RefCell<Vec<Heard>> = const { RefCell::new(Vec::new()) };
    /// The songs of the favorites, for the mark on each row.
    static LIKED: RefCell<HashSet<String>> = RefCell::default();
    /// The chosen tab: everything heard, the favorites or what the station played.
    static TAB: Cell<usize> = const { Cell::new(ID_ALL) };
    /// The list on the tab of the favorites, by its id; empty for the favorites themselves.
    static LIST: RefCell<String> = const { RefCell::new(String::new()) };
}

fn station() -> Option<stations::Station> {
    app(|a| a.current.as_ref().or(a.stations.first()).cloned())
}

/// What was heard of the station on this computer, the newest first.
fn heard_here(line: String) {
    let name = station().map_or_else(String::new, |s| s.name.replace(char::is_control, " "));
    let mut all = songs();
    all.retain(|h| h.station == name);
    all.reverse();
    ON_AIR.set((all, line));
}

/// Asks the station for its list, only when that tab is opened.
fn ask_station(hwnd: HWND) {
    let id = ASKED.get() + 1;
    ASKED.set(id);
    let name = station().map_or_else(String::new, |s| s.name);
    let Some(source) = station().and_then(|s| played::source(&s.url)) else {
        return heard_here(lang::with(lang::HEARD_HERE, &name));
    };
    ON_AIR.set((Vec::new(), lang::t(lang::SEARCHING).into()));
    let hwnd = hwnd.0 as isize;
    thread::spawn(move || {
        let found = played::ask(&source, &name).ok();
        // A late answer must not replace that of a newer question.
        let mut answer = lock(&ANSWER);
        if answer.as_ref().is_none_or(|(of, _)| *of < id) {
            *answer = Some((id, found));
            post(hwnd, WM_PLAYED, id);
        }
    });
}

fn answered(hwnd: HWND, id: u32) {
    let answer = lock(&ANSWER).take_if(|(of, _)| *of == id);
    let Some((_, found)) = answer.filter(|_| id == ASKED.get()) else {
        return;
    };
    match found {
        Some(all) => {
            let name = all.first().map_or("", |h| &h.station);
            let line = lang::with(lang::PLAYED_BY, name);
            ON_AIR.set((all, line));
        }
        None => heard_here(lang::t(lang::NO_STATION_LIST).into()),
    }
    if TAB.get() == ID_ON_AIR {
        fill(hwnd);
    }
}

fn fill(hwnd: HWND) {
    let (favorites, on_air) = (TAB.get() == ID_LIKED, TAB.get() == ID_ON_AIR);
    let liked = read(liked_path());
    LIKED.set(liked.iter().map(|h| same_as(&h.song)).collect());
    let list = LIST.with_borrow(|id| lists::load().into_iter().find(|l| l.id == *id));
    let name = list.as_ref().map_or(lang::t(lang::FAVORITES), |l| &l.name);
    let short: String = name.chars().take(9).collect();
    let rest = if short.len() < name.len() { "…" } else { "" };
    panel::set_text(control(hwnd, ID_LIKED), &format!("{short}{rest} ▾"));
    let chosen = list.is_some();
    let mut all = match list {
        _ if !favorites => read(path()),
        Some(list) => list.songs,
        None => liked,
    };
    all.reverse();
    let line = on_air.then(|| {
        let (played, line) = ON_AIR.with_borrow(Clone::clone);
        all = played;
        line
    });
    let exportable = favorites && !all.is_empty();
    let status = if !favorites && !app(|a| a.settings.history) {
        lang::HISTORY_OFF
    } else if all.is_empty() && favorites && chosen {
        lang::EMPTY_LIST
    } else if all.is_empty() && favorites {
        lang::NO_FAVORITES
    } else if all.is_empty() {
        lang::NO_SONGS
    } else {
        lang::CLICK_TO_SEARCH
    };
    let status = line.unwrap_or_else(|| lang::t(status).into());
    panel::set_text(control(hwnd, ID_STATUS), &status);
    let labels: Vec<_> = all
        .iter()
        .map(|h| HSTRING::from(format!("{}, {}, {}", h.song, h.station, h.when)))
        .collect();
    SHOWN.set(all);
    panel::set_rows(control(hwnd, ID_LIST), &labels);
    // Clearing the history leaves the favorites alone.
    for (id, on) in [(ID_CLEAR, !favorites && !on_air), (ID_SPOTIFY, exportable)] {
        // SAFETY: shows or hides our own button.
        let _ = unsafe { ShowWindow(control(hwnd, id), if on { SW_SHOWNA } else { SW_HIDE }) };
    }
    for tab in TABS {
        panel::repaint(control(hwnd, tab), None);
    }
}

/// The lists came anew from the user's other devices.
pub fn changed_elsewhere() {
    let hwnd = app(|a| a.history);
    // SAFETY: plain query.
    if unsafe { IsWindowVisible(hwnd) }.as_bool() {
        fill(hwnd);
    }
}

pub fn open() {
    let (owner, panel, hwnd) = app(|a| (a.hwnd, a.panel, a.history));
    if TAB.get() == ID_ON_AIR {
        ask_station(hwnd);
    }
    fill(hwnd);
    let list = control(hwnd, ID_LIST);
    panel::show(owner, hwnd, list, list);
    panel::hide(panel);
}

pub fn relabel(hwnd: HWND) {
    for (id, text) in [
        (ID_BACK, lang::BACK),
        (ID_CLEAR, lang::CLEAR),
        (ID_LIST, lang::HISTORY),
        (ID_ALL, lang::ALL_SONGS),
        (ID_ON_AIR, lang::ON_AIR),
        (ID_SPOTIFY, lang::TO_SPOTIFY),
    ] {
        panel::set_text(control(hwnd, id), lang::t(text));
    }
}

/// Looks the chosen song up, as the button on the panel does for the one playing.
fn look_up(hwnd: HWND) {
    if let Some(heard) = selected(hwnd) {
        settings::search_for(heard.song);
    }
}

fn selected(hwnd: HWND) -> Option<Heard> {
    let row = panel::send(control(hwnd, ID_LIST), LB_GETCURSEL, 0, 0);
    SHOWN.with_borrow(|all| all.get(row as usize).cloned())
}

/// Adds or takes out the chosen song, keeping the list where it is scrolled.
fn favorite(hwnd: HWND) {
    let Some(heard) = selected(hwnd) else { return };
    let list = control(hwnd, ID_LIST);
    let top = panel::send(list, LB_GETTOPINDEX, 0, 0);
    toggle(heard);
    fill(hwnd);
    panel::send(list, LB_SETTOPINDEX, top as usize, 0);
}

/// Shows the favorites or one of the other lists on their tab.
fn show_list(id: &str) {
    LIST.set(id.into());
    fill(app(|a| a.history));
}

/// The lists, under their tab.
fn pick_list(hwnd: HWND) {
    let mut r = RECT::default();
    // SAFETY: `r` is a local that outlives the call.
    unsafe {
        let _ = GetWindowRect(control(hwnd, ID_LIKED), &mut r);
    }
    let at = POINT {
        x: r.right,
        y: r.bottom,
    };
    let now = LIST.with_borrow(Clone::clone);
    lists::pick(hwnd, at, &now, open, show_list);
}

/// A click: the heart at the right end of the row, or anywhere else on it.
fn clicked(hwnd: HWND) {
    let list = control(hwnd, ID_LIST);
    let (mut at, mut area) = (POINT::default(), RECT::default());
    // SAFETY: the pointers are to locals that outlive each call.
    unsafe {
        let _ = GetCursorPos(&mut at);
        let _ = ScreenToClient(list, &mut at);
        let _ = GetClientRect(list, &mut area);
    }
    if at.x >= area.right - panel::px(35) {
        favorite(hwnd);
    } else {
        look_up(hwnd);
    }
}

fn draw_item(item: &DRAWITEMSTRUCT) {
    match item.CtlID as usize {
        ID_LIST => {
            let row = SHOWN.with_borrow(|all| {
                all.get(item.itemID as usize).map(|h| panel::Row {
                    name: h.song.clone(),
                    badge: h.station.chars().take(1).collect(),
                    current: false,
                    // The day without the year, then the time.
                    result: Some((
                        [&h.station, &h.facts, h.when.get(5..).unwrap_or("")]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join(" \u{b7} "),
                        panel::Mark::Song(LIKED.with_borrow(|l| l.contains(&same_as(&h.song)))),
                    )),
                    faded: false,
                    sings: false,
                    cover: Some(cover_of(&h.song)),
                })
            });
            panel::draw_row(item, row, item.itemState.0 & ODS_SELECTED.0 != 0);
        }
        ID_CLEAR => panel::draw_button(item, "\u{E74D}", false, panel::Look::Plain),
        ID_ALL | ID_LIKED | ID_ON_AIR => {
            let on = TAB.get() == item.CtlID as usize;
            panel::draw_button(item, "", true, panel::Look::Choice(on));
        }
        ID_SPOTIFY => panel::draw_button(item, "\u{E8A7}", true, panel::Look::Pill),
        _ => panel::draw_button(item, "\u{E72B}", false, panel::Look::Plain),
    }
}

extern "system" fn history_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            match id {
                // Ctrl+Enter is the heart, for the keyboard.
                // SAFETY: plain query of the key's state.
                ID_OPEN
                    if focus == control(hwnd, ID_LIST)
                        && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 =>
                {
                    favorite(hwnd)
                }
                ID_OPEN if focus == control(hwnd, ID_LIST) => look_up(hwnd),
                ID_LIKED if code == BN_CLICKED && TAB.get() == ID_LIKED => pick_list(hwnd),
                ID_ALL | ID_LIKED | ID_ON_AIR if code == BN_CLICKED => {
                    TAB.set(id);
                    if id == ID_ON_AIR {
                        ask_station(hwnd);
                    }
                    fill(hwnd);
                }
                ID_OPEN => {
                    panel::send(focus, BM_CLICK, 0, 0);
                }
                // Arrow keys also change the selection; only a mouse click should act.
                ID_LIST if code == LBN_SELCHANGE && crate::last_message() == WM_LBUTTONUP => {
                    clicked(hwnd)
                }
                ID_CLEAR if code == BN_CLICKED => {
                    account::clear_history();
                    forget();
                    fill(hwnd);
                }
                ID_SPOTIFY if code == BN_CLICKED => {
                    let link = SHOWN.with_borrow(|all| {
                        share::favorites_link(all.iter().map(|h| h.song.as_str()))
                    });
                    settings::open_web(&link);
                }
                ID_BACK if code == BN_CLICKED => panel::open(),
                _ => {}
            }
        }
        WM_PLAYED => answered(hwnd, wp.0 as u32),
        WM_CONTEXTMENU if HWND(wp.0 as _) == control(hwnd, ID_LIST) => {
            if let Some((row, at)) = panel::menu_row(control(hwnd, ID_LIST), lp)
                && let Some(heard) = SHOWN.with_borrow(|all| all.get(row).cloned())
            {
                let more = [lang::t(lang::ADD_TO_LIST)];
                let (song, station) = (&heard.song, &heard.station);
                if share::offer(hwnd, at, share::Kind::Song, song, station, &more).is_some() {
                    let list = control(hwnd, ID_LIST);
                    let top = panel::send(list, LB_GETTOPINDEX, 0, 0);
                    lists::offer(hwnd, at, open, heard);
                    fill(hwnd);
                    panel::send(list, LB_SETTOPINDEX, top as usize, 0);
                }
            }
        }
        // SAFETY: WM_DRAWITEM always carries a valid DRAWITEMSTRUCT.
        WM_DRAWITEM => draw_item(unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) }),
        WM_PAINT => panel::paint(hwnd, |dc| {
            panel::draw_title(dc, lang::t(lang::HISTORY_TITLE), [52, 8, 260, 44]);
        }),
        _ => return panel::flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    let hwnd = panel::create_flyout(
        instance,
        w!("RadioletHistory"),
        w!("Radiolet"),
        history_proc,
        &[
            (
                w!("STATIC"),
                w!(""),
                ID_STATUS,
                panel::LABEL,
                [14, 82, 308, 102],
            ),
            (
                w!("LISTBOX"),
                w!(""),
                ID_LIST,
                panel::LIST,
                [12, 106, 308, 472],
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
                ID_CLEAR,
                panel::BUTTON,
                [276, 8, 308, 40],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_ALL,
                panel::BUTTON,
                [12, 50, 106, 78],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_LIKED,
                panel::BUTTON,
                [110, 50, 206, 78],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_ON_AIR,
                panel::BUTTON,
                [210, 50, 308, 78],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_SPOTIFY,
                panel::BUTTON,
                [150, 8, 308, 40],
            ),
        ],
    )?;
    panel::send(
        control(hwnd, ID_LIST),
        LB_SETITEMHEIGHT,
        0,
        panel::px(44) as isize,
    );
    Ok(hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_favorite_is_in_once_and_the_plus_takes_it_out_again() {
        let song = |name: &str| parse(&format!("d\tS\t{name}")).remove(0);
        let one = toggled(Vec::new(), song("One"));
        let two = toggled(one, song("Two"));
        assert_eq!(toggled(two, song("One")), vec![song("Two")]);
    }

    /// The same file tests the Android and the web app.
    #[test]
    fn same_song_as_the_shared_cases_say() {
        let cases = include_str!("../../testdata/same-song.txt").lines();
        let cases: Vec<_> = cases.filter_map(|l| l.split_once('\t')).collect();
        for (song, same) in &cases {
            assert_eq!(same_as(song), *same);
        }
        assert_eq!(cases.len(), 10);
    }

    #[test]
    fn only_covers_of_listed_songs_stay() {
        let dir = std::env::temp_dir().join("radiolet-test-covers");
        fs::create_dir_all(&dir).unwrap();
        for song in ["One", "Two"] {
            fs::write(cover_in(&dir, song), "x").unwrap();
        }
        prune_covers(&dir, &["Two".to_string()]);
        assert!(!cover_in(&dir, "One").exists() && cover_in(&dir, "Two").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn songs_are_kept_once_in_order_and_not_forever() {
        let text = added("", "a", "S", "One").unwrap();
        assert_eq!(added(&text, "b", "S", "One"), None);
        let text = added(&text, "c", "S", "Two\tand\nmore").unwrap();
        assert_eq!(parse(&text)[1].song, "Two and more");
        let told = described(&text, "One", "Pop").unwrap();
        assert_eq!(
            (
                parse(&told)[0].facts.as_str(),
                parse(&told)[1].facts.as_str()
            ),
            ("Pop", "")
        );
        // Another station played in between: only the new copy stays, with what was known.
        let again = parse(&added(&told, "e", "T", "ONE ").unwrap());
        let songs: Vec<_> = again.iter().map(|h| h.song.as_str()).collect();
        assert_eq!(songs, ["Two and more", "ONE "]);
        assert_eq!(
            (again[1].station.as_str(), again[1].facts.as_str()),
            ("T", "Pop")
        );
        let copies = "a\tS\tOld\nb\tS\tMid\nc\tS\tOld\n";
        assert_eq!(parse(&added(copies, "d", "S", "New").unwrap()).len(), 3);
        let mut full = String::new();
        for i in 0..KEPT + 5 {
            full = added(&full, "d", "S", &i.to_string()).unwrap();
        }
        let all = parse(&full);
        assert_eq!((all.len(), all[0].song.as_str()), (KEPT, "5"));
    }
}
