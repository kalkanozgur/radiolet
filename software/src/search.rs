//! Station search, drawn like the panel and opened in the same place.
use crate::{SEARCH_ID, app, control, lock, net, net::Found, panel, play, post, stations};
use std::{
    sync::{Mutex, atomic::Ordering::SeqCst},
    thread,
};
use windows::{
    Win32::{
        Foundation::*,
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};

const ID_FIND: usize = 1; // IDOK, so Enter triggers it
const ID_BACK: usize = 2; // IDCANCEL, so Esc triggers it
const ID_QUERY: usize = 20;
pub const ID_LIST: usize = 21;
const ID_ADD: usize = 22;
const ID_STATUS: usize = 23;

const QUERY_CARD: [i32; 4] = [12, 52, 264, 84];
const STATUS_CARD: [i32; 4] = [12, 388, 308, 420];

static FOUND: Mutex<Option<std::result::Result<Vec<Found>, String>>> = Mutex::new(None);

pub fn open() {
    let (owner, panel, search) = app(|a| (a.hwnd, a.panel, a.search));
    panel::show(
        owner,
        search,
        control(search, ID_LIST),
        control(search, ID_QUERY),
    );
    panel::send(control(search, ID_QUERY), EM_SETSEL, 0, -1);
    panel::hide(panel);
}

fn set_status(hwnd: HWND, text: &str) {
    panel::set_text(control(hwnd, ID_STATUS), text);
}

fn start_search(hwnd: HWND) {
    let query = panel::window_text(control(hwnd, ID_QUERY))
        .trim()
        .to_owned();
    if query.is_empty() {
        return;
    }
    set_status(hwnd, "Aranıyor...");
    enable_add(hwnd, false);
    let id = SEARCH_ID.fetch_add(1, SeqCst) + 1;
    let target = hwnd.0 as isize;
    thread::spawn(move || {
        let found = net::search(&query).map_err(|e| e.message().to_string());
        let mut slot = lock(&FOUND);
        if SEARCH_ID.load(SeqCst) == id {
            *slot = Some(found);
            post(target, crate::WM_FOUND, id);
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
    let labels: Vec<_> = items.iter().map(|f| HSTRING::from(&f.label)).collect();
    app(|a| a.results = items);
    panel::set_rows(control(hwnd, ID_LIST), &labels);
    enable_add(hwnd, false);
    set_status(hwnd, &status);
}

/// "Add" looks and is off until a result is picked.
fn enable_add(hwnd: HWND, on: bool) {
    // SAFETY: enables or disables our own control.
    unsafe {
        let _ = EnableWindow(control(hwnd, ID_ADD), on);
    }
}

fn add_selected(hwnd: HWND) {
    let index = panel::send(control(hwnd, ID_LIST), LB_GETCURSEL, 0, 0);
    let Some(station) = app(|a| a.results.get(index as usize).map(|f| f.station.clone())) else {
        return set_status(hwnd, "Önce listeden bir istasyon seç.");
    };
    match stations::add(&station) {
        Ok(()) => set_status(hwnd, &format!("Listede, çalınıyor: {}", station.name)),
        Err(e) => set_status(hwnd, &format!("Listeye yazılamadı: {e}")),
    }
    play(station);
}

fn draw_item(item: &DRAWITEMSTRUCT) {
    match item.CtlID as usize {
        ID_LIST => {
            let row = app(|a| {
                let found = a.results.get(item.itemID as usize)?;
                Some((found.label.clone(), a.is_current(&found.station)))
            });
            let selected = item.itemState.0 & ODS_SELECTED.0 != 0;
            panel::draw_row(item, row, selected);
        }
        ID_FIND => panel::draw_button(item, "\u{E721}", false, panel::Look::Accent),
        ID_ADD => panel::draw_button(item, "\u{E710}", true, panel::Look::Accent),
        _ => panel::draw_button(item, "\u{E72B}", false, panel::Look::Plain),
    }
}

extern "system" fn search_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            match id {
                // Enter lands here too: act on whatever has the focus.
                ID_FIND if focus == control(hwnd, ID_LIST) => add_selected(hwnd),
                ID_FIND if [ID_ADD, ID_BACK].iter().any(|b| focus == control(hwnd, *b)) => {
                    panel::send(focus, BM_CLICK, 0, 0);
                }
                ID_FIND => start_search(hwnd),
                ID_ADD if code == BN_CLICKED => add_selected(hwnd),
                ID_LIST if code == LBN_DBLCLK => add_selected(hwnd),
                ID_LIST if code == LBN_SELCHANGE => enable_add(hwnd, true),
                ID_BACK if code == BN_CLICKED => panel::open(),
                _ => {}
            }
        }
        crate::WM_FOUND => show_found(hwnd),
        // SAFETY: WM_DRAWITEM always carries a valid DRAWITEMSTRUCT.
        WM_DRAWITEM => draw_item(unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) }),
        WM_PAINT => panel::paint(hwnd, |dc| {
            panel::draw_title(dc, "İstasyon ara", [52, 8, 300, 44]);
            panel::draw_card(dc, QUERY_CARD);
            panel::draw_card(dc, STATUS_CARD);
        }),
        _ => return panel::flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    let title = w!("Radiolet: istasyon ara");
    let edit = WS_TABSTOP.0 | ES_AUTOHSCROLL as u32;
    let [l, t, r, b] = QUERY_CARD;
    let query = [l + 10, t + 6, r - 10, b - 6];
    let [l, t, r, b] = STATUS_CARD;
    let status = [l + 10, t + 4, r - 10, b - 4];
    let hwnd = panel::create_flyout(
        instance,
        w!("RadioletSearch"),
        title,
        search_proc,
        &[
            (w!("EDIT"), w!(""), ID_QUERY, edit, query),
            (
                w!("BUTTON"),
                w!("Ara"),
                ID_FIND,
                panel::BUTTON,
                [272, 52, 308, 84],
            ),
            (
                w!("LISTBOX"),
                w!("Sonuçlar"),
                ID_LIST,
                panel::LIST,
                [12, 92, 308, 380],
            ),
            (
                w!("STATIC"),
                w!("Adı yaz, Enter'a bas."),
                ID_STATUS,
                panel::LABEL,
                status,
            ),
            (
                w!("BUTTON"),
                w!("Ekle ve çal"),
                ID_ADD,
                panel::BUTTON,
                [12, 432, 308, 466],
            ),
            (
                w!("BUTTON"),
                w!("Geri"),
                ID_BACK,
                panel::BUTTON,
                [12, 8, 44, 44],
            ),
        ],
    )?;
    enable_add(hwnd, false);
    // Shown while the box is empty, and read out as its name.
    let hint = w!("İstasyon adı");
    panel::send(
        control(hwnd, ID_QUERY),
        EM_SETCUEBANNER,
        1,
        hint.as_ptr() as isize,
    );
    Ok(hwnd)
}
