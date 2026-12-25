//! The small note above the tray icon: the song changed, or a new version is out.
use crate::{app, lang, lock, panel, settings};
use std::cell::RefCell;
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
    core::{Result, w},
};

const HEIGHT: i32 = 72;
const SHOWN_MS: u32 = 5000;

thread_local! {
    /// The new version to tell about; without one the note is about the song.
    static VERSION: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Must not be called from inside `app()`.
pub fn song_changed() {
    if app(|a| a.settings.popup) && !lock(&crate::SONG).is_empty() {
        show(None);
    }
}

/// Must not be called from inside `app()`.
pub fn new_version(tag: &str) {
    show(Some(tag.into()));
}

fn show(version: Option<String>) {
    let (owner, popup, flyouts) = app(|a| (a.hwnd, a.popup, a.flyouts()));
    // SAFETY: plain query about our own windows.
    let busy = unsafe { flyouts.iter().any(|w| IsWindowVisible(*w).as_bool()) };
    // An open page already shows it or would be covered.
    if busy {
        return;
    }
    VERSION.set(version);
    panel::apply_theme(popup, None);
    panel::place(owner, popup, HEIGHT, SWP_SHOWWINDOW | SWP_NOACTIVATE);
    panel::repaint(popup, None);
    // SAFETY: a timer on our own window, without a callback.
    unsafe {
        SetTimer(Some(popup), 1, SHOWN_MS, None);
    }
}

extern "system" fn popup_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER | WM_LBUTTONUP | WM_RBUTTONUP => {
            // SAFETY: stops the timer set on this window.
            unsafe {
                let _ = KillTimer(Some(hwnd), 1);
            }
            panel::hide(hwnd);
            if msg == WM_LBUTTONUP && VERSION.with_borrow(Option::is_some) {
                settings::open_page(true);
            }
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            let (first, second) = match VERSION.with_borrow(Clone::clone) {
                Some(tag) => (
                    lang::with(lang::IS_OUT, &tag),
                    lang::t(lang::CLICK_TO_INSTALL).into(),
                ),
                None => {
                    let station = app(|a| a.current.as_ref().map(|s| s.name.clone()));
                    (lock(&crate::SONG).clone(), station.unwrap_or_default())
                }
            };
            // SAFETY: BeginPaint and EndPaint are paired and `ps` outlives both.
            unsafe {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                panel::draw_note(dc, &first, &second);
                let _ = EndPaint(hwnd, &ps);
            }
        }
        _ => return panel::flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    let title = w!("Radiolet: bildirim");
    panel::create_flyout(instance, w!("RadioletPopup"), title, popup_proc, &[])
}
