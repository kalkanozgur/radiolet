//! Station list editor, drawn like the panel and opened in the same place.
use crate::{app, control, lang, panel, stations, stations::Change, stations::Station};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::*,
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};

const ID_SAVE: usize = 1; // IDOK, so Enter triggers it
const ID_BACK: usize = 2; // IDCANCEL, so Esc triggers it
const ID_NAME: usize = 40;
const ID_URL: usize = 41;
const ID_UP: usize = 42;
const ID_DOWN: usize = 43;
const ID_DELETE: usize = 44;
const ID_NEW: usize = 45;
pub const ID_STATUS: usize = 46;
pub const ID_LIST: usize = 47;

const NAME_CARD: [i32; 4] = [12, 328, 308, 360];
const URL_CARD: [i32; 4] = [12, 382, 308, 414];

thread_local! {
    /// The station in the form; none while a new one is being typed.
    static EDITING: RefCell<Option<Station>> = const { RefCell::new(None) };
}

pub fn open() {
    let (owner, panel, edit) = app(|a| (a.hwnd, a.panel, a.edit));
    let typed = [ID_NAME, ID_URL].map(|id| panel::window_text(control(edit, id)));
    if EDITING.with_borrow(Option::is_none) && typed.iter().all(String::is_empty) {
        // A station that only plays from the search is not in the list and cannot be edited.
        let first = app(|a| {
            let listed = a
                .current
                .clone()
                .filter(|c| a.stations.iter().any(|s| s.url == c.url));
            listed.or_else(|| a.stations.first().cloned())
        });
        select(edit, first);
    } else {
        // Closed halfway, for example to copy an address: keep what was typed.
        fill_list(edit);
    }
    let list = control(edit, ID_LIST);
    panel::show(owner, edit, list, list);
    panel::hide(panel);
}

/// The form ready for a new station's address.
pub fn open_new() {
    open();
    panel::send(app(|a| a.edit), WM_COMMAND, ID_NEW, 0);
}

fn set_status(hwnd: HWND, text: &str) {
    panel::set_text(control(hwnd, ID_STATUS), text);
}

pub fn fill_list(hwnd: HWND) {
    let list = control(hwnd, ID_LIST);
    panel::set_rows(list, &panel::reload_names());
    let editing = EDITING.with_borrow(Clone::clone);
    let row = app(|a| a.stations.iter().position(|s| Some(s) == editing.as_ref()));
    panel::send(list, LB_SETCURSEL, row.unwrap_or(usize::MAX), 0);
}

/// Puts a station in the form and marks its row; none empties the form for a new one.
fn select(hwnd: HWND, station: Option<Station>) {
    let (name, url) = station
        .as_ref()
        .map_or(("", ""), |s| (s.name.as_str(), s.url.as_str()));
    panel::set_text(control(hwnd, ID_NAME), name);
    panel::set_text(control(hwnd, ID_URL), url);
    EDITING.set(station);
    fill_list(hwnd);
    enable_save(hwnd);
}

/// "Save" looks and is off while the form says what the list already does.
fn enable_save(hwnd: HWND) {
    let [name, url] = [ID_NAME, ID_URL].map(|id| panel::window_text(control(hwnd, id)));
    let changed = EDITING.with_borrow(|old| match old {
        Some(s) => (&s.name, &s.url) != (&name, &url),
        None => !name.is_empty() || !url.is_empty(),
    });
    // SAFETY: enables or disables our own control.
    unsafe {
        let _ = EnableWindow(control(hwnd, ID_SAVE), changed);
    }
}

fn change(hwnd: HWND, change: Change) -> bool {
    let Some(station) = EDITING.with_borrow(Clone::clone) else {
        set_status(hwnd, lang::t(lang::SELECT_FIRST));
        return false;
    };
    match stations::edit(&station, change) {
        Ok(()) => {
            set_status(hwnd, "");
            true
        }
        Err(e) => {
            fill_list(hwnd);
            set_status(hwnd, &lang::with(lang::FAILED, &e.to_string()));
            false
        }
    }
}

fn save(hwnd: HWND) {
    let [name, url] = [ID_NAME, ID_URL].map(|id| panel::window_text(control(hwnd, id)));
    let Some(new) = Station::from_input(&name, &url) else {
        return set_status(hwnd, lang::t(lang::NEED_BOTH));
    };
    let old = EDITING.with_borrow(Clone::clone);
    let taken = |s: &Station| s.url == new.url && Some(s) != old.as_ref();
    if stations::load().is_ok_and(|list| list.iter().any(taken)) {
        return set_status(hwnd, lang::t(lang::TAKEN));
    }
    let Some(old) = old else {
        return match stations::add(&new, "") {
            Ok(()) => {
                select(hwnd, Some(new));
                set_status(hwnd, lang::t(lang::ADDED));
            }
            Err(e) => set_status(hwnd, &lang::with(lang::FAILED, &e.to_string())),
        };
    };
    if change(hwnd, Change::Replace(&new)) {
        app(|a| {
            if a.is_current(&old) {
                a.current = Some(new.clone());
            }
            if let Some(volume) = a.volumes.remove(&old.url) {
                a.volumes.insert(new.url.clone(), volume);
            }
            if let Some(info) = a.info.remove(&old.url) {
                a.info.insert(new.url.clone(), info);
                stations::save_info(&a.info);
            }
            a.save();
        });
        select(hwnd, Some(new));
        set_status(hwnd, lang::t(lang::SAVED));
        crate::refresh();
    }
}

fn delete(hwnd: HWND) {
    if change(hwnd, Change::Remove) {
        // The form keeps the text, so a slip can be undone.
        EDITING.set(None);
        fill_list(hwnd);
        enable_save(hwnd);
        set_status(hwnd, lang::t(lang::DELETED));
    }
}

fn draw_item(item: &DRAWITEMSTRUCT) {
    use panel::Look::*;
    match item.CtlID as usize {
        ID_LIST => {
            // The accent colour means "playing" elsewhere, so here only the marked row stands out.
            let row = app(|a| {
                let station = a.stations.get(item.itemID as usize)?;
                Some(panel::Row {
                    name: station.name.clone(),
                    badge: a.badge(station),
                    current: false,
                    result: None,
                    faded: false,
                    sings: false,
                    cover: None,
                })
            });
            panel::draw_row(
                &panel::draw_heading(item),
                row,
                item.itemState.0 & ODS_SELECTED.0 != 0,
            );
        }
        ID_SAVE => panel::draw_button(item, "\u{E74E}", true, Accent),
        ID_NEW => panel::draw_button(item, "\u{E710}", false, Card),
        ID_UP => panel::draw_button(item, "\u{E74A}", false, Card),
        ID_DOWN => panel::draw_button(item, "\u{E74B}", false, Card),
        ID_DELETE => panel::draw_button(item, "\u{E74D}", false, Card),
        _ => panel::draw_button(item, "\u{E72B}", false, Plain),
    }
}

extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            let pressed = [ID_UP, ID_DOWN, ID_DELETE, ID_NEW, ID_BACK]
                .iter()
                .any(|b| focus == control(hwnd, *b));
            match id {
                // Enter lands here too: press the focused button.
                ID_SAVE if pressed => {
                    panel::send(focus, BM_CLICK, 0, 0);
                }
                ID_SAVE => save(hwnd),
                ID_NAME | ID_URL if code == EN_CHANGE => enable_save(hwnd),
                ID_LIST if code == LBN_SELCHANGE => {
                    if crate::last_message() == WM_LBUTTONUP
                        && let Some((group, at)) = panel::clicked_heading(control(hwnd, ID_LIST))
                    {
                        fill_list(hwnd);
                        panel::group_menu(hwnd, at, &group, open);
                        return LRESULT(0);
                    }
                    let row = panel::send(control(hwnd, ID_LIST), LB_GETCURSEL, 0, 0);
                    let picked = app(|a| a.stations.get(row as usize).cloned());
                    select(hwnd, picked);
                    set_status(hwnd, "");
                }
                ID_UP | ID_DOWN if code == BN_CLICKED => {
                    let step = if id == ID_UP {
                        Change::Up
                    } else {
                        Change::Down
                    };
                    if change(hwnd, step) {
                        fill_list(hwnd);
                    }
                }
                ID_DELETE if code == BN_CLICKED => delete(hwnd),
                ID_NEW if code == BN_CLICKED => {
                    select(hwnd, None);
                    set_status(hwnd, lang::t(lang::NEW_STATION));
                    // SAFETY: focuses our own control.
                    unsafe {
                        let _ = SetFocus(Some(control(hwnd, ID_NAME)));
                    }
                }
                ID_BACK if code == BN_CLICKED => {
                    select(hwnd, None);
                    set_status(hwnd, "");
                    panel::open();
                }
                _ => {}
            }
        }
        WM_CONTEXTMENU if HWND(wp.0 as _) == control(hwnd, ID_LIST) => {
            if let Some((row, at)) = panel::menu_row(control(hwnd, ID_LIST), lp)
                && let Some(station) = app(|a| a.stations.get(row).cloned())
            {
                panel::move_menu(hwnd, at, &station, open);
            }
        }
        // SAFETY: WM_MEASUREITEM always carries a valid MEASUREITEMSTRUCT.
        WM_MEASUREITEM => panel::measure(unsafe { &mut *(lp.0 as *mut MEASUREITEMSTRUCT) }),
        // SAFETY: WM_DRAWITEM always carries a valid DRAWITEMSTRUCT.
        WM_DRAWITEM => draw_item(unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) }),
        WM_PAINT => panel::paint(hwnd, |dc| {
            panel::draw_title(dc, lang::t(lang::EDIT_LIST), [52, 8, 264, 44]);
            panel::draw_label(dc, lang::t(lang::NAME), [14, 310, 300, 326]);
            panel::draw_label(dc, lang::t(lang::ADDRESS), [14, 364, 300, 380]);
            panel::draw_card(dc, NAME_CARD);
            panel::draw_card(dc, URL_CARD);
        }),
        _ => return panel::flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    use panel::{BUTTON, LABEL, ROWS};
    let text = WS_TABSTOP.0 | ES_AUTOHSCROLL as u32;
    let [name, url] = [NAME_CARD, URL_CARD].map(|[l, t, r, b]| [l + 10, t + 6, r - 10, b - 6]);
    let hwnd = panel::create_flyout(
        instance,
        w!("RadioletEdit"),
        w!("Radiolet: listeyi düzenle"),
        edit_proc,
        &[
            (w!("LISTBOX"), w!(""), ID_LIST, ROWS, [12, 52, 308, 264]),
            (w!("BUTTON"), w!(""), ID_UP, BUTTON, [12, 272, 48, 304]),
            (w!("BUTTON"), w!(""), ID_DOWN, BUTTON, [54, 272, 90, 304]),
            (w!("STATIC"), w!(""), ID_STATUS, LABEL, [100, 272, 264, 304]),
            (
                w!("BUTTON"),
                w!(""),
                ID_DELETE,
                BUTTON,
                [272, 272, 308, 304],
            ),
            (w!("EDIT"), w!(""), ID_NAME, text, name),
            (w!("EDIT"), w!(""), ID_URL, text, url),
            (w!("BUTTON"), w!(""), ID_SAVE, BUTTON, [12, 432, 308, 466]),
            (w!("BUTTON"), w!(""), ID_BACK, BUTTON, [12, 8, 44, 44]),
            (w!("BUTTON"), w!(""), ID_NEW, BUTTON, [276, 10, 308, 42]),
        ],
    )?;
    Ok(hwnd)
}

pub fn relabel(hwnd: HWND) {
    for (id, text) in [
        (ID_LIST, lang::STATIONS),
        (ID_UP, lang::MOVE_UP),
        (ID_DOWN, lang::MOVE_DOWN),
        (ID_DELETE, lang::DELETE),
        (ID_SAVE, lang::SAVE),
        (ID_BACK, lang::BACK),
        (ID_NEW, lang::NEW_STATION),
    ] {
        panel::set_text(control(hwnd, id), lang::t(text));
    }
    // Shown while a box is empty, and read out as its name.
    for (id, hint) in [(ID_NAME, lang::STATION_NAME), (ID_URL, lang::STREAM_URL)] {
        let hint = HSTRING::from(lang::t(hint));
        panel::send(
            control(hwnd, id),
            EM_SETCUEBANNER,
            1,
            hint.as_ptr() as isize,
        );
    }
}
