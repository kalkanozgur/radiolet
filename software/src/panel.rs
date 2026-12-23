//! The flyout above the tray icon. Native controls, owner-drawn to match the Windows theme,
//! so keyboard use, scrolling and screen reader names come from Windows.
use crate::{
    App, CMD_EDIT, CMD_QUIT, CMD_SEARCH, CMD_STATION, CMD_TOGGLE, app, command, control, stations,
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
pub fn px(v: i32) -> i32 {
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

pub fn font(size: i32, weight: i32, face: PCWSTR) -> HFONT {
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

fn send(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    // SAFETY: callers pass either plain numbers or pointers to locals that outlive the call.
    unsafe { SendMessageW(hwnd, msg, Some(WPARAM(wp)), Some(LPARAM(lp))).0 }
}

fn window_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 300];
    // SAFETY: the buffer is a local slice with its real length.
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..len])
}

/// Skips unchanged text, so the 2 Hz blink does not make the label flicker.
fn set_text(hwnd: HWND, s: &str) {
    if window_text(hwnd) != s {
        // SAFETY: the string outlives the call.
        unsafe {
            let _ = SetWindowTextW(hwnd, &HSTRING::from(s));
        }
    }
}

fn repaint(hwnd: HWND, r: Option<&RECT>) {
    // SAFETY: `r` is a reference that outlives the call.
    unsafe {
        let _ = InvalidateRect(Some(hwnd), r.map(|r| r as *const _), true);
    }
}

/// Brings the panel in line with the player. Must not be called from inside `app()`.
pub fn refresh(panel: HWND) {
    let (status, playing, volume) = app(|a| (a.status(), a.playing, a.volume));
    set_text(
        control(panel, ID_STATUS),
        status.lines().next().unwrap_or_default(),
    );
    set_text(
        control(panel, CMD_TOGGLE),
        if playing { "Durdur" } else { "Çal" },
    );
    set_text(control(panel, ID_PERCENT), &format!("%{volume}"));
    let bar = control(panel, ID_VOLUME);
    if send(bar, TBM_GETPOS, 0, 0) != volume as isize {
        send(bar, TBM_SETPOS, 1, volume as isize);
    }
    repaint(panel, Some(&rect(LOGO)));
}

/// The current station changed, so the highlighted row did too.
pub fn refresh_list(panel: HWND) {
    repaint(control(panel, ID_LIST), None);
}

fn fill_list(panel: HWND) {
    // Reread each time so edits made in Notepad show up at once.
    if let Ok(list) = stations::load() {
        app(|a| a.stations = list);
    }
    let (names, current) = app(|a| {
        let names: Vec<_> = a.stations.iter().map(|s| HSTRING::from(&s.name)).collect();
        (names, a.stations.iter().position(|s| a.is_current(s)))
    });
    let list = control(panel, ID_LIST);
    send(list, LB_RESETCONTENT, 0, 0);
    for name in &names {
        send(list, LB_ADDSTRING, 0, name.as_ptr() as isize);
    }
    send(list, LB_SETCURSEL, current.unwrap_or(0), 0);
}

/// Opens the panel above the tray icon, or closes it when it is open.
pub fn toggle(owner: HWND, panel: HWND) {
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        // The click that got us here has already taken focus from the panel and hidden it.
        let just_hidden = GetTickCount64().saturating_sub(HIDDEN_AT.get()) < 300;
        if IsWindowVisible(panel).as_bool() || just_hidden {
            let _ = ShowWindow(panel, SW_HIDE);
            return;
        }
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
        let _ = SetWindowTheme(control(panel, ID_LIST), style, None);
        fill_list(panel);
        refresh(panel);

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
        let (area, gap, width, height) = (info.rcWork, px(12), px(WIDTH), px(HEIGHT));
        // Clamping to the work area also handles taskbars on the other screen edges.
        let x = (anchor.x - width / 2)
            .min(area.right - width - gap)
            .max(area.left + gap);
        let y = (anchor.y - height)
            .min(area.bottom - height - gap)
            .max(area.top + gap);
        let _ = SetWindowPos(
            panel,
            Some(HWND_TOPMOST),
            x,
            y,
            width,
            height,
            SWP_SHOWWINDOW,
        );
        repaint(panel, None);
        let _ = SetForegroundWindow(panel);
        let _ = SetFocus(Some(control(panel, ID_LIST)));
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

fn draw_item(item: &DRAWITEMSTRUCT) {
    let (theme, fonts, dc) = (THEME.get(), FONTS.get(), item.hDC);
    let (id, mut r) = (item.CtlID as usize, item.rcItem);
    let hover = HOVER.get();
    let has = |flag: ODS_FLAGS| item.itemState.0 & flag.0 != 0;
    if id == ID_LIST {
        fill(dc, &r, theme.back);
        if item.itemID == u32::MAX {
            return;
        }
        let index = item.itemID as usize;
        let Some((name, current)) = app(|a| {
            a.stations
                .get(index)
                .map(|s| (s.name.clone(), a.is_current(s)))
        }) else {
            return;
        };
        r.bottom -= px(4);
        let focused = has(ODS_SELECTED) && has(ODS_FOCUS);
        let color = if current {
            theme.accent
        } else if focused || hover == (item.hwndItem, index as i32) {
            theme.hover
        } else {
            theme.back
        };
        fill_round(dc, &r, color, px(8));
        let foreground = if current { theme.on_accent } else { theme.text };
        // A letter badge stands in for the station logo, which would need downloads and decoding.
        let badge = RECT {
            left: r.left + px(8),
            top: r.top + px(5),
            right: r.left + px(34),
            bottom: r.bottom - px(5),
        };
        fill_round(
            dc,
            &badge,
            if current { theme.on_accent } else { theme.card },
            px(6),
        );
        let letter = name.chars().next().unwrap_or(' ').to_string();
        text(
            dc,
            &letter,
            badge,
            fonts.small,
            if current { theme.accent } else { theme.dim },
            DT_CENTER,
        );
        r.left += px(44);
        r.right -= px(8);
        return text(dc, &name, r, fonts.text, foreground, DT_LEFT);
    }

    let hot = hover.0 == item.hwndItem || has(ODS_FOCUS);
    fill(dc, &r, theme.back);
    let label = window_text(item.hwndItem);
    let (glyph, back, color) = match id {
        CMD_TOGGLE => {
            let playing = label == "Durdur";
            (
                if playing { "\u{E71A}" } else { "\u{E768}" },
                theme.accent,
                theme.on_accent,
            )
        }
        CMD_SEARCH => (
            "\u{E710}",
            if hot { theme.hover } else { theme.card },
            theme.text,
        ),
        CMD_EDIT => (
            "\u{E70F}",
            if hot { theme.hover } else { theme.back },
            theme.text,
        ),
        _ => ("", if hot { theme.hover } else { theme.back }, theme.text),
    };
    fill_round(dc, &r, back, px(8));
    if has(ODS_FOCUS) && !has(ODS_NOFOCUSRECT) {
        // SAFETY: `dc` and the rectangle are valid for this paint message.
        unsafe {
            let _ = DrawFocusRect(dc, &r);
        }
    }
    match id {
        CMD_EDIT => text(dc, glyph, r, fonts.icon, color, DT_CENTER),
        CMD_QUIT => text(dc, &label, r, fonts.text, color, DT_CENTER),
        _ => {
            let middle = (r.left + r.right) / 2;
            let icon = RECT {
                left: middle - px(44),
                right: middle - px(20),
                ..r
            };
            text(dc, glyph, icon, fonts.icon, color, DT_CENTER);
            text(
                dc,
                &label,
                RECT {
                    left: middle - px(14),
                    ..r
                },
                fonts.text,
                color,
                DT_LEFT,
            );
        }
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

fn paint(hwnd: HWND) {
    let (theme, fonts) = (THEME.get(), FONTS.get());
    let (state, volume) = app(|a| (a.icon_index(), a.volume));
    // SAFETY: BeginPaint and EndPaint are paired and `ps` outlives both.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let [r, g, b] = STATE_COLORS[state].map(u32::from);
        text(
            dc,
            "\u{EC05}",
            rect(LOGO),
            fonts.icon,
            rgb(r, g, b),
            DT_CENTER,
        );
        text(
            dc,
            "Radiolet",
            rect([44, 8, 300, 34]),
            fonts.small,
            theme.text,
            DT_LEFT,
        );
        text(
            dc,
            "İstasyonlar",
            rect([14, 82, 300, 108]),
            fonts.title,
            theme.text,
            DT_LEFT,
        );
        fill_round(dc, &rect(CARD), theme.card, px(8));
        let note = rect([CARD[0] + 8, CARD[1], CARD[0] + 32, CARD[3]]);
        text(dc, "\u{E8D6}", note, fonts.icon, theme.dim, DT_CENTER);
        let speaker = if volume == 0 { "\u{E74F}" } else { "\u{E767}" };
        text(
            dc,
            speaker,
            rect(SPEAKER),
            fonts.icon,
            theme.text,
            DT_CENTER,
        );
        let _ = EndPaint(hwnd, &ps);
    }
}

fn track_hover(child: HWND, panel: HWND) {
    let mut row = -1;
    // SAFETY: Win32 calls on the UI thread; pointers are to locals that outlive each call.
    unsafe {
        if child == control(panel, ID_LIST) {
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
                CMD_TOGGLE..=CMD_QUIT if code == BN_CLICKED => command(id),
                _ => {}
            }
        }
        WM_HSCROLL => {
            let bar = control(hwnd, ID_VOLUME);
            let volume = send(bar, TBM_GETPOS, 0, 0) as u32;
            // Write the setting once, when the drag or key press ends.
            let done = (wp.0 & 0xffff) as u32 == TB_ENDTRACK;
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
        WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            let (theme, dc) = (THEME.get(), HDC(wp.0 as _));
            let in_card = HWND(lp.0 as _) == control(hwnd, ID_STATUS);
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
        WM_PAINT => paint(hwnd),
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
        let class = w!("RadioletPanel");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(panel_proc),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            style: CS_DROPSHADOW,
            ..Default::default()
        });
        let panel = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_CONTROLPARENT,
            class,
            w!("Radiolet"),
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

        let button = WS_TABSTOP.0 | BS_OWNERDRAW as u32;
        let list = WS_TABSTOP.0
            | WS_VSCROLL.0
            | (LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT) as u32;
        let label = SS_NOPREFIX | SS_ENDELLIPSIS | SS_CENTERIMAGE;
        let bar = WS_TABSTOP.0 | TBS_NOTICKS | TBS_FIXEDLENGTH;
        for (kind, name, id, style, [l, t, r, b]) in [
            (
                w!("BUTTON"),
                w!("İstasyon"),
                CMD_SEARCH,
                button,
                [12, 42, 124, 74],
            ),
            (
                w!("BUTTON"),
                w!("Listeyi düzenle"),
                CMD_EDIT,
                button,
                [272, 42, 308, 74],
            ),
            (
                w!("LISTBOX"),
                w!("İstasyonlar"),
                ID_LIST,
                list,
                [12, 112, 308, 336],
            ),
            (
                w!("STATIC"),
                w!(""),
                ID_STATUS,
                label,
                [CARD[0] + 38, CARD[1] + 4, CARD[2] - 8, CARD[3] - 4],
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
                label | SS_RIGHT,
                [266, 390, 306, 418],
            ),
            (
                w!("BUTTON"),
                w!("Çal"),
                CMD_TOGGLE,
                button,
                [12, 432, 224, 466],
            ),
            (
                w!("BUTTON"),
                w!("Çıkış"),
                CMD_QUIT,
                button,
                [236, 432, 308, 466],
            ),
        ] {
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
        }
        send(
            control(panel, ID_LIST),
            LB_SETITEMHEIGHT,
            0,
            px(40) as isize,
        );
        let bar = control(panel, ID_VOLUME);
        send(bar, TBM_SETRANGEMAX, 0, 100);
        send(bar, TBM_SETPAGESIZE, 0, 10);
        send(bar, TBM_SETLINESIZE, 0, 2);
        send(bar, TBM_SETTHUMBLENGTH, px(16) as usize, 0);
        Ok(panel)
    }
}

impl App {
    pub fn is_current(&self, s: &stations::Station) -> bool {
        self.current.as_ref().is_some_and(|c| c.url == s.url)
    }
}
