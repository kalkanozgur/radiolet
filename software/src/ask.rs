//! A small page that asks for the name of a group or a list.
use crate::{app, control, lang, panel};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::*,
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{Result, w},
};

const ID_SAVE: usize = 1; // IDOK, so Enter triggers it
const ID_BACK: usize = 2; // IDCANCEL, so Esc triggers it
const ID_NAME: usize = 70;
const CARD: [i32; 4] = [12, 56, 308, 88];

struct Question {
    title: lang::Text,
    /// What to do with the name.
    then: Box<dyn FnOnce(&str)>,
    /// Opens the page that asked.
    back: fn(),
}

thread_local! {
    static ASKED: RefCell<Option<Question>> = const { RefCell::new(None) };
}

/// Opens in the place of the page that asks; `then` gets a name that is not empty.
pub fn open(title: lang::Text, name: &str, back: fn(), then: impl FnOnce(&str) + 'static) {
    let (owner, hwnd) = app(|a| (a.hwnd, a.ask));
    let field = control(hwnd, ID_NAME);
    panel::set_text(field, name);
    panel::send(field, EM_SETSEL, 0, -1);
    let then = Box::new(then);
    ASKED.set(Some(Question { title, then, back }));
    panel::show(owner, hwnd, field, field);
}

fn done(hwnd: HWND, save: bool) {
    let name = panel::window_text(control(hwnd, ID_NAME));
    if save && name.trim().is_empty() {
        return;
    }
    if let Some(asked) = ASKED.take() {
        if save {
            (asked.then)(&name);
        }
        (asked.back)();
    }
    panel::hide(hwnd);
}

extern "system" fn ask_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            match id {
                // Enter on the other button lands here too.
                ID_SAVE => done(hwnd, focus != control(hwnd, ID_BACK)),
                ID_BACK if code == BN_CLICKED => done(hwnd, false),
                _ => {}
            }
        }
        WM_DRAWITEM => {
            // SAFETY: WM_DRAWITEM always carries a valid DRAWITEMSTRUCT.
            let item = unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) };
            match item.CtlID as usize {
                ID_SAVE => panel::draw_button(item, "\u{E74E}", true, panel::Look::Accent),
                _ => panel::draw_button(item, "\u{E72B}", false, panel::Look::Plain),
            }
        }
        WM_PAINT => panel::paint(hwnd, |dc| {
            let title = ASKED.with_borrow(|a| a.as_ref().map_or("", |q| lang::t(q.title)));
            panel::draw_title(dc, title, [52, 8, 300, 44]);
            panel::draw_card(dc, CARD);
        }),
        _ => return panel::flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    use panel::BUTTON;
    let [l, t, r, b] = CARD;
    let text = WS_TABSTOP.0 | ES_AUTOHSCROLL as u32;
    let hwnd = panel::create_flyout(
        instance,
        w!("RadioletAsk"),
        w!("Radiolet"),
        ask_proc,
        &[
            (
                w!("EDIT"),
                w!(""),
                ID_NAME,
                text,
                [l + 10, t + 6, r - 10, b - 6],
            ),
            (w!("BUTTON"), w!(""), ID_SAVE, BUTTON, [12, 104, 308, 138]),
            (w!("BUTTON"), w!(""), ID_BACK, BUTTON, [12, 8, 44, 44]),
        ],
    )?;
    panel::send(control(hwnd, ID_NAME), EM_SETLIMITTEXT, 40, 0);
    Ok(hwnd)
}

pub fn relabel(hwnd: HWND) {
    for (id, text) in [(ID_SAVE, lang::SAVE), (ID_BACK, lang::BACK)] {
        panel::set_text(control(hwnd, id), lang::t(text));
    }
}
