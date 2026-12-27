//! A shared link the browser hands over as `radiolet:#song=…` or `radiolet:#station=…` (ADR-0012).
//! Any page can send one, so nothing in it is trusted and nothing happens before the answer.
use crate::{
    APP, WM_LINK, app, lang, panel, post, search, settings,
    share::{self, Kind},
};
use std::{
    cell::RefCell,
    hash::{DefaultHasher, Hash, Hasher},
};
use windows::{
    Win32::{Foundation::*, System::DataExchange::COPYDATASTRUCT, UI::WindowsAndMessaging::*},
    core::{HSTRING, PCWSTR, w},
};

const SCHEME: &str = "radiolet:";
/// More than the longest name takes once it is escaped.
const MOST_BYTES: usize = 8192;

thread_local! {
    /// The one that waits for its question, or for the answer.
    static WAITING: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Tells Windows that this exe opens the links. Written at every start, so it follows the exe.
pub fn register() {
    let exe = std::env::current_exe().unwrap_or_default();
    // The end-to-end test's copy is not the app.
    if exe.to_string_lossy().ends_with("-e2e.exe") {
        return;
    }
    let open = HSTRING::from(format!("\"{}\" \"%1\"", exe.display()));
    let key = w!("Software\\Classes\\radiolet");
    settings::write_text(key, PCWSTR::null(), &HSTRING::from("URL:RadioLet"));
    settings::write_text(key, w!("URL Protocol"), &HSTRING::new());
    settings::write_text(
        w!("Software\\Classes\\radiolet\\shell\\open\\command"),
        PCWSTR::null(),
        &open,
    );
}

/// The link this process was started with.
pub fn given() -> Option<String> {
    let first = std::env::args_os().nth(1)?;
    let first = first.to_string_lossy();
    first.starts_with(SCHEME).then(|| first.into_owned())
}

/// Every data folder has a Radiolet of its own, and a link goes to the one with ours.
fn mark() -> usize {
    let mut hash = DefaultHasher::new();
    crate::stations::dir().hash(&mut hash);
    hash.finish() as usize
}

/// Gives the link to the Radiolet that runs already.
pub fn hand_over(link: &str) {
    let data = COPYDATASTRUCT {
        dwData: mark(),
        cbData: link.len() as u32,
        lpData: link.as_ptr() as _,
    };
    let mut after = None;
    // SAFETY: `data` and what it points to outlive each call, which Windows copies for the other side.
    unsafe {
        // The browser's click made this process the one that may come forward.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        while let Ok(hwnd) = FindWindowExW(None, after, APP, None) {
            let (mut taken, at) = (0, LPARAM(&raw const data as isize));
            let (wp, how) = (WPARAM(0), SMTO_ABORTIFHUNG);
            SendMessageTimeoutW(hwnd, WM_COPYDATA, wp, at, how, 3000, Some(&mut taken));
            if taken == 1 {
                return;
            }
            after = Some(hwnd);
        }
    }
}

/// The other side of `hand_over`: keeps the link and answers at once.
pub fn receive(hwnd: HWND, lp: LPARAM) -> bool {
    // SAFETY: WM_COPYDATA carries a valid COPYDATASTRUCT whose bytes live as long as the message.
    let bytes = unsafe {
        let Some(data) = (lp.0 as *const COPYDATASTRUCT).as_ref() else {
            return false;
        };
        let size = data.cbData as usize;
        if data.dwData != mark() || data.lpData.is_null() || !(1..=MOST_BYTES).contains(&size) {
            return false;
        }
        std::slice::from_raw_parts(data.lpData.cast::<u8>(), size)
    };
    greet_later(hwnd, String::from_utf8_lossy(bytes).into_owned());
    true
}

/// While one question is open the next link is dropped.
pub fn greet_later(hwnd: HWND, link: String) {
    WAITING.with_borrow_mut(|waiting| {
        if waiting.is_none() {
            *waiting = Some(link);
            post(hwnd.0 as isize, WM_LINK, 0);
        }
    });
}

/// Says what the link is about and does what it offers after a yes. Must not be called from inside `app()`.
pub fn greet() {
    let link = WAITING.with_borrow(|link| link.clone().unwrap_or_default());
    if let Some((kind, name)) = link.strip_prefix(SCHEME).and_then(share::parse) {
        let listed = app(|a| {
            let mut same = a.stations.iter().filter(|s| s.name == name);
            same.next().filter(|_| same.next().is_none()).cloned()
        });
        let question = match (kind, &listed) {
            (Kind::Song, _) => lang::SHARED_SONG,
            (Kind::Station, Some(_)) => lang::SHARED_STATION,
            (Kind::Station, None) => lang::SHARED_UNKNOWN,
        };
        let text = HSTRING::from(lang::with(question, &name));
        let look = MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND;
        // SAFETY: the strings outlive the call.
        let yes = unsafe { MessageBoxW(None, &text, w!("RadioLet"), look) } == IDYES;
        match (kind, listed) {
            _ if !yes => {}
            (Kind::Song, _) => settings::search_for(name),
            (Kind::Station, Some(station)) => {
                crate::play(station);
                panel::open();
            }
            (Kind::Station, None) => search::open_for(&name),
        }
    }
    WAITING.take();
}
