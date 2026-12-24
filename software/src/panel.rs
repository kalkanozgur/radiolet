//! The flyout above the tray icon. Native controls, owner-drawn to match the Windows theme,
//! so keyboard use, scrolling and screen reader names come from Windows.
use crate::{
    App, CMD_EDIT, CMD_QUIT, CMD_SEARCH, CMD_SETTINGS, CMD_SONG, CMD_STATION, CMD_TOGGLE, app,
    command, control, edit, search, settings, stations,
};
use std::{cell::Cell, mem::size_of};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Registry::*, SystemInformation::GetTickCount64},
        UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING, PCWSTR, Result, w},
};

const ID_LIST: usize = 30;
const ID_STATUS: usize = 31;
const ID_VOLUME: usize = 32;
const ID_PERCENT: usize = 33;
// Missing from the `windows` crate modules in use.
const TBM_GETPOS: u32 = WM_USER;
const SS_RIGHT: u32 = 0x2;
const SS_NOPREFIX: u32 = 0x80;
const SS_CENTERIMAGE: u32 = 0x200;
const SS_ENDELLIPSIS: u32 = 0x4000;

const WIDTH: i32 = 320;
const HEIGHT: i32 = 480;
const CARD: [i32; 4] = [12, 344, 308, 380];
const SPEAKER: [i32; 4] = [12, 388, 40, 420];
const LOGO: [i32; 4] = [14, 8, 38, 34];

#[derive(Clone, Copy, Default)]
struct Theme {
    back: COLORREF,
    card: COLORREF,
    hover: COLORREF,
    text: COLORREF,
    dim: COLORREF,
    accent: COLORREF,
    on_accent: COLORREF,
}

#[derive(Clone, Copy, Default)]
struct Fonts {
    text: HFONT,
    small: HFONT,
    title: HFONT,
    icon: HFONT,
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

/// Tray and logo colours: stopped, playing, connecting.
pub const STATE_COLORS: [[u8; 3]; 3] = [[130, 130, 130], [30, 160, 90], [240, 140, 20]];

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

fn read_theme() -> (Theme, bool) {
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let dark = registry_dword(key, w!("AppsUseLightTheme")) == Some(0);
    let accent = registry_dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"));
    let accent = accent.unwrap_or(0xD47800) & 0xFF_FFFF;
    let luma = (accent & 255) * 299 + (accent >> 8 & 255) * 587 + (accent >> 16) * 114;
    let common = Theme {
        accent: COLORREF(accent),
        on_accent: if luma > 140_000 {
            rgb(0, 0, 0)
        } else {
            rgb(255, 255, 255)
        },
        ..Default::default()
    };
    let theme = if dark {
        Theme {
            back: rgb(32, 32, 32),
            card: rgb(45, 45, 45),
            hover: rgb(56, 56, 56),
            text: rgb(255, 255, 255),
            dim: rgb(170, 170, 170),
            ..common
        }
    } else {
        Theme {
            back: rgb(243, 243, 243),
            card: rgb(255, 255, 255),
            hover: rgb(229, 229, 229),
            text: rgb(26, 26, 26),
            dim: rgb(95, 95, 95),
            ..common
        }
    };
    (theme, dark)
}

/// System DPI scaling; the manifest declares the app system DPI aware.
fn px(v: i32) -> i32 {
    // SAFETY: the screen DC is released before returning.
    unsafe {
        let screen = GetDC(None);
        let dpi = GetDeviceCaps(Some(screen), LOGPIXELSY);
        ReleaseDC(None, screen);
        v * dpi / 96
    }
}

fn rect([left, top, right, bottom]: [i32; 4]) -> RECT {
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

fn fill(dc: HDC, r: &RECT, color: COLORREF) {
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

fn text(dc: HDC, s: &str, mut r: RECT, font: HFONT, color: COLORREF, align: DRAW_TEXT_FORMAT) {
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

/// Brings the panel in line with the player. Must not be called from inside `app()`.
pub fn refresh(panel: HWND) {
    let (status, playing, volume, muted, searches) = app(|a| {
        (
            a.status(),
            a.playing,
            a.volume,
            a.muted,
            a.settings.searches(),
        )
    });
    let song = playing && searches && !crate::lock(&crate::SONG).is_empty();
    // SAFETY: shows or hides our own control.
    unsafe {
        let show = if song { SW_SHOWNA } else { SW_HIDE };
        let _ = ShowWindow(control(panel, CMD_SONG), show);
    }
    set_text(
        control(panel, ID_STATUS),
        status.lines().next().unwrap_or_default(),
    );
    set_text(
        control(panel, CMD_TOGGLE),
        if playing { "Durdur" } else { "Çal" },
    );
    let percent = if muted {
        "Sessiz".into()
    } else {
        format!("%{volume}")
    };
    if window_text(control(panel, ID_PERCENT)) != percent {
        set_text(control(panel, ID_PERCENT), &percent);
        repaint(panel, Some(&rect(SPEAKER)));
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
    if let Ok(list) = stations::load() {
        app(|a| a.stations = list);
    }
    app(|a| a.stations.iter().map(|s| HSTRING::from(&s.name)).collect())
}

fn fill_list(panel: HWND) {
    let names = reload_names();
    set_rows(control(panel, ID_LIST), &names);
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
    } else {
        open();
    }
}

pub fn open() {
    let (owner, [panel, others @ ..]) = app(|a| (a.hwnd, a.flyouts()));
    fill_list(panel);
    refresh(panel);
    let list = control(panel, ID_LIST);
    show(owner, panel, list, list);
    others.into_iter().for_each(hide);
}

/// Shows a flyout above the tray icon in the current Windows theme.
pub fn show(owner: HWND, panel: HWND, list: HWND, focus: HWND) {
    HOVER.set((HWND::default(), -1));
    hide(app(|a| a.popup));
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
        let (area, gap, width, height) = (info.rcWork, px(12), px(WIDTH), px(height));
        // Clamping to the work area also handles taskbars on the other screen edges.
        let x = (anchor.x - width / 2)
            .min(area.right - width - gap)
            .max(area.left + gap);
        let y = (anchor.y - height)
            .min(area.bottom - height - gap)
            .max(area.top + gap);
        let _ = SetWindowPos(panel, Some(HWND_TOPMOST), x, y, width, height, flags);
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

/// One station row. `row` is its text and whether that station is the current one.
pub fn draw_row(item: &DRAWITEMSTRUCT, row: Option<(String, bool)>, marked: bool) {
    let (theme, fonts, dc) = (THEME.get(), FONTS.get(), item.hDC);
    let mut r = item.rcItem;
    fill(dc, &r, theme.back);
    let Some((name, current)) = row else { return };
    r.bottom -= px(4);
    let focused = item.itemState.0 & (ODS_SELECTED.0 | ODS_FOCUS.0) == ODS_SELECTED.0 | ODS_FOCUS.0;
    let color = if current {
        theme.accent
    } else if marked || focused || HOVER.get() == (item.hwndItem, item.itemID as i32) {
        theme.hover
    } else {
        theme.back
    };
    fill_round(dc, &r, color, px(8));
    if marked && !current {
        let bar = RECT {
            top: r.top + px(10),
            right: r.left + px(3),
            bottom: r.bottom - px(10),
            ..r
        };
        fill_round(dc, &bar, theme.accent, px(3));
    }
    let foreground = if current { theme.on_accent } else { theme.text };
    // A letter badge stands in for the station logo, which would need downloads and decoding.
    let badge = RECT {
        left: r.left + px(8),
        top: r.top + px(5),
        right: r.left + px(34),
        bottom: r.bottom - px(5),
    };
    let (badge_back, badge_text) = if current {
        (theme.on_accent, theme.accent)
    } else {
        (theme.card, theme.dim)
    };
    fill_round(dc, &badge, badge_back, px(6));
    let letter = name.chars().next().unwrap_or(' ').to_string();
    text(dc, &letter, badge, fonts.small, badge_text, DT_CENTER);
    r.left += px(44);
    r.right -= px(8);
    text(dc, &name, r, fonts.text, foreground, DT_LEFT);
}

/// A name on the left and its value on the right.
pub fn draw_setting(item: &DRAWITEMSTRUCT, row: Option<&(String, String)>) {
    let (theme, fonts, dc) = (THEME.get(), FONTS.get(), item.hDC);
    let mut r = item.rcItem;
    fill(dc, &r, theme.back);
    let Some((name, value)) = row else { return };
    r.bottom -= px(4);
    let focused = item.itemState.0 & ODS_FOCUS.0 != 0;
    let hot = focused || HOVER.get() == (item.hwndItem, item.itemID as i32);
    fill_round(dc, &r, if hot { theme.hover } else { theme.card }, px(8));
    r.left += px(12);
    r.right -= px(12);
    text(dc, name, r, fonts.text, theme.text, DT_LEFT);
    text(dc, value, r, fonts.small, theme.dim, DT_RIGHT);
}

/// The two lines of the "now playing" note.
pub fn draw_note(dc: HDC, song: &str, station: &str) {
    let (theme, fonts) = (THEME.get(), FONTS.get());
    text(
        dc,
        "\u{E8D6}",
        rect([12, 8, 44, 64]),
        fonts.icon,
        theme.accent,
        DT_CENTER,
    );
    text(
        dc,
        song,
        rect([52, 12, 308, 36]),
        fonts.text,
        theme.text,
        DT_LEFT,
    );
    text(
        dc,
        station,
        rect([52, 36, 308, 58]),
        fonts.small,
        theme.dim,
        DT_LEFT,
    );
}

pub enum Look {
    /// On the card that shows the song.
    OnCard,
    Accent,
    Card,
    Plain,
}

/// Shows the glyph, the button's own text, or both.
pub fn draw_button(item: &DRAWITEMSTRUCT, glyph: &str, labelled: bool, look: Look) {
    let (theme, fonts, dc, r) = (THEME.get(), FONTS.get(), item.hDC, item.rcItem);
    let has = |flag: ODS_FLAGS| item.itemState.0 & flag.0 != 0;
    let hot = HOVER.get().0 == item.hwndItem || has(ODS_FOCUS);
    let on_card = matches!(look, Look::OnCard);
    fill(dc, &r, if on_card { theme.card } else { theme.back });
    let (back, color) = match look {
        Look::Accent => (theme.accent, theme.on_accent),
        _ if hot => (theme.hover, theme.text),
        Look::Card | Look::OnCard => (theme.card, theme.text),
        Look::Plain => (theme.back, theme.text),
    };
    fill_round(dc, &r, back, px(8));
    if has(ODS_FOCUS) && !has(ODS_NOFOCUSRECT) {
        // SAFETY: `dc` and the rectangle are valid for this paint message.
        unsafe {
            let _ = DrawFocusRect(dc, &r);
        }
    }
    let label = window_text(item.hwndItem);
    match (glyph.is_empty(), labelled) {
        (false, false) => text(dc, glyph, r, fonts.icon, color, DT_CENTER),
        (true, _) => text(dc, &label, r, fonts.text, color, DT_CENTER),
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

fn draw_item(item: &DRAWITEMSTRUCT) {
    match item.CtlID as usize {
        ID_LIST => {
            let row = app(|a| {
                let station = a.stations.get(item.itemID as usize)?;
                Some((station.name.clone(), a.is_current(station)))
            });
            draw_row(item, row, false);
        }
        CMD_TOGGLE => {
            let playing = window_text(item.hwndItem) == "Durdur";
            let glyph = if playing { "\u{E71A}" } else { "\u{E768}" };
            draw_button(item, glyph, true, Look::Accent);
        }
        CMD_SEARCH => draw_button(item, "\u{E710}", true, Look::Card),
        CMD_EDIT => draw_button(item, "\u{E70F}", false, Look::Plain),
        CMD_SETTINGS => draw_button(item, "\u{E713}", false, Look::Plain),
        CMD_SONG => draw_button(item, "\u{E721}", false, Look::OnCard),
        settings::CMD_PREVIOUS => draw_button(item, "\u{E892}", false, Look::Card),
        settings::CMD_NEXT => draw_button(item, "\u{E893}", false, Look::Card),
        _ => draw_button(item, "", true, Look::Plain),
    }
}

fn draw_slider(draw: &NMCUSTOMDRAW) -> u32 {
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
            fill_round(draw.hdc, &line, theme.dim, px(4));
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
            fill_round(draw.hdc, &dot, theme.accent, 2 * r);
        }
        _ => {}
    }
    CDRF_SKIPDEFAULT
}

pub fn draw_card(dc: HDC, r: [i32; 4]) {
    fill_round(dc, &rect(r), THEME.get().card, px(8));
}

pub fn draw_title(dc: HDC, title: &str, r: [i32; 4]) {
    let color = THEME.get().text;
    text(dc, title, rect(r), FONTS.get().title, color, DT_LEFT);
}

/// Paints the header every flyout shares, then the rest of the window.
pub fn paint(hwnd: HWND, rest: impl FnOnce(HDC)) {
    let (theme, fonts) = (THEME.get(), FONTS.get());
    let [r, g, b] = STATE_COLORS[app(|a| a.icon_index())].map(u32::from);
    let name = rect([44, 8, 300, 34]);
    // SAFETY: BeginPaint and EndPaint are paired and `ps` outlives both.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        text(
            dc,
            "\u{EC05}",
            rect(LOGO),
            fonts.icon,
            rgb(r, g, b),
            DT_CENTER,
        );
        text(dc, "Radiolet", name, fonts.small, theme.text, DT_LEFT);
        rest(dc);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn paint_panel(dc: HDC) {
    let (theme, icon) = (THEME.get(), FONTS.get().icon);
    draw_title(dc, "İstasyonlar", [14, 82, 300, 108]);
    draw_card(dc, CARD);
    let note = rect([CARD[0] + 8, CARD[1], CARD[0] + 32, CARD[3]]);
    text(dc, "\u{E8D6}", note, icon, theme.dim, DT_CENTER);
    let muted = app(|a| a.muted || a.volume == 0);
    let speaker = if muted { "\u{E74F}" } else { "\u{E767}" };
    text(dc, speaker, rect(SPEAKER), icon, theme.text, DT_CENTER);
}

fn track_hover(child: HWND, panel: HWND) {
    let mut row = -1;
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        if [ID_LIST, search::ID_LIST, edit::ID_LIST, settings::ID_LIST]
            .contains(&(GetDlgCtrlID(child) as usize))
        {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(child, &mut p);
            let hit = send(
                child,
                LB_ITEMFROMPOINT,
                0,
                (p.y << 16 | p.x & 0xffff) as isize,
            );
            // The high word is set when the point is below the last row.
            row = if hit >> 16 == 0 { hit as i32 } else { -1 };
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
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            match id {
                // Arrow keys also change the selection; only a mouse click should play it.
                ID_LIST if code == LBN_SELCHANGE && crate::last_message() == WM_LBUTTONUP => {
                    play_selected(hwnd)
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
                | CMD_SETTINGS
                | CMD_SONG
                | settings::CMD_NEXT
                | settings::CMD_PREVIOUS
                    if code == BN_CLICKED =>
                {
                    command(id)
                }
                _ => {}
            }
        }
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
            repaint(hwnd, Some(&rect(SPEAKER)));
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
                && ![ID_PERCENT, ID_VOLUME, edit::ID_STATUS].contains(&id);
            let back = if in_card { theme.card } else { theme.back };
            // SAFETY: the DC is valid for this message; the returned brush is a stock object.
            return unsafe {
                SetTextColor(dc, theme.text);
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
        small: font(12, 400, w!("Segoe UI")),
        title: font(16, 600, w!("Segoe UI")),
        icon: font(16, 400, w!("Segoe MDL2 Assets")),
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
            (
                w!("BUTTON"),
                w!("İstasyon"),
                CMD_SEARCH,
                BUTTON,
                [12, 42, 124, 74],
            ),
            (
                w!("BUTTON"),
                w!("Listeyi düzenle"),
                CMD_EDIT,
                BUTTON,
                [230, 42, 266, 74],
            ),
            (
                w!("BUTTON"),
                w!("Ayarlar"),
                CMD_SETTINGS,
                BUTTON,
                [272, 42, 308, 74],
            ),
            (
                w!("BUTTON"),
                w!("Şarkıyı ara"),
                CMD_SONG,
                BUTTON,
                [272, CARD[1] + 3, 304, CARD[3] - 3],
            ),
            (
                w!("LISTBOX"),
                w!("İstasyonlar"),
                ID_LIST,
                LIST,
                [12, 112, 308, 336],
            ),
            (
                w!("STATIC"),
                w!(""),
                ID_STATUS,
                LABEL,
                [CARD[0] + 38, CARD[1] + 4, CARD[2] - 38, CARD[3] - 4],
            ),
            (
                w!("msctls_trackbar32"),
                w!("Ses"),
                ID_VOLUME,
                bar,
                [42, 395, 264, 419],
            ),
            (
                w!("STATIC"),
                w!(""),
                ID_PERCENT,
                LABEL | SS_RIGHT,
                [266, 390, 306, 418],
            ),
            (
                w!("BUTTON"),
                w!("Önceki istasyon"),
                settings::CMD_PREVIOUS,
                BUTTON,
                [12, 432, 48, 466],
            ),
            (
                w!("BUTTON"),
                w!("Çal"),
                CMD_TOGGLE,
                BUTTON,
                [54, 432, 182, 466],
            ),
            (
                w!("BUTTON"),
                w!("Sonraki istasyon"),
                settings::CMD_NEXT,
                BUTTON,
                [188, 432, 224, 466],
            ),
            (
                w!("BUTTON"),
                w!("Çıkış"),
                CMD_QUIT,
                BUTTON,
                [236, 432, 308, 466],
            ),
        ],
    )?;
    let bar = control(panel, ID_VOLUME);
    // SAFETY: the procedure is a plain function that lives as long as the program.
    unsafe {
        let _ = SetWindowSubclass(bar, Some(volume_proc), 1, 0);
    }
    send(bar, TBM_SETRANGEMAX, 0, 100);
    send(bar, TBM_SETPAGESIZE, 0, 10);
    send(bar, TBM_SETLINESIZE, 0, 2);
    send(bar, TBM_SETTHUMBLENGTH, px(16) as usize, 0);
    Ok(panel)
}

impl App {
    pub fn flyouts(&self) -> [HWND; 4] {
        [self.panel, self.search, self.edit, self.options]
    }

    pub fn is_current(&self, s: &stations::Station) -> bool {
        self.current.as_ref().is_some_and(|c| c.url == s.url)
    }
}
