//! Station search, drawn like the panel and opened in the same place. Results come while typing;
//! a click listens to one, the plus at its right puts it in the list.
use crate::{
    SEARCH_ID, app, control, edit, explore, lang, last_message, last_mouse_x, lock, net,
    net::Found, panel, play, post, settings, stations, suggest, titles, variety,
};
use std::{
    cell::{Cell, RefCell},
    sync::{Mutex, atomic::Ordering::SeqCst},
    thread,
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{HDC, InvalidateRect},
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};

const ID_ENTER: usize = 1; // IDOK, so Enter triggers it
const ID_BACK: usize = 2; // IDCANCEL, so Esc triggers it
const ID_QUERY: usize = 20;
pub const ID_LIST: usize = 21;
const ID_ADD: usize = 22;
pub const ID_STATUS: usize = 23;
const ID_ALL: usize = 24;
const ID_HOME: usize = 25;
const ID_SUGGEST: usize = 26;
const ID_ADDRESS: usize = 27;
const ID_STYLES: usize = 28;

const QUERY_CARD: [i32; 4] = [12, 48, 308, 82];
const ROW: i32 = 44;
/// Pause in typing before the search goes out.
const PAUSE_MS: u32 = 400;
const TIMER_TYPED: usize = 1;
const TIMER_WAIT: usize = 2;
const TICK_MS: u32 = 50;
/// An answer this quick shows no sign of waiting, which would only flicker.
const SHOW_AFTER_MS: u128 = 300;
const SLOW_AFTER_MS: u128 = 3_000;
const GIVE_UP_MS: u128 = 15_000;
const BUSY_LINE: [i32; 4] = [12, 87, 308, 89];
const LIST_AREA: [i32; 4] = [12, 148, 308, 472];
/// Under the styles, which stand above the suggestions.
const SHORT_LIST: [i32; 4] = [12, 180, 308, 472];

/// What a search brought back.
struct Answer {
    found: Vec<Found>,
    /// Said above suggested stations; empty for plain results.
    reason: String,
    learned: Vec<(String, stations::Info)>,
}

static FOUND: Mutex<Option<std::result::Result<Answer, String>>> = Mutex::new(None);

thread_local! {
    /// For typed searches: only stations of the home country.
    static HOME_ONLY: Cell<bool> = const { Cell::new(false) };
    /// For the empty box: the popular stations at home instead of the suggested ones.
    static POPULAR: Cell<bool> = const { Cell::new(false) };
    /// What Enter was pressed on: looked up as a genre and an artist too.
    static ENTERED: RefCell<String> = RefCell::default();
    /// Since when an answer is awaited.
    static WAIT: Cell<Option<Instant>> = const { Cell::new(None) };
}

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
    // The empty page is rebuilt, since history and settings may have changed.
    if query(search).is_empty() || app(|a| a.results.is_empty()) {
        start_search(search);
    }
}

/// With the words of a shared link typed in.
pub fn open_for(words: &str) {
    panel::set_text(control(app(|a| a.search), ID_QUERY), words);
    open();
}

/// With the box empty and the first tab chosen, which is where suggestions are.
pub fn open_suggestions() {
    POPULAR.set(false);
    panel::set_text(control(app(|a| a.search), ID_QUERY), "");
    open();
}

fn set_status(hwnd: HWND, text: &str) {
    panel::set_text(control(hwnd, ID_STATUS), text);
}

fn query(hwnd: HWND) -> String {
    panel::window_text(control(hwnd, ID_QUERY))
        .trim()
        .to_owned()
}

/// How long the answer has been awaited, once that is long enough to be shown.
fn waiting() -> Option<u128> {
    let ms = WAIT.get()?.elapsed().as_millis();
    (ms >= SHOW_AFTER_MS).then_some(ms)
}

fn begin_wait(hwnd: HWND) {
    WAIT.set(Some(Instant::now()));
    // SAFETY: a timer on our own window.
    unsafe {
        SetTimer(Some(hwnd), TIMER_WAIT, TICK_MS, None);
    }
}

fn end_wait(hwnd: HWND) {
    if WAIT.take().is_none() {
        return;
    }
    // SAFETY: stops our own timer and shows our own list again.
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_WAIT);
        if IsWindowVisible(control(hwnd, ID_SUGGEST)).as_bool() {
            let _ = ShowWindow(control(hwnd, ID_LIST), SW_HIDE);
        } else {
            let _ = ShowWindow(control(hwnd, ID_LIST), SW_SHOWNA);
        }
    }
    panel::repaint(hwnd, None);
    panel::repaint(control(hwnd, ID_LIST), None);
}

/// Animates the line, and gives up on an answer that does not come.
fn tick(hwnd: HWND) {
    let Some(ms) = waiting() else {
        return;
    };
    if ms >= GIVE_UP_MS {
        SEARCH_ID.fetch_add(1, SeqCst);
        end_wait(hwnd);
        return set_status(hwnd, lang::t(lang::NO_ANSWER));
    }
    if ms >= SLOW_AFTER_MS {
        set_status(hwnd, lang::t(lang::SLOW));
    }
    let first = ms < SHOW_AFTER_MS + u128::from(TICK_MS);
    if first {
        // Old results turn pale; with none, the empty rows take the list's place.
        if app(|a| a.results.is_empty()) {
            // SAFETY: hides our own list.
            unsafe {
                let _ = ShowWindow(control(hwnd, ID_LIST), SW_HIDE);
            }
            panel::repaint(hwnd, None);
        }
        panel::repaint(control(hwnd, ID_LIST), None);
    }
    if first || panel::animates() {
        let [l, t, r, b] = BUSY_LINE.map(panel::px);
        let line = RECT {
            left: l,
            top: t,
            right: r,
            bottom: b,
        };
        // SAFETY: asks for a repaint of this rectangle only, without erasing it.
        unsafe {
            let _ = InvalidateRect(Some(hwnd), Some(&line), false);
        }
    }
}

fn paint_waiting(dc: HDC) {
    let Some(ms) = waiting() else {
        return;
    };
    let at = panel::animates().then_some((ms % 1200) as f32 / 1200.0);
    panel::draw_busy(dc, BUSY_LINE, at);
    if app(|a| a.results.is_empty()) {
        let area = if suggesting(app(|a| a.search)) {
            SHORT_LIST
        } else {
            LIST_AREA
        };
        panel::draw_skeleton(dc, area, ROW);
    }
}

/// Whether the page is where the suggestions show.
fn suggesting(hwnd: HWND) -> bool {
    query(hwnd).is_empty() && !POPULAR.get()
}

/// The two buttons under the box are tabs while it is empty, and a country filter for a search.
fn show_tabs(hwnd: HWND) {
    let empty = query(hwnd).is_empty();
    let home = net::home_country();
    let name = net::country_name(&home);
    let (first, second) = match (empty, home.is_empty()) {
        (true, true) => (lang::t(lang::FOR_YOU), lang::t(lang::POPULAR).into()),
        (true, false) => (lang::t(lang::FOR_YOU), lang::with(lang::POPULAR_IN, &name)),
        (false, _) => (lang::t(lang::ALL), name),
    };
    panel::set_text(control(hwnd, ID_ALL), first);
    panel::set_text(control(hwnd, ID_HOME), &second);
    for button in [ID_ALL, ID_HOME] {
        panel::repaint(control(hwnd, button), None);
    }
    // Suggestions are asked for where they would show, in place of the list.
    let (here, settings) = (suggesting(hwnd), app(|a| a.settings));
    let ask = here && !settings.suggests();
    let styles = control(hwnd, ID_STYLES);
    let names = settings.style_names();
    if settings.taste().by_hand() {
        panel::set_text(styles, &lang::with(lang::LOVED_STYLES, &names.join(", ")));
    } else {
        panel::set_text(styles, lang::t(lang::CHOOSE_STYLES));
    }
    panel::repaint(styles, None);
    panel::move_to(
        control(hwnd, ID_LIST),
        if here { SHORT_LIST } else { LIST_AREA },
    );
    let shown = |on: bool| if on { SW_SHOWNA } else { SW_HIDE };
    // SAFETY: shows or hides our own controls.
    unsafe {
        let _ = ShowWindow(control(hwnd, ID_SUGGEST), shown(ask));
        let _ = ShowWindow(styles, shown(here));
        let _ = ShowWindow(control(hwnd, ID_LIST), shown(!ask));
        let _ = ShowWindow(control(hwnd, ID_HOME), shown(empty || !home.is_empty()));
    }
}

/// Searches for what is typed; with nothing typed, fills the chosen tab.
fn start_search(hwnd: HWND) {
    // SAFETY: stops our own timer; there may be none.
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_TYPED);
    }
    let query = query(hwnd);
    if query.chars().count() == 1 {
        return;
    }
    let country = if query.is_empty() || HOME_ONLY.get() {
        net::home_country()
    } else {
        String::new()
    };
    show_tabs(hwnd);
    let suggesting = suggesting(hwnd);
    let settings = app(|a| a.settings);
    let entered = ENTERED.with_borrow(|e| *e == query);
    // Also drops the answer of a search that is still on its way.
    let id = SEARCH_ID.fetch_add(1, SeqCst) + 1;
    if suggesting && !settings.suggests() {
        app(|a| a.results.clear());
        panel::set_rows(control(hwnd, ID_LIST), &[]);
        end_wait(hwnd);
        return set_status(hwnd, lang::t(lang::SUGGESTIONS_OFF));
    }
    set_status(hwnd, lang::t(lang::SEARCHING));
    begin_wait(hwnd);
    let question = suggesting.then(suggest::Question::now);
    let target = hwnd.0 as isize;
    thread::spawn(move || {
        let search = || {
            if let Some(question) = question {
                let picks = suggest::picks(question)?;
                return Ok(Answer {
                    found: picks.found.into_iter().take(variety::PAGE).collect(),
                    reason: picks.reason,
                    learned: picks.learned,
                });
            }
            let found = if entered {
                explore::search(&query, &country, settings.details)?
            } else {
                net::search(&query, &country)?
            };
            Ok::<_, windows::core::Error>(Answer {
                found,
                reason: String::new(),
                learned: Vec::new(),
            })
        };
        let found = search().map_err(|e| e.message().to_string());
        {
            let mut slot = lock(&FOUND);
            if SEARCH_ID.load(SeqCst) == id {
                *slot = Some(found);
                post(target, crate::WM_FOUND, id);
            }
        }
        // Asked after the answer, one a second; the next suggestions use it.
        if suggesting && settings.artists {
            suggest::learn_artists();
        }
    });
}

fn show_found(hwnd: HWND) {
    let Some(found) = lock(&FOUND).take() else {
        return;
    };
    let (items, status) = match found {
        Ok(answer) => {
            let status = status_of(hwnd, &answer);
            // Only suggestions come with a reason.
            if !answer.reason.is_empty() {
                suggest::record_shown(&answer.found);
            }
            app(|a| {
                if !answer.learned.is_empty() {
                    a.info.extend(answer.learned);
                    stations::save_info(&a.info);
                }
            });
            (answer.found, status)
        }
        Err(e) => (Vec::new(), lang::with(lang::SEARCH_FAILED, &e)),
    };
    app(|a| a.results = items);
    fill_rows(hwnd);
    end_wait(hwnd);
    set_status(hwnd, &status);
}

/// The whole row in words, which is what a screen reader reads.
fn label(f: &Found) -> String {
    let words = match titles::sends(&f.station.url) {
        Some(true) => lang::t(lang::SENDS_SONGS),
        Some(false) => lang::t(lang::NO_TITLES),
        None => return format!("{}, {}", f.station.name, f.detail),
    };
    format!("{}, {words}, {}", f.station.name, f.detail)
}

fn fill_rows(hwnd: HWND) {
    // Whole lines, because this is what a screen reader reads.
    let labels: Vec<_> = app(|a| a.results.iter().map(|f| HSTRING::from(label(f))).collect());
    panel::set_rows(control(hwnd, ID_LIST), &labels);
}

/// Refills the shown results after a mark changed, keeping the place in the list.
pub fn relabel_rows(hwnd: HWND) {
    let list = control(hwnd, ID_LIST);
    let top = panel::send(list, LB_GETTOPINDEX, 0, 0);
    let chosen = panel::send(list, LB_GETCURSEL, 0, 0);
    fill_rows(hwnd);
    panel::send(list, LB_SETTOPINDEX, top as usize, 0);
    panel::send(list, LB_SETCURSEL, chosen as usize, 0);
}

fn status_of(hwnd: HWND, answer: &Answer) -> String {
    if !answer.reason.is_empty() {
        return answer.reason.clone();
    }
    let query = query(hwnd);
    // While typing, only names were looked at.
    let more = !query.is_empty() && ENTERED.with_borrow(|e| *e != query);
    if answer.found.is_empty() {
        return lang::t(if more {
            lang::NO_NAMES
        } else {
            lang::NO_RESULTS
        })
        .into();
    }
    if !query.is_empty() {
        let n = answer.found.len().to_string();
        return lang::with(if more { lang::FOUND_NAMES } else { lang::FOUND }, &n);
    }
    lang::t(lang::MOST_PLAYED).into()
}

fn selected(hwnd: HWND) -> Option<(stations::Station, stations::Info)> {
    let index = panel::send(control(hwnd, ID_LIST), LB_GETCURSEL, 0, 0);
    app(|a| {
        let found = a.results.get(index as usize)?;
        Some((found.station.clone(), found.info.clone()))
    })
}

/// Listens to the chosen station without putting it in the list.
fn listen(hwnd: HWND) {
    let Some((station, info)) = selected(hwnd) else {
        return;
    };
    let on = app(|a| {
        // Kept, so that its country is known if it is added later from elsewhere.
        a.info.insert(station.url.clone(), info);
        a.playing && a.is_current(&station)
    });
    if !on {
        play(station);
        panel::repaint(control(hwnd, ID_LIST), None);
    }
}

fn add(hwnd: HWND) {
    let Some((station, info)) = selected(hwnd) else {
        return set_status(hwnd, lang::t(lang::PICK_FIRST));
    };
    match stations::add(&station, "") {
        Ok(()) => {
            set_status(hwnd, &lang::with(lang::LISTED, &station.name));
            app(|a| {
                a.info.insert(station.url.clone(), info);
                stations::save_info(&a.info);
            });
            panel::reload_names();
            panel::repaint(control(hwnd, ID_LIST), None);
        }
        Err(e) => set_status(hwnd, &lang::with(lang::NOT_WRITTEN, &e.to_string())),
    }
}

/// The right end of a row is its plus.
fn on_plus(list: HWND) -> bool {
    let mut r = RECT::default();
    // SAFETY: `r` is a local that outlives the call.
    unsafe {
        let _ = GetClientRect(list, &mut r);
    }
    last_mouse_x() >= r.right - panel::px(40)
}

fn draw_item(item: &DRAWITEMSTRUCT) {
    match item.CtlID as usize {
        ID_LIST => {
            let row = app(|a| {
                let found = a.results.get(item.itemID as usize)?;
                let listed = a.stations.iter().any(|s| s.url == found.station.url);
                let badge = match found.info.country.as_str() {
                    "" => found.station.name.chars().take(1).collect(),
                    code => code.into(),
                };
                Some(panel::Row {
                    name: found.station.name.clone(),
                    badge,
                    current: a.playing && a.is_current(&found.station),
                    result: Some((
                        found.detail.clone(),
                        if listed {
                            panel::Mark::Added
                        } else {
                            panel::Mark::Add
                        },
                    )),
                    faded: waiting().is_some(),
                    sings: titles::sends(&found.station.url) == Some(true),
                    cover: None,
                })
            });
            let selected = item.itemState.0 & ODS_SELECTED.0 != 0;
            panel::draw_row(item, row, selected);
        }
        ID_ALL | ID_HOME => {
            // SAFETY: the item's own window; its parent is the search page.
            let page = unsafe { GetParent(item.hwndItem) }.unwrap_or_default();
            let chosen = if query(page).is_empty() {
                &POPULAR
            } else {
                &HOME_ONLY
            };
            let on = chosen.get() == (item.CtlID as usize == ID_HOME);
            panel::draw_button(item, "", true, panel::Look::Choice(on));
        }
        ID_SUGGEST | ID_STYLES => panel::draw_button(item, "", true, panel::Look::Choice(true)),
        ID_ADDRESS => panel::draw_button(item, "\u{E710}", true, panel::Look::Pill),
        _ => panel::draw_button(item, "\u{E72B}", false, panel::Look::Plain),
    }
}

extern "system" fn search_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            let list = control(hwnd, ID_LIST);
            let buttons = [ID_BACK, ID_ADDRESS, ID_ALL, ID_HOME, ID_SUGGEST, ID_STYLES];
            match id {
                // Enter lands here too: act on whatever has the focus.
                ID_ENTER if focus == list => listen(hwnd),
                ID_ENTER if buttons.iter().any(|b| focus == control(hwnd, *b)) => {
                    panel::send(focus, BM_CLICK, 0, 0);
                }
                ID_ENTER => {
                    ENTERED.set(query(hwnd));
                    start_search(hwnd)
                }
                ID_QUERY if code == EN_CHANGE => {
                    // SAFETY: a timer on our own window; setting it again restarts the pause.
                    unsafe {
                        SetTimer(Some(hwnd), TIMER_TYPED, PAUSE_MS, None);
                    }
                }
                ID_ALL | ID_HOME if code == BN_CLICKED => {
                    let chosen = if query(hwnd).is_empty() {
                        &POPULAR
                    } else {
                        &HOME_ONLY
                    };
                    chosen.set(id == ID_HOME);
                    // Another tab's rows would look like this one's.
                    app(|a| a.results.clear());
                    panel::set_rows(list, &[]);
                    start_search(hwnd);
                }
                // Arrow keys also change the selection; only a mouse click should act.
                ID_LIST if code == LBN_SELCHANGE && last_message() == WM_LBUTTONUP => {
                    if on_plus(list) {
                        add(hwnd)
                    } else {
                        listen(hwnd)
                    }
                }
                ID_ADD => add(hwnd),
                ID_SUGGEST if code == BN_CLICKED => {
                    settings::allow_suggestions();
                    start_search(hwnd);
                }
                ID_STYLES if code == BN_CLICKED => {
                    settings::pick_styles(hwnd, control(hwnd, ID_STYLES));
                    start_search(hwnd);
                }
                ID_ADDRESS if code == BN_CLICKED => {
                    edit::open_new();
                    panel::hide(hwnd);
                }
                ID_BACK if code == BN_CLICKED => panel::open(),
                _ => {}
            }
        }
        WM_TIMER if wp.0 == TIMER_WAIT => tick(hwnd),
        WM_TIMER => start_search(hwnd),
        // The plus for the keyboard. -2: handled, -1: let the list do its usual.
        WM_VKEYTOITEM => {
            let key = VIRTUAL_KEY((wp.0 & 0xffff) as u16);
            if [VK_ADD, VK_OEM_PLUS, VK_INSERT].contains(&key) {
                add(hwnd);
                return LRESULT(-2);
            }
            return LRESULT(-1);
        }
        crate::WM_FOUND => show_found(hwnd),
        // SAFETY: WM_DRAWITEM always carries a valid DRAWITEMSTRUCT.
        WM_DRAWITEM => draw_item(unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) }),
        WM_PAINT => panel::paint(hwnd, |dc| {
            panel::draw_title(dc, lang::t(lang::FIND_TITLE), [52, 8, 172, 44]);
            panel::draw_field(dc, QUERY_CARD, "\u{E721}");
            paint_waiting(dc);
        }),
        _ => return panel::flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

pub fn relabel(hwnd: HWND) {
    for (id, text) in [
        (ID_SUGGEST, lang::ALLOW_SUGGESTIONS),
        (ID_ADDRESS, lang::BY_ADDRESS),
        (ID_LIST, lang::RESULTS),
        (ID_BACK, lang::BACK),
    ] {
        panel::set_text(control(hwnd, id), lang::t(text));
    }
    // Shown while the box is empty, and read out as its name.
    let hint = HSTRING::from(lang::t(lang::FIND_STATION));
    let query = control(hwnd, ID_QUERY);
    panel::send(query, EM_SETCUEBANNER, 1, hint.as_ptr() as isize);
    // Old texts would stay until the next search.
    app(|a| a.results.clear());
}

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    let title = w!("Radiolet: istasyon ara");
    let edit = WS_TABSTOP.0 | ES_AUTOHSCROLL as u32;
    let [l, t, r, b] = QUERY_CARD;
    let query = [l + 40, t + 8, r - 16, b - 6];
    let list = panel::LIST | LBS_WANTKEYBOARDINPUT as u32;
    let hwnd = panel::create_flyout(
        instance,
        w!("RadioletSearch"),
        title,
        search_proc,
        &[
            (w!("EDIT"), w!(""), ID_QUERY, edit, query),
            (
                w!("BUTTON"),
                w!(""),
                ID_ALL,
                panel::BUTTON,
                [12, 92, 158, 118],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_HOME,
                panel::BUTTON,
                [162, 92, 308, 118],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_SUGGEST,
                panel::BUTTON,
                [90, 240, 230, 272],
            ),
            (
                w!("STATIC"),
                w!(""),
                ID_STATUS,
                panel::LABEL,
                [14, 124, 308, 144],
            ),
            (
                w!("BUTTON"),
                w!(""),
                ID_STYLES,
                panel::BUTTON,
                [12, 148, 308, 176],
            ),
            (w!("LISTBOX"), w!("Sonuçlar"), ID_LIST, list, LIST_AREA),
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
                ID_ADDRESS,
                panel::BUTTON,
                [176, 10, 308, 42],
            ),
        ],
    )?;
    panel::send(
        control(hwnd, ID_LIST),
        LB_SETITEMHEIGHT,
        0,
        panel::px(ROW) as isize,
    );
    Ok(hwnd)
}
