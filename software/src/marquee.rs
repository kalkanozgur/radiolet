//! A title or artist too long for its line slides to its end once, waits, and comes back with its
//! "…". With animations off nothing moves and a tooltip holds the whole name instead.
use crate::{control, panel};
use std::{cell::Cell, mem::offset_of};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::SystemInformation::GetTickCount64,
        UI::{Controls::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{PWSTR, Result, w},
};

/// The panel's timer.
pub const TIMER: usize = 1;
/// Before moving, and at the end.
const WAIT: u64 = 1500;

thread_local! {
    static START: Cell<Option<u64>> = const { Cell::new(None) };
    static OVER: Cell<bool> = const { Cell::new(false) };
    static TIPS: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

/// How far a line `overflow` pixels too long has slid after `ms`, or `None` when it rests.
/// A long one goes faster, so that no pass moves for more than 4.5 s.
fn slid(ms: u64, overflow: i32, speed: i32) -> Option<i32> {
    if overflow <= 0 {
        return None;
    }
    let travel = (overflow as u64 * 1000 / speed.max(1) as u64).clamp(1, 4500);
    (ms < travel + 2 * WAIT)
        .then(|| (ms.saturating_sub(WAIT).min(travel) * overflow as u64 / travel) as i32)
}

fn lines(panel: HWND) -> [HWND; 2] {
    [panel::ID_STATUS, panel::ID_ARTIST].map(|id| control(panel, id))
}

fn wide(line: HWND) -> Vec<u16> {
    panel::window_text(line).encode_utf16().collect()
}

/// Pixels of the line's text that do not fit.
fn overflow(line: HWND) -> i32 {
    let text = wide(line);
    if text.is_empty() {
        return 0;
    }
    let font = HGDIOBJ(panel::send(line, WM_GETFONT, 0, 0) as _);
    // SAFETY: the DC of our own control, released below; the other pointers are locals.
    unsafe {
        let dc = GetDC(Some(line));
        let old = SelectObject(dc, font);
        let (mut size, mut room) = (SIZE::default(), RECT::default());
        let _ = GetTextExtentPoint32W(dc, &text, &mut size);
        let _ = GetClientRect(line, &mut room);
        SelectObject(dc, old);
        ReleaseDC(Some(line), dc);
        size.cx - room.right
    }
}

fn moved(line: HWND) -> Option<i32> {
    let start = START.get()?;
    // SAFETY: only returns the time.
    let ms = unsafe { GetTickCount64() }.saturating_sub(start);
    slid(ms, overflow(line), panel::px(40))
}

fn stop(panel: HWND) {
    START.set(None);
    // SAFETY: our own timer.
    unsafe {
        let _ = KillTimer(Some(panel), TIMER);
    }
    // Windows draws the text with its "…" again.
    for line in lines(panel) {
        panel::repaint(line, None);
    }
}

/// From the beginning: the panel opened, the text changed or the mouse came over it.
pub fn start(panel: HWND) {
    stop(panel);
    let animates = panel::animates();
    tips(panel, !animates);
    if animates && lines(panel).into_iter().any(|line| overflow(line) > 0) {
        // SAFETY: Win32 calls on the UI thread without pointers.
        unsafe {
            START.set(Some(GetTickCount64()));
            SetTimer(Some(panel), TIMER, 33, None);
        }
    }
}

pub fn tick(panel: HWND) {
    // SAFETY: plain query about our own window.
    let shown = unsafe { IsWindowVisible(panel).as_bool() };
    if !shown || lines(panel).into_iter().all(|line| moved(line).is_none()) {
        return stop(panel);
    }
    for line in lines(panel) {
        // SAFETY: our own control; its paint covers all of it, so nothing is erased first.
        unsafe {
            let _ = InvalidateRect(Some(line), None, false);
        }
    }
}

/// Starts again when the mouse comes over the two lines. The labels let it through to the panel.
pub fn hover(panel: HWND) {
    let mut at = POINT::default();
    let mut over = false;
    // SAFETY: the points are locals that outlive the calls.
    unsafe {
        if GetCursorPos(&mut at).is_ok() && ScreenToClient(panel, &mut at).as_bool() {
            over = PtInRect(&panel::rect([84, 58, 262, 98]), at).as_bool();
        }
    }
    if over && !OVER.replace(over) && START.get().is_none() {
        start(panel);
    }
    OVER.set(over);
}

/// One tooltip for each line that is cut off, when `wanted`.
fn tips(panel: HWND, wanted: bool) {
    if TIPS.get().is_invalid() {
        if !wanted {
            return;
        }
        // SAFETY: a tooltip owned by our panel; no pointers.
        let made = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST,
                TOOLTIPS_CLASSW,
                w!(""),
                WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
                0,
                0,
                0,
                0,
                Some(panel),
                None,
                None,
                None,
            )
        };
        let Ok(made) = made else { return };
        TIPS.set(made);
    }
    for line in lines(panel) {
        let mut text = wide(line);
        text.push(0);
        let mut area = RECT::default();
        // SAFETY: `area` is a local; the two points of a RECT are mapped in place.
        unsafe {
            let _ = GetWindowRect(line, &mut area);
            let corners = std::slice::from_raw_parts_mut((&raw mut area).cast::<POINT>(), 2);
            MapWindowPoints(None, Some(panel), corners);
        }
        let tool = TTTOOLINFOW {
            // Up to the last field, which only the newer common controls know.
            cbSize: offset_of!(TTTOOLINFOW, lpReserved) as u32,
            uFlags: TTF_SUBCLASS,
            hwnd: panel,
            uId: line.0 as usize,
            rect: area,
            lpszText: PWSTR(text.as_mut_ptr()),
            ..Default::default()
        };
        let tool = &raw const tool as isize;
        panel::send(TIPS.get(), TTM_DELTOOLW, 0, tool);
        if wanted && overflow(line) > 0 {
            panel::send(TIPS.get(), TTM_ADDTOOLW, 0, tool);
        }
    }
}

/// Draws the line shifted left, through a bitmap so that it does not flicker.
fn draw(line: HWND, x: i32) {
    let (back, ink) = panel::card_inks(line);
    let mut text = wide(line);
    let font = HGDIOBJ(panel::send(line, WM_GETFONT, 0, 0) as _);
    // SAFETY: BeginPaint and EndPaint are paired; every object made here is deleted here.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(line, &mut ps);
        let mut room = RECT::default();
        let _ = GetClientRect(line, &mut room);
        let memory = CreateCompatibleDC(Some(dc));
        let bitmap = CreateCompatibleBitmap(dc, room.right, room.bottom);
        let old = SelectObject(memory, bitmap.into());
        let brush = CreateSolidBrush(back);
        FillRect(memory, &room, brush);
        let _ = DeleteObject(brush.into());
        let old_font = SelectObject(memory, font);
        SetBkMode(memory, TRANSPARENT);
        SetTextColor(memory, ink);
        let mut r = RECT {
            left: -x,
            right: room.right + overflow(line),
            ..room
        };
        let format = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
        DrawTextW(memory, &mut text, &mut r, format);
        let _ = BitBlt(
            dc,
            0,
            0,
            room.right,
            room.bottom,
            Some(memory),
            0,
            0,
            SRCCOPY,
        );
        SelectObject(memory, old_font);
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        let _ = EndPaint(line, &ps);
    }
}

extern "system" fn line_proc(
    line: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match (
        msg,
        matches!(msg, WM_PAINT | WM_ERASEBKGND).then(|| moved(line)),
    ) {
        (WM_PAINT, Some(Some(x))) => draw(line, x),
        (WM_ERASEBKGND, Some(Some(_))) => return LRESULT(1),
        // SAFETY: forwards the arguments Windows gave this subclass procedure.
        _ => return unsafe { DefSubclassProc(line, msg, wp, lp) },
    }
    LRESULT(0)
}

pub fn attach(panel: HWND) -> Result<()> {
    for line in lines(panel) {
        // SAFETY: the procedure is a plain function that lives as long as the program.
        unsafe { SetWindowSubclass(line, Some(line_proc), 1, 0).ok()? };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_once_and_rests() {
        assert_eq!(slid(0, 0, 40), None);
        assert_eq!(slid(0, 80, 40), Some(0));
        assert_eq!(slid(1500 + 1000, 80, 40), Some(40));
        assert_eq!(slid(1500 + 2000 + 1499, 80, 40), Some(80));
        assert_eq!(slid(1500 + 2000 + 1500, 80, 40), None);
        // Very long: faster, not longer.
        assert_eq!(slid(1500 + 4500, 1000, 40), Some(1000));
    }
}
