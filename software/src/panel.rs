//! The flyout above the tray icon. Native controls, owner-drawn to match the Windows theme,
//! so keyboard use, scrolling and screen reader names come from Windows.
use crate::{
    App, CMD_DEVICES, CMD_DISCOVER, CMD_EDIT, CMD_HISTORY, CMD_KEEP, CMD_LIKE, CMD_NEVER, CMD_QUIT,
    CMD_SEARCH, CMD_SETTINGS, CMD_SMART, CMD_SONG, CMD_STATION, CMD_TOGGLE, app, ask, command,
    control, devices, edit, history, lang, lists, lock, logos, loudness, marquee, search, settings,
    share::{self, Kind},
    stations, titles,
};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::{cell::Cell, mem::size_of};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Registry::*, SystemInformation::GetTickCount64},
        UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING, PCSTR, PCWSTR, Result, w},
};

const ID_LIST: usize = 30;
pub const ID_STATUS: usize = 31;
pub const ID_VOLUME: usize = 32;
pub const ID_PERCENT: usize = 33;
const ID_STATE: usize = 34;
pub const ID_ARTIST: usize = 39;
// Missing from the `windows` crate modules in use.
pub const TBM_GETPOS: u32 = WM_USER;
pub const SS_RIGHT: u32 = 0x2;
pub const SS_NOPREFIX: u32 = 0x80;
const SS_CENTERIMAGE: u32 = 0x200;
const SS_ENDELLIPSIS: u32 = 0x4000;

const WIDTH: i32 = 320;
const HEIGHT: i32 = 480;
/// What is playing, between the list and the buttons: the cover, then title, artist and station.
const CARD: [i32; 4] = [0, 308, WIDTH, 372];
const LIST_AREA: [i32; 4] = [12, 90, 308, 304];
/// With the two answers to a station that is not in the list under it.
const SHORT_LIST: [i32; 4] = [12, 90, 308, 266];
const TILE: [i32; 4] = [12, 316, 60, 364];
/// Title and artist; a click there looks the song up.
pub const SONG_AREA: [i32; 4] = [70, 312, 268, 350];
pub const LOGO_SIZE: i32 = 28;
const LOGO: [i32; 4] = [12, 10, 12 + LOGO_SIZE, 10 + LOGO_SIZE];
const NAME: [i32; 4] = [46, 6, 146, 42];

#[derive(Clone, Copy, Default)]
pub struct Theme {
    pub back: COLORREF,
    pub card: COLORREF,
    pub hover: COLORREF,
    pub text: COLORREF,
    pub dim: COLORREF,
    pub edge: COLORREF,
    pub accent: COLORREF,
    pub on_accent: COLORREF,
}

#[derive(Clone, Copy, Default)]
struct Fonts {
    text: HFONT,
    bold: HFONT,
    small: HFONT,
    title: HFONT,
    icon: HFONT,
    big: HFONT,
    chevron: HFONT,
    needle: HFONT,
}

thread_local! {
    static THEME: Cell<Theme> = Cell::default();
    static FONTS: Cell<Fonts> = Cell::default();
    /// Control and list row under the mouse.
    static HOVER: Cell<(HWND, i32)> = const { Cell::new((HWND(std::ptr::null_mut()), -1)) };
    static HIDDEN_AT: Cell<u64> = const { Cell::new(0) };
}

const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    COLORREF(r | g << 8 | b << 16)
}

/// Tray and logo colours: stopped, playing, connecting, lost.
pub const STATE_COLORS: [[u8; 3]; 4] = [
    [130, 130, 130],
    [30, 160, 90],
    [240, 140, 20],
    [220, 60, 60],
];

fn registry_dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: the buffer is a 4-byte local and RRF_RT_REG_DWORD rejects anything larger.
    let status = unsafe {
        let out = Some(&raw mut value as _);
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_DWORD,
            None,
            out,
            Some(&mut size),
        )
    };
    status.is_ok().then_some(value)
}

/// 0: as Windows has it, 1: dark, 2: light, 3: AMOLED.
static THEME_CHOICE: AtomicUsize = AtomicUsize::new(0);
const AMOLED: usize = 3;

pub fn set_theme(choice: usize) {
    THEME_CHOICE.store(choice, Relaxed);
}

/// The menus Windows draws stay light unless asked. There is no documented way to ask: these two
/// functions of uxtheme.dll have only numbers, the same since Windows 10 1903. Without them the
/// menus just stay light.
fn menu_theme(dark: bool) {
    // SAFETY: the library is a system one, loaded from System32 and never freed; the functions
    // behind these numbers take an int and nothing.
    unsafe {
        let flags = LOAD_LIBRARY_SEARCH_SYSTEM32;
        let Ok(uxtheme) = LoadLibraryExW(w!("uxtheme.dll"), None, flags) else {
            return;
        };
        let Some(set) = GetProcAddress(uxtheme, PCSTR(135 as *const u8)) else {
            return;
        };
        let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
        set(if dark { 2 } else { 3 });
        if let Some(flush) = GetProcAddress(uxtheme, PCSTR(136 as *const u8)) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
    }
}

/// The window and everything on it, after the colours or the texts changed.
pub fn repaint_all(hwnd: HWND) {
    // SAFETY: asks for a repaint of our own window and its children.
    unsafe {
        let _ = RedrawWindow(
            Some(hwnd),
            None,
            None,
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
        );
    }
}

pub fn read_theme() -> (Theme, bool) {
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let choice = THEME_CHOICE.load(Relaxed);
    let dark = match choice {
        1 | AMOLED => true,
        2 => false,
        _ => registry_dword(key, w!("AppsUseLightTheme")) == Some(0),
    };
    // The colours of the Android app, whose dark theme is the black one.
    let theme = if dark {
        let black = Theme {
            back: rgb(0x00, 0x00, 0x00),
            card: rgb(0x11, 0x15, 0x13),
            hover: rgb(0x1A, 0x20, 0x1D),
            text: rgb(0xF2, 0xF5, 0xF3),
            dim: rgb(0x9A, 0xA8, 0xA1),
            edge: rgb(0x5A, 0x68, 0x61),
            accent: rgb(0x4A, 0xDE, 0x80),
            on_accent: rgb(0x04, 0x15, 0x0B),
        };
        if choice == AMOLED {
            black
        } else {
            Theme {
                back: rgb(0x20, 0x20, 0x20),
                card: rgb(0x2B, 0x2B, 0x2B),
                hover: rgb(0x38, 0x38, 0x38),
                text: rgb(0xFF, 0xFF, 0xFF),
                dim: rgb(0xB0, 0xB0, 0xB0),
                edge: rgb(0x7A, 0x7A, 0x7A),
                ..black
            }
        }
    } else {
        Theme {
            back: rgb(0xFF, 0xFF, 0xFF),
            card: rgb(0xF2, 0xF6, 0xF4),
            hover: rgb(0xE4, 0xEC, 0xE7),
            text: rgb(0x10, 0x15, 0x13),
            dim: rgb(0x52, 0x5E, 0x58),
            edge: rgb(0x76, 0x82, 0x7C),
            accent: rgb(0x0F, 0x7A, 0x3A),
            on_accent: rgb(0xFF, 0xFF, 0xFF),
        }
    };
    (theme, dark)
}

/// System DPI scaling; the manifest declares the app system DPI aware.
pub fn px(v: i32) -> i32 {
    // SAFETY: the screen DC is released before returning.
    unsafe {
        let screen = GetDC(None);
        let dpi = GetDeviceCaps(Some(screen), LOGPIXELSY);
        ReleaseDC(None, screen);
        v * dpi / 96
    }
}

pub fn rect([left, top, right, bottom]: [i32; 4]) -> RECT {
    RECT {
        left: px(left),
        top: px(top),
        right: px(right),
        bottom: px(bottom),
    }
}

fn font(size: i32, weight: i32, face: PCWSTR) -> HFONT {
    // SAFETY: plain values and a static string.
    unsafe {
        CreateFontW(
            -px(size),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            face,
        )
    }
}

pub fn fill(dc: HDC, r: &RECT, color: COLORREF) {
    // SAFETY: `dc` is valid for the paint message being handled; DC_BRUSH is a stock object.
    unsafe {
        SetDCBrushColor(dc, color);
        FillRect(dc, r, HBRUSH(GetStockObject(DC_BRUSH).0));
    }
}

fn fill_round(dc: HDC, r: &RECT, color: COLORREF, radius: i32) {
    // SAFETY: `dc` is valid for the paint message being handled; only stock objects are selected.
    unsafe {
        SetDCBrushColor(dc, color);
        SetDCPenColor(dc, color);
        let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
        let pen = SelectObject(dc, GetStockObject(DC_PEN));
        let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, pen);
        SelectObject(dc, brush);
    }
}

/// A rounded shape with smooth edges: drawn four times as large on `back`, then scaled down.
/// GDI has no anti-aliasing of its own, and circles show it.
pub fn fill_smooth(
    dc: HDC,
    r: &RECT,
    color: COLORREF,
    back: COLORREF,
    radius: i32,
    edge: Option<COLORREF>,
) {
    const N: i32 = 4;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let large = RECT {
        left: 0,
        top: 0,
        right: w * N,
        bottom: h * N,
    };
    // SAFETY: the memory DC and bitmap made here are released before returning.
    unsafe {
        let memory = CreateCompatibleDC(Some(dc));
        let bitmap = CreateCompatibleBitmap(dc, large.right, large.bottom);
        let old = SelectObject(memory, bitmap.into());
        fill(memory, &large, back);
        match edge {
            None => fill_round(memory, &large, color, radius * N),
            // A line of one pixel around it, drawn in the same pass so no corner is left over.
            Some(edge) => {
                fill_round(memory, &large, edge, radius * N);
                let line = px(1) * N;
                let inner = RECT {
                    left: line,
                    top: line,
                    right: large.right - line,
                    bottom: large.bottom - line,
                };
                fill_round(memory, &inner, color, (radius - px(2)).max(0) * N);
            }
        }
        SetStretchBltMode(dc, HALFTONE);
        let _ = StretchBlt(
            dc,
            r.left,
            r.top,
            w,
            h,
            Some(memory),
            0,
            0,
            large.right,
            large.bottom,
            SRCCOPY,
        );
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
    }
}

fn text(dc: HDC, s: &str, mut r: RECT, font: HFONT, color: COLORREF, align: DRAW_TEXT_FORMAT) {
    // An empty buffer has no real address, and `DrawTextW` reads it all the same.
    if s.is_empty() {
        return;
    }
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    let format = align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
    // SAFETY: `dc` is valid for the paint message being handled; the buffer outlives the call.
    unsafe {
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color);
        DrawTextW(dc, &mut wide, &mut r, format);
        SelectObject(dc, old);
    }
}

/// Small words over as many lines as they need, or with `DT_CALCRECT` only their height.
fn words(dc: HDC, s: &str, r: &mut RECT, color: COLORREF, more: DRAW_TEXT_FORMAT) {
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    // SAFETY: `dc` is valid while the caller holds it; the buffer and `r` outlive the call.
    unsafe {
        let old = SelectObject(dc, FONTS.get().small.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color);
        DrawTextW(dc, &mut wide, r, DT_WORDBREAK | DT_NOPREFIX | more);
        SelectObject(dc, old);
    }
}

/// How much taller than others a settings row with these words is, beside a scroll bar too.
pub fn words_height(hwnd: HWND, s: &str) -> i32 {
    let mut r = RECT {
        right: px(250),
        ..Default::default()
    };
    // SAFETY: the window's own DC, given back at once.
    unsafe {
        let dc = GetDC(Some(hwnd));
        words(dc, s, &mut r, COLORREF(0), DT_CALCRECT);
        ReleaseDC(Some(hwnd), dc);
    }
    r.bottom + px(6)
}

pub fn send(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    // SAFETY: callers pass either plain numbers or pointers to locals that outlive the call.
    unsafe { SendMessageW(hwnd, msg, Some(WPARAM(wp)), Some(LPARAM(lp))).0 }
}

pub fn window_text(hwnd: HWND) -> String {
    // SAFETY: the buffer is a local slice with its real length.
    let (buf, len) = unsafe {
        let mut buf = vec![0u16; GetWindowTextLengthW(hwnd) as usize + 1];
        let len = GetWindowTextW(hwnd, &mut buf) as usize;
        (buf, len)
    };
    String::from_utf16_lossy(&buf[..len])
}

/// Skips unchanged text, so the 2 Hz blink does not make the label flicker.
pub fn set_text(hwnd: HWND, s: &str) {
    if window_text(hwnd) != s {
        // SAFETY: the string outlives the call.
        unsafe {
            let _ = SetWindowTextW(hwnd, &HSTRING::from(s));
        }
    }
}

pub fn repaint(hwnd: HWND, r: Option<&RECT>) {
    // SAFETY: `r` is a reference that outlives the call.
    unsafe {
        let _ = InvalidateRect(Some(hwnd), r.map(|r| r as *const _), true);
    }
}

pub fn move_to(hwnd: HWND, area: [i32; 4]) {
    let (r, flags) = (rect(area), SWP_NOZORDER | SWP_NOACTIVATE);
    // SAFETY: moves our own control.
    unsafe {
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        let _ = SetWindowPos(hwnd, None, r.left, r.top, width, height, flags);
    }
}

/// The two answers to a station that is not in the list, and the room for them.
fn show_answers(panel: HWND) {
    let (tried, refusable) = app(|a| {
        let tried = a.tried();
        let new = |t: &stations::Station| !a.unwanted.iter().any(|s| s.url == t.url);
        // Only where there are suggestions.
        let refusable = a.settings.suggests() && tried.as_ref().is_some_and(new);
        (tried.is_some(), refusable)
    });
    let list = control(panel, ID_LIST);
    for (id, on) in [(CMD_KEEP, tried), (CMD_NEVER, refusable)] {
        let button = control(panel, id);
        // SAFETY: shows or hides our own controls; the keyboard goes on from the list.
        unsafe {
            if !on && GetFocus() == button {
                let _ = SetFocus(Some(list));
            }
            let _ = ShowWindow(button, if on { SW_SHOWNA } else { SW_HIDE });
        }
    }
    move_to(list, if tried { SHORT_LIST } else { LIST_AREA });
}

/// Brings the panel in line with the player. Must not be called from inside `app()`.
pub fn refresh(panel: HWND) {
    show_answers(panel);
    let ((line, state), playing, volume, muted, button, service, smart) = app(|a| {
        (
            a.card(),
            a.playing,
            a.volume,
            a.muted,
            a.settings.song_button,
            a.settings.service_name(),
            a.settings.smart_next,
        )
    });
    set_text(
        control(panel, settings::CMD_NEXT),
        lang::t(if smart { lang::NEXT_PICK } else { lang::NEXT }),
    );
    // In words for a screen reader; the glyph is the same and only lights up.
    set_text(
        control(panel, CMD_SMART),
        lang::t(if smart {
            lang::SMART_ON
        } else {
            lang::SMART_OFF
        }),
    );
    // Screen readers say which service the button goes to.
    set_text(
        control(panel, CMD_SONG),
        &lang::with(lang::SEARCH_SONG, service),
    );
    // Most stations send "Artist - Title".
    let heard = {
        let song = crate::lock(&crate::SONG);
        playing && !song.is_empty() && line == *song
    };
    // Both belong to the song on the card: muted or reconnecting, it shows none.
    // SAFETY: shows, hides or enables our own controls.
    unsafe {
        let show = if heard { SW_SHOWNA } else { SW_HIDE };
        let _ = ShowWindow(control(panel, CMD_LIKE), show);
        let _ = EnableWindow(control(panel, CMD_SONG), heard && button);
    }
    if heard {
        let liked = history::is_liked(&line);
        let name = lang::t(if liked {
            lang::DROP_FAVORITE
        } else {
            lang::ADD_FAVORITE
        });
        set_text(control(panel, CMD_LIKE), name);
    }
    let (artist, title) = match line.split_once(" - ") {
        Some((artist, title)) if heard => (artist, title),
        _ => ("", line.as_str()),
    };
    let renamed = window_text(control(panel, ID_STATUS)) != title
        || window_text(control(panel, ID_ARTIST)) != artist;
    let changed = renamed || window_text(control(panel, ID_STATE)) != state;
    set_text(control(panel, ID_STATUS), title);
    set_text(control(panel, ID_ARTIST), artist);
    set_text(control(panel, ID_STATE), &state);
    if changed {
        repaint(control(panel, CMD_SONG), None);
        // The line above the card shows only while something plays.
        repaint(panel, Some(&rect(CARD)));
    }
    // Without an artist the state moves up under the title.
    let top = if artist.is_empty() { 334 } else { 350 };
    if renamed {
        marquee::start(panel);
    }
    // SAFETY: moves and hides our own controls.
    unsafe {
        // Empty, it would still paint over the state that moved into its place.
        let show = if artist.is_empty() {
            SW_HIDE
        } else {
            SW_SHOWNA
        };
        let _ = ShowWindow(control(panel, ID_ARTIST), show);
        let _ = SetWindowPos(
            control(panel, ID_STATE),
            None,
            px(70),
            px(top),
            px(198),
            px(18),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    set_text(
        control(panel, CMD_TOGGLE),
        lang::t(if playing { lang::STOP } else { lang::PLAY }),
    );
    let percent = if muted {
        lang::t(lang::MUTED).into()
    } else {
        format!("%{volume}")
    };
    if window_text(control(panel, ID_PERCENT)) != percent {
        set_text(control(panel, ID_PERCENT), &percent);
        repaint(control(panel, settings::CMD_MUTE), None);
    }
    let bar = control(panel, ID_VOLUME);
    if send(bar, TBM_GETPOS, 0, 0) != volume as isize {
        send(bar, TBM_SETPOS, 1, volume as isize);
        // Windows redraws only its own, smaller thumb and not the coloured line.
        repaint(bar, None);
    }
}

pub fn refresh_logo(hwnd: HWND) {
    repaint(hwnd, Some(&rect(LOGO)));
}

/// The current station changed, so the highlighted rows did too.
pub fn refresh_lists() {
    let (panel, search) = app(|a| (a.panel, a.search));
    repaint(control(panel, ID_LIST), None);
    repaint(control(search, search::ID_LIST), None);
}

pub fn set_rows(list: HWND, names: &[HSTRING]) {
    send(list, LB_RESETCONTENT, 0, 0);
    for name in names {
        send(list, LB_ADDSTRING, 0, name.as_ptr() as isize);
    }
}

/// Rereads the file each time, so edits made by hand show up at once.
pub fn reload_names() -> Vec<HSTRING> {
    if let Ok(list) = stations::load_groups() {
        app(|a| a.take_list(list));
    }
    app(|a| a.stations.iter().map(|s| HSTRING::from(&s.name)).collect())
}

pub fn fill_list(panel: HWND) {
    let names = reload_names();
    set_rows(control(panel, ID_LIST), &names);
    let (stations, hwnd) = app(|a| (a.stations.clone(), a.hwnd.0 as isize));
    logos::fetch_missing(stations, hwnd);
    select_current();
}

/// Also scrolls the row into view.
pub fn select_current() {
    let row = app(|a| a.stations.iter().position(|s| a.is_current(s)));
    let panel = app(|a| a.panel);
    send(control(panel, ID_LIST), LB_SETCURSEL, row.unwrap_or(0), 0);
}

pub fn hide(hwnd: HWND) {
    // SAFETY: hides our own window.
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

/// Opens the panel above the tray icon, or closes whichever flyout is open.
pub fn toggle() {
    let flyouts = app(|a| a.flyouts());
    // SAFETY: Win32 calls on the UI thread without pointers.
    let was_open = unsafe {
        // The click that got us here has already taken focus from the flyout and hidden it.
        let just_hidden = GetTickCount64().saturating_sub(HIDDEN_AT.get()) < 300;
        just_hidden || flyouts.iter().any(|w| IsWindowVisible(*w).as_bool())
    };
    if was_open {
        flyouts.into_iter().for_each(hide);
    } else if !settings::guide_once() {
        open();
    }
}

pub fn open() {
    let (owner, [panel, others @ ..]) = app(|a| (a.hwnd, a.flyouts()));
    fill_list(panel);
    refresh(panel);
    let list = control(panel, ID_LIST);
    show(owner, panel, list, list);
    marquee::start(panel);
    others.into_iter().for_each(hide);
}

/// Shows a flyout above the tray icon in the current Windows theme.
pub fn show(owner: HWND, panel: HWND, list: HWND, focus: HWND) {
    HOVER.set((HWND::default(), -1));
    apply_theme(panel, Some(list));
    place(owner, panel, HEIGHT, SWP_SHOWWINDOW);
    repaint(panel, None);
    // SAFETY: Win32 calls on the UI thread about our own windows.
    unsafe {
        let _ = SetForegroundWindow(panel);
        let _ = SetFocus(Some(focus));
    }
}

pub fn apply_theme(panel: HWND, list: Option<HWND>) {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        let (theme, dark) = read_theme();
        THEME.set(theme);
        menu_theme(dark);
        let dark_flag = BOOL::from(dark);
        let size = size_of::<BOOL>() as u32;
        let _ = DwmSetWindowAttribute(
            panel,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &raw const dark_flag as _,
            size,
        );
        let style = if dark {
            w!("DarkMode_Explorer")
        } else {
            w!("Explorer")
        };
        if let Some(list) = list {
            let _ = SetWindowTheme(list, style, None);
        }
    }
}

/// Puts a window of the given height above the tray icon.
pub fn place(owner: HWND, panel: HWND, height: i32, flags: SET_WINDOW_POS_FLAGS) {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        let (gap, size) = (px(12), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = SetWindowPos(panel, None, 0, 0, px(WIDTH), px(height), size);
        // In real pixels from here on: when a screen of another scale is plugged in, Windows
        // scales this app's coordinates but not the tray's, and the panel lands mid-screen.
        let own = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut window = RECT::default();
        let _ = GetWindowRect(panel, &mut window);
        let id = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: owner,
            uID: 1,
            ..Default::default()
        };
        let mut anchor = POINT::default();
        match Shell_NotifyIconGetRect(&id) {
            Ok(r) => {
                anchor = POINT {
                    x: (r.left + r.right) / 2,
                    y: (r.top + r.bottom) / 2,
                }
            }
            Err(_) => {
                let _ = GetCursorPos(&mut anchor);
            }
        }
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(
            MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST),
            &mut info,
        );
        let (area, width) = (info.rcWork, window.right - window.left);
        let height = window.bottom - window.top;
        // Clamping to the work area also handles taskbars on the other screen edges.
        let x = (anchor.x - width / 2)
            .min(area.right - width - gap)
            .max(area.left + gap);
        let y = (anchor.y - height)
            .min(area.bottom - height - gap)
            .max(area.top + gap);
        let _ = SetWindowPos(panel, Some(HWND_TOPMOST), x, y, 0, 0, flags | SWP_NOSIZE);
        SetThreadDpiAwarenessContext(own);
    }
}

/// The height of a group's name above its first station.
const HEADING: i32 = 24;

/// How tall the row of a station is.
pub fn measure(item: &mut MEASUREITEMSTRUCT) {
    let headed = app(|a| a.heading(item.itemID as usize).is_some());
    item.itemHeight = px(if headed { 40 + HEADING } else { 40 }) as u32;
}

/// Writes the group's name above its first station; the rest of the row is left for that.
pub fn draw_heading(item: &DRAWITEMSTRUCT) -> DRAWITEMSTRUCT {
    let mut rest = *item;
    if let Some(name) = app(|a| a.heading(item.itemID as usize).map(String::from)) {
        rest.rcItem.top += px(HEADING);
        let (theme, r) = (THEME.get(), item.rcItem);
        let line = RECT {
            bottom: rest.rcItem.top,
            ..r
        };
        fill(item.hDC, &line, theme.back);
        let line = RECT {
            left: r.left + px(8),
            ..line
        };
        let font = FONTS.get().small;
        text(item.hDC, &name, line, font, theme.accent, DT_LEFT);
    }
    rest
}

/// The group whose name is there: `at` is on the screen, `row` what lies under it.
pub fn heading_at(list: HWND, row: usize, at: POINT) -> Option<String> {
    let mut r = RECT::default();
    send(list, LB_GETITEMRECT, row, &raw mut r as isize);
    let below = on_screen(list, 0, r.top + px(HEADING)).y;
    app(|a| a.heading(row).map(String::from)).filter(|_| at.y < below)
}

/// The same for a click on the chosen row.
pub fn clicked_heading(list: HWND) -> Option<(String, POINT)> {
    let row = send(list, LB_GETCURSEL, 0, 0);
    let mut at = POINT::default();
    // SAFETY: the point is a local that outlives the call.
    unsafe {
        let _ = GetCursorPos(&mut at);
    }
    let name = heading_at(list, usize::try_from(row).ok()?, at)?;
    Some((name, at))
}

/// Writes the list anew and shows it wherever it is open.
fn regroup(what: impl FnOnce(&str) -> Option<String>) {
    if let Err(e) = stations::change(what) {
        crate::error_box(&lang::with(lang::FAILED, &e.to_string()));
    }
    let (panel, edit) = app(|a| (a.panel, a.edit));
    fill_list(panel);
    edit::fill_list(edit);
}

/// What can be done with a group; `back` opens the page this was asked on.
pub fn group_menu(hwnd: HWND, at: POINT, group: &str, back: fn()) {
    let names = [lang::RENAME_GROUP, lang::DELETE_GROUP].map(lang::t);
    match settings::menu(hwnd, at, &names, settings::Marks::None) {
        Some(0) => rename_group(group, back),
        Some(_) => regroup(|text| Some(stations::without_group(text, group))),
        None => {}
    }
}

fn rename_group(group: &str, back: fn()) {
    let old = group.to_owned();
    ask::open(lang::GROUP_NAME, group, back, move |name| {
        regroup(|text| stations::renamed_group(text, &old, name));
    });
}

/// The groups a station can go to, and what can be done with its own.
pub fn move_menu(hwnd: HWND, at: POINT, station: &stations::Station, back: fn()) {
    let (groups, now) = app(|a| {
        let row = a.stations.iter().position(|s| s == station);
        let now = row.map_or("", |row| a.group_of(row).0).to_owned();
        let names = a.groups.iter().map(|(name, _)| name.clone());
        (names.collect::<Vec<_>>(), now)
    });
    let name = |name: &String| match name.as_str() {
        "" => lang::t(lang::MAIN_LIST).to_owned(),
        name => name.to_owned(),
    };
    let mut names: Vec<_> = groups.iter().map(name).collect();
    names.push(lang::t(lang::NEW_GROUP).into());
    if !now.is_empty() {
        names.extend([lang::RENAME_GROUP, lang::DELETE_GROUP].map(|t| lang::t(t).into()));
    }
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let marked = groups.iter().position(|g| *g == now).unwrap_or(0);
    let marks = settings::Marks::One(marked);
    let Some(picked) = settings::menu(hwnd, at, &names, marks).filter(|p| *p != marked) else {
        return;
    };
    let station = station.clone();
    let to = move |group: &str| {
        let change = stations::Change::Move(group);
        regroup(|text| stations::edit_text(text, &station, change));
    };
    match picked.checked_sub(groups.len()) {
        None => to(&groups[picked]),
        Some(0) => ask::open(lang::GROUP_NAME, "", back, to),
        Some(1) => rename_group(&now, back),
        Some(_) => regroup(|text| Some(stations::without_group(text, &now))),
    }
}

fn play_selected(panel: HWND) {
    let index = send(control(panel, ID_LIST), LB_GETCURSEL, 0, 0);
    let already_on = app(|a| {
        let picked = usize::try_from(index).ok().and_then(|i| a.stations.get(i));
        picked.is_none_or(|s| a.playing && a.is_current(s))
    });
    if !already_on {
        command(CMD_STATION + index as usize);
    }
}

/// What a station row shows.
pub struct Row {
    pub name: String,
    /// The country code, or the first letter of the name.
    pub badge: String,
    pub current: bool,
    /// A second line, and what stands at the right end.
    pub result: Option<(String, Mark)>,
    /// Drawn pale: an old result while the new ones are on their way.
    pub faded: bool,
    /// Heard to name its songs; shown as a note at the right.
    pub sings: bool,
    /// A picture to stand in the badge's place, when the file is there.
    pub cover: Option<std::path::PathBuf>,
}

pub enum Mark {
    Device,
    /// A station of the search results: not in the list yet, or already there.
    Add,
    Added,
    /// A song of the history, and whether it is a favorite.
    Song(bool),
}

/// One station row, of the list or of the search results.
pub fn draw_row(item: &DRAWITEMSTRUCT, row: Option<Row>, marked: bool) {
    let (theme, fonts, dc) = (THEME.get(), FONTS.get(), item.hDC);
    let mut r = item.rcItem;
    fill(dc, &r, theme.back);
    let Some(row) = row else { return };
    let current = row.current;
    r.bottom -= px(4);
    let focused = item.itemState.0 & (ODS_SELECTED.0 | ODS_FOCUS.0) == ODS_SELECTED.0 | ODS_FOCUS.0;
    let hot = focused || HOVER.get() == (item.hwndItem, item.itemID as i32);
    let color = if marked || hot {
        theme.hover
    } else {
        theme.back
    };
    fill_round(dc, &r, color, px(8));
    if marked {
        let bar = RECT {
            top: r.top + px(10),
            right: r.left + px(3),
            bottom: r.bottom - px(10),
            ..r
        };
        fill_round(dc, &bar, theme.accent, px(3));
    }
    // A badge stands in for the station logo, which would need downloads and decoding.
    let middle = (r.top + r.bottom) / 2;
    let badge = RECT {
        left: r.left + px(8),
        top: middle - px(13),
        right: r.left + px(34),
        bottom: middle + px(13),
    };
    let pictured = row
        .cover
        .is_some_and(|file| logos::draw_file(dc, &file, &badge));
    if !pictured {
        fill_round(dc, &badge, theme.card, px(6));
        let color = if current { theme.accent } else { theme.dim };
        text(dc, &row.badge, badge, fonts.small, color, DT_CENTER);
    }
    r.left += px(44);
    r.right -= px(8);
    let note = |r: &mut RECT| {
        if row.sings {
            let at = RECT {
                left: r.right - px(24),
                ..*r
            };
            text(dc, "\u{E8D6}", at, fonts.icon, theme.accent, DT_CENTER);
            r.right -= px(30);
        }
    };
    let Some((detail, mark)) = row.result else {
        note(&mut r);
        return if current {
            text(dc, &row.name, r, fonts.bold, theme.accent, DT_LEFT)
        } else {
            text(dc, &row.name, r, fonts.text, theme.text, DT_LEFT)
        };
    };
    let ink = if row.faded { theme.dim } else { theme.text };
    let (title, title_ink) = if current && !row.faded {
        (fonts.bold, theme.accent)
    } else {
        (fonts.text, ink)
    };
    let add = RECT {
        left: r.right - px(24),
        ..r
    };
    let (glyph, color) = match mark {
        Mark::Device => ("", ink),
        Mark::Added => ("\u{E73E}", theme.accent),
        Mark::Add => ("\u{E710}", ink),
        Mark::Song(true) => ("\u{EB52}", theme.accent),
        Mark::Song(false) => ("\u{EB51}", ink),
    };
    text(dc, glyph, add, fonts.icon, color, DT_CENTER);
    r.right -= px(30);
    note(&mut r);
    let name = RECT {
        top: r.top + px(2),
        bottom: middle + px(1),
        ..r
    };
    text(dc, &row.name, name, title, title_ink, DT_LEFT);
    let under = RECT {
        top: middle + px(1),
        bottom: r.bottom - px(1),
        ..r
    };
    text(dc, &detail, under, fonts.small, theme.dim, DT_LEFT);
}

/// What stands at the right end of a settings row.
pub enum Value {
    Switch(bool),
    /// Opens a list to pick from.
    Choice(String),
    /// Opens a page, or only says something.
    Text(String),
    /// A sentence or two under the name.
    Words(&'static str),
}

/// One row of a settings card: what is above it, where it sits in the card, and its value.
pub struct Setting {
    pub name: String,
    pub value: Value,
    /// Space above the card, in 96 dpi pixels, and the group's name written there.
    pub above: i32,
    pub heading: &'static str,
    pub first: bool,
    pub last: bool,
}

/// A name on the left and its value on the right, rows of a group joined into one card.
pub fn draw_setting(item: &DRAWITEMSTRUCT, row: Option<&Setting>) {
    let (theme, fonts, dc) = (THEME.get(), FONTS.get(), item.hDC);
    let mut r = item.rcItem;
    fill(dc, &r, theme.back);
    let Some(row) = row else { return };
    let heading = RECT {
        left: r.left + px(2),
        bottom: r.top + px(row.above),
        ..r
    };
    text(dc, row.heading, heading, fonts.small, theme.accent, DT_LEFT);
    r.top += px(row.above);
    let focused = item.itemState.0 & ODS_FOCUS.0 != 0;
    let hot = focused || HOVER.get() == (item.hwndItem, item.itemID as i32);
    let back = if hot { theme.hover } else { theme.card };
    fill_round(dc, &r, back, px(8));
    // Square off the sides that join the rows above and below.
    let corner = px(8);
    if !row.first {
        let top = RECT {
            bottom: r.top + corner,
            ..r
        };
        fill(dc, &top, back);
        let line = RECT {
            bottom: r.top + 1,
            left: r.left + px(12),
            right: r.right - px(12),
            ..r
        };
        fill(dc, &line, theme.back);
    }
    if !row.last {
        let bottom = RECT {
            top: r.bottom - corner,
            ..r
        };
        fill(dc, &bottom, back);
    }
    r.left += px(12);
    r.right -= px(12);
    if let Value::Words(under) = row.value {
        let split = r.top + px(26);
        let name = RECT { bottom: split, ..r };
        text(dc, &row.name, name, fonts.bold, theme.text, DT_LEFT);
        r.top = split;
        return words(dc, under, &mut r, theme.dim, DT_LEFT);
    }
    text(dc, &row.name, r, fonts.text, theme.text, DT_LEFT);
    match &row.value {
        Value::Words(_) => {}
        Value::Switch(on) => {
            let middle = (r.top + r.bottom) / 2;
            let pill = RECT {
                left: r.right - px(36),
                top: middle - px(9),
                right: r.right,
                bottom: middle + px(9),
            };
            let (track, knob, edge) = if *on {
                (theme.accent, theme.on_accent, None)
            } else {
                (back, theme.dim, Some(theme.dim))
            };
            fill_smooth(dc, &pill, track, back, px(18), edge);
            let left = pill.left + px(if *on { 22 } else { 4 });
            let dot = RECT {
                left,
                top: middle - px(5),
                right: left + px(10),
                bottom: middle + px(5),
            };
            fill_smooth(dc, &dot, knob, track, px(10), None);
        }
        Value::Choice(value) => {
            let arrow = RECT {
                left: r.right - px(12),
                ..r
            };
            text(dc, "\u{E70D}", arrow, fonts.chevron, theme.dim, DT_RIGHT);
            r.right -= px(18);
            text(dc, value, r, fonts.small, theme.dim, DT_RIGHT);
        }
        Value::Text(value) => text(dc, value, r, fonts.small, theme.dim, DT_RIGHT),
    }
}

/// The two lines of the "now playing" note.
pub enum Look {
    /// On the card that shows the song: whether it is a favorite.
    Heart(bool),
    /// Shaped like a box to type in, with the glyph beside the text.
    Pill,
    /// One of a few choices; outlined when it is the one in force.
    Choice(bool),
    /// Round; accent for the main one.
    Circle {
        main: bool,
    },
    /// Like a plain one, with its glyph in the accent colour while it is on.
    Mark(bool),
    /// Round, with its glyph in the accent colour.
    Lit,
    Accent,
    Card,
    Plain,
}

/// Shows the glyph, the button's own text, or both.
pub fn draw_button(item: &DRAWITEMSTRUCT, glyph: &str, labelled: bool, look: Look) {
    let (theme, fonts, dc, r) = (THEME.get(), FONTS.get(), item.hDC, item.rcItem);
    let has = |flag: ODS_FLAGS| item.itemState.0 & flag.0 != 0;
    let hot = HOVER.get().0 == item.hwndItem || has(ODS_FOCUS);
    let on_card = matches!(look, Look::Heart(_)) || item.CtlID as usize == devices::PLAY;
    let behind = if on_card { theme.card } else { theme.back };
    fill(dc, &r, behind);
    let (back, color) = match look {
        _ if has(ODS_DISABLED) => (theme.card, theme.dim),
        Look::Accent | Look::Circle { main: true } => (theme.accent, theme.on_accent),
        Look::Heart(true) | Look::Lit => (if hot { theme.hover } else { theme.card }, theme.accent),
        Look::Choice(true) => (theme.hover, theme.accent),
        Look::Mark(true) => (if hot { theme.hover } else { theme.back }, theme.accent),
        _ if hot => (theme.hover, theme.text),
        Look::Card | Look::Heart(false) | Look::Circle { .. } => (theme.card, theme.text),
        Look::Pill => (theme.card, theme.dim),
        Look::Plain | Look::Choice(false) | Look::Mark(false) => (theme.back, theme.text),
    };
    let height = r.bottom - r.top;
    let edge = if hot { theme.accent } else { theme.edge };
    match look {
        Look::Circle { main: true } => fill_smooth(dc, &r, back, behind, height, None),
        Look::Circle { .. } | Look::Lit | Look::Pill => {
            fill_smooth(dc, &r, back, behind, height, Some(edge))
        }
        Look::Choice(on) => fill_smooth(dc, &r, back, behind, height, on.then_some(edge)),
        _ => fill_round(dc, &r, back, px(8)),
    }
    if has(ODS_FOCUS) && !has(ODS_NOFOCUSRECT) {
        // SAFETY: `dc` and the rectangle are valid for this paint message.
        unsafe {
            let _ = DrawFocusRect(dc, &r);
        }
    }
    let label = window_text(item.hwndItem);
    if matches!(look, Look::Pill) {
        let mut inside = RECT {
            left: r.left + px(16),
            right: r.left + px(36),
            ..r
        };
        text(dc, glyph, inside, fonts.icon, color, DT_LEFT);
        inside = RECT {
            left: inside.right + px(4),
            right: r.right - px(8),
            ..r
        };
        return text(dc, &label, inside, fonts.text, color, DT_LEFT);
    }
    match (glyph.is_empty(), labelled) {
        (false, false) => text(dc, glyph, r, fonts.icon, color, DT_CENTER),
        (true, _) => {
            // A long one ends before the round edges.
            let inside = RECT {
                left: r.left + px(10),
                right: r.right - px(10),
                ..r
            };
            text(dc, &label, inside, fonts.text, color, DT_CENTER)
        }
        _ => {
            let middle = (r.left + r.right) / 2;
            let icon = RECT {
                left: middle - px(44),
                right: middle - px(20),
                ..r
            };
            text(dc, glyph, icon, fonts.icon, color, DT_CENTER);
            let rest = RECT {
                left: middle - px(14),
                ..r
            };
            text(dc, &label, rest, fonts.text, color, DT_LEFT);
        }
    }
}

/// The picture on the card, which is also the button that looks the song up: its cover, else the
/// station's logo, else its country.
fn draw_tile(item: &DRAWITEMSTRUCT) {
    let (theme, fonts, dc, r) = (THEME.get(), FONTS.get(), item.hDC, item.rcItem);
    fill(dc, &r, theme.card);
    let (url, badge, playing) = app(|a| {
        let station = a.current.as_ref().or_else(|| a.stations.first());
        let (url, badge) = station.map_or_else(Default::default, |s| (s.url.clone(), a.badge(s)));
        (url, badge, a.playing)
    });
    let song = crate::lock(&crate::SONG).clone();
    let covered = playing
        && !song.is_empty()
        && app(|a| a.settings.details)
        && logos::draw_file(dc, &history::cover_of(&song), &r);
    if !covered && !logos::draw(dc, &url, &r) {
        fill_round(dc, &r, theme.back, px(6));
        text(dc, &badge, r, fonts.big, theme.dim, DT_CENTER);
    }
    if item.itemState.0 & ODS_FOCUS.0 != 0 && item.itemState.0 & ODS_NOFOCUSRECT.0 == 0 {
        // SAFETY: `dc` and the rectangle are valid for this paint message.
        unsafe {
            let _ = DrawFocusRect(dc, &r);
        }
    }
}

/// Whether the mouse is on the title or artist of a song that can be looked up.
fn over_song(panel: HWND) -> bool {
    let mut at = POINT::default();
    // SAFETY: the point is a local; the rest are plain queries about our own windows.
    unsafe {
        IsWindowEnabled(control(panel, CMD_SONG)).as_bool()
            && GetCursorPos(&mut at).is_ok()
            && ScreenToClient(panel, &mut at).as_bool()
            && PtInRect(&rect(SONG_AREA), at).as_bool()
    }
}

fn draw_item(item: &DRAWITEMSTRUCT) {
    match item.CtlID as usize {
        ID_LIST => {
            let row = app(|a| {
                let station = a.stations.get(item.itemID as usize)?;
                Some(Row {
                    name: station.name.clone(),
                    badge: a.badge(station),
                    current: a.is_current(station),
                    result: None,
                    faded: false,
                    sings: titles::sends(&station.url) == Some(true),
                    cover: None,
                })
            });
            draw_row(&draw_heading(item), row, false);
        }
        CMD_TOGGLE => {
            let playing = window_text(item.hwndItem) == lang::t(lang::STOP);
            let glyph = if playing { " " } else { "\u{F5B0}" };
            draw_button(item, glyph, false, Look::Circle { main: true });
            if playing {
                // The icon font has no filled square.
                let r = item.rcItem;
                let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                let square = RECT {
                    left: x - px(6),
                    top: y - px(6),
                    right: x + px(6),
                    bottom: y + px(6),
                };
                fill(item.hDC, &square, THEME.get().on_accent);
            }
        }
        CMD_SEARCH => draw_button(item, "\u{E721}", true, Look::Pill),
        CMD_SMART => {
            let on = app(|a| a.settings.smart_next);
            draw_button(item, "\u{E945}", false, Look::Mark(on))
        }
        CMD_EDIT => draw_button(item, "\u{E70F}", false, Look::Plain),
        CMD_DEVICES => draw_button(item, "\u{E8EA}", false, Look::Plain),
        CMD_SETTINGS => draw_button(item, "\u{E713}", false, Look::Plain),
        settings::CMD_MUTE => {
            let muted = app(|a| a.muted || a.volume == 0);
            let speaker = if muted { "\u{E74F}" } else { "\u{E767}" };
            draw_button(item, speaker, false, Look::Plain)
        }
        CMD_KEEP | CMD_NEVER => draw_button(item, "", true, Look::Choice(true)),
        CMD_HISTORY => draw_button(item, "\u{E81C}", false, Look::Circle { main: false }),
        CMD_SONG => draw_tile(item),
        CMD_LIKE => {
            let liked = window_text(item.hwndItem) == lang::t(lang::DROP_FAVORITE);
            let glyph = if liked { "\u{EB52}" } else { "\u{EB51}" };
            draw_button(item, glyph, false, Look::Heart(liked));
        }
        settings::CMD_PREVIOUS => {
            draw_button(item, "\u{E892}", false, Look::Circle { main: false })
        }
        // Lit while it goes to suggestions.
        settings::CMD_NEXT => {
            let look = if app(|a| a.settings.smart_next) {
                Look::Lit
            } else {
                Look::Circle { main: false }
            };
            draw_button(item, "\u{E893}", false, look)
        }
        CMD_DISCOVER => {
            draw_button(item, " ", false, Look::Circle { main: false });
            // A compass: the button is its case, and these two glyphs are its needle.
            let (theme, font, r) = (THEME.get(), FONTS.get().needle, item.rcItem);
            text(item.hDC, "\u{E812}", r, font, theme.accent, DT_CENTER);
            text(item.hDC, "\u{E813}", r, font, theme.text, DT_CENTER);
        }
        _ => draw_button(item, "", true, Look::Plain),
    }
}

pub fn draw_slider(draw: &NMCUSTOMDRAW) -> u32 {
    if draw.dwDrawStage == CDDS_PREPAINT {
        return CDRF_NOTIFYITEMDRAW;
    }
    let theme = THEME.get();
    match draw.dwItemSpec as u32 {
        TBCD_CHANNEL => {
            let mut thumb = RECT::default();
            send(
                draw.hdr.hwndFrom,
                TBM_GETTHUMBRECT,
                0,
                &raw mut thumb as isize,
            );
            let middle = (draw.rc.top + draw.rc.bottom) / 2;
            let line = RECT {
                top: middle - px(2),
                bottom: middle + px(2),
                ..draw.rc
            };
            fill_round(draw.hdc, &line, theme.edge, px(4));
            fill_round(
                draw.hdc,
                &RECT {
                    right: thumb.right,
                    ..line
                },
                theme.accent,
                px(4),
            );
        }
        TBCD_THUMB => {
            let (x, y) = (
                (draw.rc.left + draw.rc.right) / 2,
                (draw.rc.top + draw.rc.bottom) / 2,
            );
            let r = px(8);
            let dot = RECT {
                left: x - r,
                top: y - r,
                right: x + r,
                bottom: y + r,
            };
            fill_smooth(draw.hdc, &dot, theme.accent, theme.back, 2 * r, None);
        }
        _ => {}
    }
    CDRF_SKIPDEFAULT
}

pub fn draw_card(dc: HDC, r: [i32; 4]) {
    fill_round(dc, &rect(r), THEME.get().card, px(8));
}

/// A rounded box to type in, with a glyph at its left.
pub fn draw_field(dc: HDC, r: [i32; 4], glyph: &str) {
    let (theme, r) = (THEME.get(), rect(r));
    let round = r.bottom - r.top;
    fill_smooth(dc, &r, theme.card, theme.back, round, Some(theme.accent));
    let at = RECT {
        left: r.left + px(16),
        ..r
    };
    text(dc, glyph, at, FONTS.get().icon, theme.text, DT_LEFT);
}

/// The card's background and the colour of one of its lines.
pub fn card_inks(line: HWND) -> (COLORREF, COLORREF) {
    let theme = THEME.get();
    // SAFETY: plain query about our own control.
    let title = unsafe { GetDlgCtrlID(line) } as usize == ID_STATUS;
    (theme.card, if title { theme.text } else { theme.dim })
}

/// Whether Windows is set to show animations.
pub fn animates() -> bool {
    let mut on = BOOL(1);
    // SAFETY: the setting is written into a local BOOL, as this action asks.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&raw mut on as _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    on.as_bool()
}

/// A thin line saying work goes on: a piece of it travels as `at` goes from 0 to 1, or without
/// `at` it stands still. Drawn over itself, so nothing flickers.
pub fn draw_busy(dc: HDC, r: [i32; 4], at: Option<f32>) {
    let theme = THEME.get();
    let track = rect(r);
    fill(dc, &track, theme.card);
    let width = track.right - track.left;
    let part = width / 3;
    let left = match at {
        Some(at) => track.left - part + ((width + part) as f32 * at) as i32,
        None => track.left + part,
    };
    let piece = RECT {
        left: left.max(track.left),
        right: (left + part).min(track.right),
        ..track
    };
    fill(dc, &piece, theme.accent);
}

/// Empty rows in the shape of results, while the first ones are fetched.
pub fn draw_skeleton(dc: HDC, [left, top, right, _]: [i32; 4], row: i32) {
    let color = THEME.get().card;
    for i in 0..5 {
        let y = top + i * row;
        let parts = [
            [left + 8, y + 7, left + 34, y + 33],
            [left + 44, y + 9, right - 90, y + 18],
            [left + 44, y + 24, right - 40, y + 31],
        ];
        for part in parts {
            fill_round(dc, &rect(part), color, px(6));
        }
    }
}

/// The small dim name above a box.
pub fn draw_label(dc: HDC, label: &str, r: [i32; 4]) {
    let color = THEME.get().dim;
    text(dc, label, rect(r), FONTS.get().small, color, DT_LEFT);
}

pub fn draw_title(dc: HDC, title: &str, r: [i32; 4]) {
    let color = THEME.get().text;
    text(dc, title, rect(r), FONTS.get().title, color, DT_LEFT);
}

/// Paints the header every flyout shares, then the rest of the window.
pub fn paint(hwnd: HWND, rest: impl FnOnce(HDC)) {
    // SAFETY: BeginPaint and EndPaint are paired and `ps` outlives both.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        rest(dc);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn paint_panel(dc: HDC) {
    let (theme, fonts) = (THEME.get(), FONTS.get());
    let logo = app(|a| a.logos[a.icon_index()]);
    let r = rect(LOGO);
    // SAFETY: `dc` is valid for this paint message; the icon lives as long as the program.
    unsafe {
        let size = px(LOGO_SIZE);
        let _ = DrawIconEx(dc, r.left, r.top, logo, size, size, 0, None, DI_NORMAL);
    }
    text(dc, "RadioLet", rect(NAME), fonts.big, theme.text, DT_LEFT);
    let card = rect(CARD);
    fill(dc, &card, theme.card);
    if app(|a| a.playing) {
        let line = RECT {
            bottom: card.top + px(2),
            ..card
        };
        fill(dc, &line, theme.accent);
    }
}

/// The row of a list at a point of the screen, or -1.
fn row_at(list: HWND, mut p: POINT) -> i32 {
    // SAFETY: the point is a local that outlives the call.
    unsafe {
        let _ = ScreenToClient(list, &mut p);
    }
    let at = (p.y << 16 | p.x & 0xffff) as isize;
    let hit = send(list, LB_ITEMFROMPOINT, 0, at);
    // The high word is set when the point is below the last row.
    if hit >> 16 == 0 { hit as i32 } else { -1 }
}

/// Where the menu of a `WM_CONTEXTMENU` goes; none when it came from the keyboard.
fn menu_point(lp: LPARAM) -> Option<POINT> {
    (lp.0 != -1).then_some(POINT {
        x: lp.0 as i16 as i32,
        y: (lp.0 >> 16) as i16 as i32,
    })
}

/// The row a right click or the menu key on a list is about, and where its menu goes.
pub fn menu_row(list: HWND, lp: LPARAM) -> Option<(usize, POINT)> {
    if let Some(at) = menu_point(lp) {
        return Some((usize::try_from(row_at(list, at)).ok()?, at));
    }
    let row = usize::try_from(send(list, LB_GETCURSEL, 0, 0)).ok()?;
    let mut r = RECT::default();
    send(list, LB_GETITEMRECT, row, &raw mut r as isize);
    Some((row, on_screen(list, r.left, r.bottom)))
}

fn on_screen(hwnd: HWND, x: i32, y: i32) -> POINT {
    let mut at = POINT { x, y };
    // SAFETY: the point is a local that outlives the call.
    unsafe {
        let _ = ClientToScreen(hwnd, &mut at);
    }
    at
}

/// Offers the link of the station or the song that was asked about.
fn open_menu(panel: HWND, from: HWND, lp: LPARAM) {
    let list = control(panel, ID_LIST);
    if from == list {
        let Some((row, at)) = menu_row(list, lp) else {
            return;
        };
        if menu_point(lp).is_some()
            && let Some(group) = heading_at(list, row, at)
        {
            return group_menu(panel, at, &group, open);
        }
        if let Some(station) = app(|a| a.stations.get(row).cloned()) {
            let mut more = vec![lang::t(lang::MOVE_TO)];
            if app(|a| a.settings.even) {
                more.push(lang::t(lang::LOUDNESS));
            }
            let name = &station.name;
            match share::offer(panel, at, Kind::Station, name, name, &more) {
                Some(0) => move_menu(panel, at, &station, open),
                Some(_) => pick_trim(panel, at, &station.url),
                None => {}
            }
        }
        return;
    }
    let area = rect(SONG_AREA);
    let at = menu_point(lp).unwrap_or_else(|| on_screen(panel, area.left, area.bottom));
    let corner = on_screen(panel, 0, 0);
    let inside = POINT {
        x: at.x - corner.x,
        y: at.y - corner.y,
    };
    // SAFETY: the rectangle is a local that outlives the call.
    let on_song = unsafe { PtInRect(&area, inside) }.as_bool();
    if on_song || from == control(panel, CMD_SONG) {
        let song = lock(&crate::SONG).clone();
        let station = app(|a| a.current.as_ref().map(|s| s.name.clone()));
        let station = station.unwrap_or_default();
        let more = [lang::t(lang::ADD_TO_LIST)];
        if share::offer(panel, at, Kind::Song, &song, &station, &more).is_some() {
            lists::offer(panel, at, open, history::entry(&station, &song));
        }
    }
}

/// The fine adjustment of one station, for when the measured loudness does not feel right.
fn pick_trim(panel: HWND, at: POINT, url: &str) {
    let names = lang::TRIMS.map(lang::t);
    let now = app(|a| a.levels.of(url).trim);
    let now = loudness::TRIMS.iter().position(|trim| *trim == now);
    let marks = settings::Marks::One(now.unwrap_or(2));
    if let Some(picked) = settings::menu(panel, at, &names, marks) {
        app(|a| a.levels.trim(url, loudness::TRIMS[picked]));
        crate::even_out(app(|a| a.hwnd));
    }
}

fn track_hover(child: HWND, panel: HWND) {
    let mut row = -1;
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        if [
            ID_LIST,
            search::ID_LIST,
            edit::ID_LIST,
            settings::ID_LIST,
            history::ID_LIST,
        ]
        .contains(&(GetDlgCtrlID(child) as usize))
        {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            row = row_at(child, p);
        }
    }
    let old = HOVER.replace((child, row));
    if old == (child, row) {
        return;
    }
    for (hwnd, row) in [old, (child, row)] {
        if hwnd == panel || hwnd.is_invalid() {
            continue;
        }
        let mut r = RECT::default();
        if row >= 0 {
            send(hwnd, LB_GETITEMRECT, row as usize, &raw mut r as isize);
            repaint(hwnd, Some(&r));
        } else {
            repaint(hwnd, None);
        }
    }
}

/// Moves the volume to the clicked spot, as the Windows volume slider does; a plain trackbar
/// only steps towards it. The thumb is then under the mouse, so dragging just continues.
extern "system" fn volume_proc(
    bar: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: plain query for our own control's parent.
    let panel = unsafe { GetParent(bar) }.unwrap_or_default();
    if msg == WM_LBUTTONDOWN {
        let x = lp.0 as i16 as i32;
        let (mut track, mut thumb) = (RECT::default(), RECT::default());
        send(bar, TBM_GETCHANNELRECT, 0, &raw mut track as isize);
        send(bar, TBM_GETTHUMBRECT, 0, &raw mut thumb as isize);
        if !(thumb.left..thumb.right).contains(&x) {
            let size = thumb.right - thumb.left;
            let room = (track.right - track.left - size).max(1);
            let volume = ((x - track.left - size / 2) * 100 / room).clamp(0, 100);
            send(bar, TBM_SETPOS, 1, volume as isize);
            send(panel, WM_HSCROLL, TB_THUMBTRACK as usize, bar.0 as isize);
        }
    }
    // SAFETY: forwards the arguments Windows gave this subclass procedure.
    let result = unsafe { DefSubclassProc(bar, msg, wp, lp) };
    if msg == WM_LBUTTONUP {
        // The trackbar skips this after a click past its ends, and the volume would not be saved.
        send(panel, WM_HSCROLL, TB_ENDTRACK as usize, bar.0 as isize);
    }
    result
}

extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wp.0 == marquee::TIMER => marquee::tick(hwnd),
        WM_SETCURSOR => {
            marquee::hover(hwnd);
            if HWND(wp.0 as _) == hwnd && over_song(hwnd) {
                track_hover(hwnd, hwnd);
                // SAFETY: a cursor Windows owns.
                unsafe { SetCursor(LoadCursorW(None, IDC_HAND).ok()) };
                return LRESULT(1);
            }
            return flyout_proc(hwnd, msg, wp, lp);
        }
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            match id {
                // Arrow keys also change the selection; only a mouse click should play it.
                ID_LIST if code == LBN_SELCHANGE && crate::last_message() == WM_LBUTTONUP => {
                    if let Some((group, at)) = clicked_heading(control(hwnd, ID_LIST)) {
                        select_current();
                        group_menu(hwnd, at, &group, open);
                    } else {
                        play_selected(hwnd)
                    }
                }
                // Enter: play the selected row, or press the focused button.
                1 if focus == control(hwnd, ID_LIST) => play_selected(hwnd),
                1 => {
                    send(focus, BM_CLICK, 0, 0);
                }
                // SAFETY: hides our own window.
                2 => unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                },
                CMD_TOGGLE..=CMD_QUIT
                | CMD_DEVICES
                | CMD_SETTINGS
                | CMD_SMART
                | CMD_SONG
                | CMD_LIKE
                | settings::CMD_NEXT
                | settings::CMD_PREVIOUS
                | settings::CMD_MUTE
                | CMD_HISTORY
                | CMD_DISCOVER
                | CMD_KEEP
                | CMD_NEVER
                    if code == BN_CLICKED =>
                {
                    command(id)
                }
                _ => {}
            }
        }
        WM_CONTEXTMENU => open_menu(hwnd, HWND(wp.0 as _), lp),
        // The two lines let the mouse through to the panel.
        WM_LBUTTONUP if over_song(hwnd) => command(CMD_SONG),
        // The wheel sets the volume anywhere on the panel but the list, which scrolls.
        WM_MOUSEWHEEL => {
            send(control(hwnd, ID_VOLUME), msg, wp.0, lp.0);
        }
        WM_HSCROLL => {
            let bar = control(hwnd, ID_VOLUME);
            let volume = send(bar, TBM_GETPOS, 0, 0) as u32;
            // Not on every step of a drag. The wheel sends no TB_ENDTRACK, so do not wait for one.
            let done = (wp.0 & 0xffff) as u32 != TB_THUMBTRACK;
            app(|a| a.set_volume(volume, done));
            set_text(control(hwnd, ID_PERCENT), &format!("%{volume}"));
            repaint(bar, None);
            repaint(control(hwnd, settings::CMD_MUTE), None);
        }
        WM_NOTIFY => {
            // SAFETY: every WM_NOTIFY starts with an NMHDR, and NM_CUSTOMDRAW from a trackbar
            // carries an NMCUSTOMDRAW; both are valid for the duration of the message.
            unsafe {
                let header = &*(lp.0 as *const NMHDR);
                if header.idFrom == ID_VOLUME && header.code == NM_CUSTOMDRAW {
                    return LRESULT(draw_slider(&*(lp.0 as *const NMCUSTOMDRAW)) as isize);
                }
            }
        }
        // SAFETY: WM_MEASUREITEM always carries a valid MEASUREITEMSTRUCT.
        WM_MEASUREITEM => measure(unsafe { &mut *(lp.0 as *mut MEASUREITEMSTRUCT) }),
        // SAFETY: WM_DRAWITEM always carries a valid DRAWITEMSTRUCT.
        WM_DRAWITEM => draw_item(unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) }),
        WM_PAINT => paint(hwnd, paint_panel),
        _ => return flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// Colours, hover and closing, the same for every flyout.
pub fn flyout_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            let (theme, dc) = (THEME.get(), HDC(wp.0 as _));
            // SAFETY: plain query about the control that sent the message.
            let id = unsafe { GetDlgCtrlID(HWND(lp.0 as _)) } as usize;
            let in_card = matches!(msg, WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT)
                && ![
                    ID_PERCENT,
                    ID_VOLUME,
                    edit::ID_STATUS,
                    search::ID_STATUS,
                    history::ID_STATUS,
                    devices::NOTE,
                    devices::HINT,
                ]
                .contains(&id);
            let back = if in_card { theme.card } else { theme.back };
            // SAFETY: the DC is valid for this message; the returned brush is a stock object.
            let color = if [
                ID_ARTIST,
                ID_STATE,
                search::ID_STATUS,
                history::ID_STATUS,
                devices::HINT,
                devices::STATE,
            ]
            .contains(&id)
            {
                theme.dim
            } else {
                theme.text
            };
            return unsafe {
                SetTextColor(dc, color);
                SetBkColor(dc, back);
                SetDCBrushColor(dc, back);
                LRESULT(GetStockObject(DC_BRUSH).0 as isize)
            };
        }
        WM_ERASEBKGND => {
            let mut r = RECT::default();
            // SAFETY: `r` is a local that outlives the call.
            unsafe {
                let _ = GetClientRect(hwnd, &mut r);
            }
            fill(HDC(wp.0 as _), &r, THEME.get().back);
            return LRESULT(1);
        }
        WM_SETCURSOR => {
            track_hover(HWND(wp.0 as _), hwnd);
            // SAFETY: forwards the arguments Windows gave this window procedure.
            return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
        }
        // SAFETY: Win32 calls on the UI thread without pointers.
        WM_ACTIVATE if wp.0 & 0xffff == WA_INACTIVE as usize => unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                HIDDEN_AT.set(GetTickCount64());
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        },
        // SAFETY: hides our own window.
        WM_CLOSE => unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        },
        // SAFETY: forwards the arguments Windows gave this window procedure.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

pub const BUTTON: u32 = WS_TABSTOP.0 | BS_OWNERDRAW as u32;
/// Like `LIST`, but every row says how tall it is.
pub const ROWS: u32 = LIST & !(LBS_OWNERDRAWFIXED as u32) | LBS_OWNERDRAWVARIABLE as u32;
pub const LIST: u32 = WS_TABSTOP.0
    | WS_VSCROLL.0
    | (LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT) as u32;
pub const LABEL: u32 = SS_NOPREFIX | SS_ENDELLIPSIS | SS_CENTERIMAGE;

/// Window class, text, id, style and [left, top, right, bottom].
type ControlSpec = (PCWSTR, PCWSTR, usize, u32, [i32; 4]);

/// A hidden popup window with the panel's size and look.
pub fn create_flyout(
    instance: HINSTANCE,
    class: PCWSTR,
    title: PCWSTR,
    proc: extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    controls: &[ControlSpec],
) -> Result<HWND> {
    let fonts = FONTS.get();
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            style: CS_DROPSHADOW,
            ..Default::default()
        });
        let panel = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_CONTROLPARENT,
            class,
            title,
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            px(WIDTH),
            px(HEIGHT),
            None,
            None,
            Some(instance),
            None,
        )?;
        let round = DWMWCP_ROUND;
        let size = size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32;
        // Windows 10 has no rounded corners and refuses this; square is fine there.
        let _ = DwmSetWindowAttribute(
            panel,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &raw const round as _,
            size,
        );

        for &(kind, name, id, style, [l, t, r, b]) in controls {
            let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style);
            let c = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                kind,
                name,
                style,
                px(l),
                px(t),
                px(r - l),
                px(b - t),
                Some(panel),
                Some(HMENU(id as _)),
                Some(instance),
                None,
            )?;
            send(c, WM_SETFONT, fonts.small.0 as usize, 0);
            if style.0 & LIST == LIST {
                send(c, LB_SETITEMHEIGHT, 0, px(40) as isize);
            }
        }
        Ok(panel)
    }
}

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    let fonts = Fonts {
        text: font(14, 400, w!("Segoe UI")),
        bold: font(14, 600, w!("Segoe UI")),
        small: font(12, 400, w!("Segoe UI")),
        title: font(16, 600, w!("Segoe UI")),
        icon: font(16, 400, w!("Segoe MDL2 Assets")),
        big: font(22, 600, w!("Segoe UI")),
        chevron: font(10, 400, w!("Segoe MDL2 Assets")),
        needle: font(32, 400, w!("Segoe MDL2 Assets")),
    };
    FONTS.set(fonts);
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        });
    }
    let bar = WS_TABSTOP.0 | TBS_NOTICKS | TBS_FIXEDLENGTH | TBS_DOWNISLEFT;
    let panel = create_flyout(
        instance,
        w!("RadioletPanel"),
        w!("Radiolet"),
        panel_proc,
        &[
            (w!("BUTTON"), w!(""), CMD_DEVICES, BUTTON, [168, 8, 200, 40]),
            (w!("BUTTON"), w!(""), CMD_SMART, BUTTON, [204, 8, 236, 40]),
            (w!("BUTTON"), w!(""), CMD_EDIT, BUTTON, [240, 8, 272, 40]),
            (
                w!("BUTTON"),
                w!(""),
                CMD_SETTINGS,
                BUTTON,
                [276, 8, 308, 40],
            ),
            (w!("BUTTON"), w!(""), CMD_SEARCH, BUTTON, [12, 48, 308, 82]),
            (w!("LISTBOX"), w!(""), ID_LIST, ROWS, LIST_AREA),
            (w!("BUTTON"), w!(""), CMD_KEEP, BUTTON, [12, 270, 158, 302]),
            (
                w!("BUTTON"),
                w!(""),
                CMD_NEVER,
                BUTTON,
                [162, 270, 308, 302],
            ),
            (w!("BUTTON"), w!(""), CMD_SONG, BUTTON, TILE),
            (w!("STATIC"), w!(""), ID_STATUS, LABEL, [70, 313, 268, 333]),
            (w!("STATIC"), w!(""), ID_ARTIST, LABEL, [70, 333, 268, 350]),
            (w!("STATIC"), w!(""), ID_STATE, LABEL, [70, 350, 268, 368]),
            (w!("BUTTON"), w!(""), CMD_LIKE, BUTTON, [274, 324, 306, 356]),
            (
                w!("BUTTON"),
                w!(""),
                settings::CMD_MUTE,
                BUTTON,
                [10, 380, 40, 408],
            ),
            (
                w!("msctls_trackbar32"),
                w!(""),
                ID_VOLUME,
                bar,
                [42, 382, 262, 406],
            ),
            (
                w!("STATIC"),
                w!(""),
                ID_PERCENT,
                LABEL | SS_RIGHT,
                [264, 380, 306, 408],
            ),
            (
                w!("BUTTON"),
                w!(""),
                CMD_DISCOVER,
                BUTTON,
                [18, 422, 58, 462],
            ),
            (
                w!("BUTTON"),
                w!(""),
                settings::CMD_PREVIOUS,
                BUTTON,
                [78, 422, 118, 462],
            ),
            (
                w!("BUTTON"),
                w!(""),
                CMD_TOGGLE,
                BUTTON,
                [134, 416, 186, 468],
            ),
            (
                w!("BUTTON"),
                w!(""),
                settings::CMD_NEXT,
                BUTTON,
                [202, 422, 242, 462],
            ),
            (
                w!("BUTTON"),
                w!(""),
                CMD_HISTORY,
                BUTTON,
                [262, 422, 302, 462],
            ),
        ],
    )?;
    set_bold(control(panel, ID_STATUS));
    marquee::attach(panel)?;
    let bar = control(panel, ID_VOLUME);
    setup_slider(bar);
    Ok(panel)
}

pub fn set_bold(line: HWND) {
    send(line, WM_SETFONT, FONTS.get().bold.0 as usize, 0);
}

pub fn setup_slider(bar: HWND) {
    // SAFETY: the procedure is a plain function that lives as long as the program.
    unsafe {
        let _ = SetWindowSubclass(bar, Some(volume_proc), 1, 0);
    }
    send(bar, TBM_SETRANGEMAX, 0, 100);
    send(bar, TBM_SETPAGESIZE, 0, 10);
    send(bar, TBM_SETLINESIZE, 0, 2);
    send(bar, TBM_SETTHUMBLENGTH, px(16) as usize, 0);
}

pub fn relabel(panel: HWND) {
    for (id, text) in [
        (CMD_SEARCH, lang::FIND_STATION),
        (CMD_EDIT, lang::EDIT_LIST),
        (CMD_DEVICES, lang::DEVICES),
        (CMD_SETTINGS, lang::SETTINGS),
        (ID_LIST, lang::STATIONS),
        (settings::CMD_MUTE, lang::MUTE),
        (ID_VOLUME, lang::VOLUME),
        (settings::CMD_PREVIOUS, lang::PREVIOUS),
        (CMD_DISCOVER, lang::DISCOVER),
        (CMD_KEEP, lang::KEEP),
        (CMD_NEVER, lang::NEVER),
        (CMD_HISTORY, lang::HISTORY),
    ] {
        set_text(control(panel, id), lang::t(text));
    }
}

impl App {
    pub fn flyouts(&self) -> [HWND; 7] {
        [
            self.panel,
            self.search,
            self.edit,
            self.options,
            self.history,
            self.ask,
            self.devices,
        ]
    }

    /// The station on air that is not in the list.
    pub fn tried(&self) -> Option<stations::Station> {
        let on = self.current.as_ref().filter(|_| self.playing)?;
        let listed = self.stations.iter().any(|s| s.url == on.url);
        (!listed).then(|| on.clone())
    }

    pub fn is_current(&self, s: &stations::Station) -> bool {
        self.current.as_ref().is_some_and(|c| c.url == s.url)
    }
}
