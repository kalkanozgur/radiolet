//! The small "now playing" note above the tray icon when the song changes.
use crate::{app, lock, panel};
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
    core::{Result, w},
};

const HEIGHT: i32 = 72;
const SHOWN_MS: u32 = 5000;

/// Must not be called from inside `app()`.
pub fn song_changed() {
    let (owner, popup, wanted, flyouts) = app(|a| (a.hwnd, a.popup, a.settings.popup, a.flyouts()));
    // SAFETY: plain query about our own windows.
    let busy = unsafe { flyouts.iter().any(|w| IsWindowVisible(*w).as_bool()) };
    // An open page already shows the song or would be covered.
    if !wanted || busy || lock(&crate::SONG).is_empty() {
        return;
    }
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
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            let station = app(|a| a.current.as_ref().map(|s| s.name.clone()));
            let song = lock(&crate::SONG).clone();
            // SAFETY: BeginPaint and EndPaint are paired and `ps` outlives both.
            unsafe {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                panel::draw_note(dc, &song, &station.unwrap_or_default());
                let _ = EndPaint(hwnd, &ps);
            }
        }
        _ => return panel::flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    let title = w!("Radiolet: çalan şarkı");
    panel::create_flyout(instance, w!("RadioletPopup"), title, popup_proc, &[])
}
