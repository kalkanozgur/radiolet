//! What was heard: songs and their stations, kept on this computer, and the page that lists them.
use crate::{app, control, lang, panel, settings, stations};
use std::{cell::RefCell, fs};
use windows::{
    Win32::{
        Foundation::*,
        System::SystemInformation::GetLocalTime,
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};

const ID_OPEN: usize = 1; // IDOK, so Enter triggers it
const ID_BACK: usize = 2; // IDCANCEL, so Esc triggers it
const ID_CLEAR: usize = 61;
pub const ID_LIST: usize = 60;
pub const ID_STATUS: usize = 62;
const KEPT: usize = 200;

#[derive(Debug, PartialEq)]
struct Heard {
    /// Local time, "2026-12-25 15:04".
    when: String,
    station: String,
    song: String,
    /// Genre and year, once they are known.
    facts: String,
}

fn path() -> std::path::PathBuf {
    stations::dir().join("history.txt")
}

fn parse(text: &str) -> Vec<Heard> {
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

/// The oldest first, one line each; a song heard again right away is not written twice.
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
    all.push(Heard {
        when: when.into(),
        station,
        song,
        facts: String::new(),
    });
    let skip = all.len().saturating_sub(KEPT);
    Some(written(&all[skip..]))
}

fn written(all: &[Heard]) -> String {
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

pub fn describe(song: &str, facts: &str) {
    let old = fs::read_to_string(path()).unwrap_or_default();
    // The history keeps the song with its control characters turned into spaces.
    let song = song.replace(char::is_control, " ");
    if let Some(text) = described(&old, &song, facts) {
        let _ = fs::write(path(), text);
    }
}

pub fn add(station: &str, song: &str) {
    // SAFETY: only returns the time.
    let t = unsafe { GetLocalTime() };
    let when = format!(
        "{}-{:02}-{:02} {:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute
    );
    let old = fs::read_to_string(path()).unwrap_or_default();
    if let Some(text) = added(&old, &when, station, song) {
        // A lost line does no harm, so a failed write is ignored.
        let _ = fs::write(path(), text);
    }
}

pub fn forget() {
    let _ = fs::remove_file(path());
}

fn newest_first() -> Vec<Heard> {
    let mut all = parse(&fs::read_to_string(path()).unwrap_or_default());
    all.reverse();
    all
}

thread_local! {
    /// The rows of the page as it was filled: a song that starts meanwhile must not shift them.
    static SHOWN: RefCell<Vec<Heard>> = const { RefCell::new(Vec::new()) };
}

fn fill(hwnd: HWND) {
    let all = newest_first();
    let status = if !app(|a| a.settings.history) {
        lang::HISTORY_OFF
    } else if all.is_empty() {
        lang::NO_SONGS
    } else {
        lang::CLICK_TO_SEARCH
    };
    panel::set_text(control(hwnd, ID_STATUS), lang::t(status));
    let labels: Vec<_> = all
        .iter()
        .map(|h| HSTRING::from(format!("{}, {}, {}", h.song, h.station, h.when)))
        .collect();
    SHOWN.set(all);
    panel::set_rows(control(hwnd, ID_LIST), &labels);
}

pub fn open() {
    let (owner, panel, hwnd) = app(|a| (a.hwnd, a.panel, a.history));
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
    ] {
        panel::set_text(control(hwnd, id), lang::t(text));
    }
}

/// Looks the chosen song up, as the button on the panel does for the one playing.
fn look_up(hwnd: HWND) {
    let row = panel::send(control(hwnd, ID_LIST), LB_GETCURSEL, 0, 0);
    let song = SHOWN.with_borrow(|all| all.get(row as usize).map(|h| h.song.clone()));
    if let Some(song) = song {
        settings::search_for(song);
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
                    logo: None,
                    result: Some((
                        [&h.station, &h.facts, h.when.get(5..).unwrap_or("")]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join(" \u{b7} "),
                        panel::Mark::Find,
                    )),
                    faded: false,
                })
            });
            panel::draw_row(item, row, item.itemState.0 & ODS_SELECTED.0 != 0);
        }
        ID_CLEAR => panel::draw_button(item, "\u{E74D}", false, panel::Look::Plain),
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
                ID_OPEN if focus == control(hwnd, ID_LIST) => look_up(hwnd),
                ID_OPEN => {
                    panel::send(focus, BM_CLICK, 0, 0);
                }
                // Arrow keys also change the selection; only a mouse click should act.
                ID_LIST if code == LBN_SELCHANGE && crate::last_message() == WM_LBUTTONUP => {
                    look_up(hwnd)
                }
                ID_CLEAR if code == BN_CLICKED => {
                    forget();
                    fill(hwnd);
                }
                ID_BACK if code == BN_CLICKED => panel::open(),
                _ => {}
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
                [14, 50, 308, 72],
            ),
            (
                w!("LISTBOX"),
                w!(""),
                ID_LIST,
                panel::LIST,
                [12, 76, 308, 472],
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
        let mut full = String::new();
        for i in 0..KEPT + 5 {
            full = added(&full, "d", "S", &i.to_string()).unwrap();
        }
        let all = parse(&full);
        assert_eq!((all.len(), all[0].song.as_str()), (KEPT, "5"));
    }
}
