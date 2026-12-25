//! The Windows notification: the song changed, or a new version is out. Windows draws it, keeps
//! it while the mouse is over it and gives it its close button.
use crate::{app, art, lang, lock, panel, settings, stations};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};
use windows::{
    Data::Xml::Dom::{XmlDocument, XmlElement},
    Foundation::{DateTime, IReference, PropertyValue, TypedEventHandler},
    UI::Notifications::*,
    Win32::{
        Foundation::HWND,
        System::{Registry::*, SystemInformation::GetSystemTimeAsFileTime},
        UI::WindowsAndMessaging::IsWindowVisible,
    },
    core::{HSTRING, IInspectable, Interface, Result, h, w},
};

/// Under this name Windows knows the app's notifications, one of which is kept at a time.
const APP_ID: &HSTRING = h!("Radiolet");
/// Gone from the notification centre after this long, in FILETIME's 100 ns.
const KEPT: i64 = 3 * 60 * 10_000_000;

/// The magnifier on the song's button.
const MAGNIFIER: &[u8] = include_bytes!("search.png");

/// What a click asks for.
const PANEL: &str = "panel";
const SEARCH: &str = "search";
const UPDATE: &str = "update";
const CLICKS: [&str; 3] = [PANEL, SEARCH, UPDATE];

thread_local! {
    /// The one shown: its events are only heard while it lives.
    static SHOWN: RefCell<Option<ToastNotification>> = const { RefCell::new(None) };
    /// The song it told about.
    static SONG: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Windows shows a notification only for a name it has been told.
pub fn register() {
    let _ = std::fs::create_dir_all(stations::dir());
    let _ = std::fs::write(stations::dir().join("search.png"), MAGNIFIER);
    let name = w!("RadioLet");
    // SAFETY: static strings; the size covers the characters and the closing zero.
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Classes\\AppUserModelId\\Radiolet"),
            w!("DisplayName"),
            REG_SZ.0,
            Some(name.as_ptr().cast()),
            (name.as_wide().len() as u32 + 1) * 2,
        );
    }
}

/// Takes the notification out of the notification centre: its buttons die with the app.
pub fn forget() {
    let _ = ToastNotificationManager::History().and_then(|h| h.RemoveGroupWithId(APP_ID, APP_ID));
}

/// Must not be called from inside `app()`.
pub fn song_changed(cover: bool) {
    let song = lock(&crate::SONG).clone();
    if !app(|a| a.settings.popup) || song.is_empty() {
        return;
    }
    let station = app(|a| a.current.as_ref().map(|s| s.name.clone())).unwrap_or_default();
    let (title, under) = match song.split_once(" - ") {
        Some((artist, title)) => (title, format!("{artist} \u{b7} {station}")),
        None => (song.as_str(), station),
    };
    let button = app(|a| a.settings.song_button).then(|| lang::t(lang::SEARCH_BUTTON));
    SONG.set(song.clone());
    // Notifications switched off are not worth a word.
    let cover = cover.then(art::cover);
    let _ = show(
        title,
        &under,
        PANEL,
        button.map(|label| (label, SEARCH)),
        cover,
    );
}

/// Must not be called from inside `app()`.
pub fn new_version(tag: &str) {
    let title = lang::with(lang::IS_OUT, tag);
    let _ = show(&title, lang::t(lang::CLICK_TO_INSTALL), UPDATE, None, None);
}

/// A click on the notification, passed on from the thread Windows told.
pub fn clicked(what: usize) {
    match CLICKS.get(what) {
        Some(&SEARCH) => settings::search_for(SONG.with_borrow(Clone::clone)),
        Some(&UPDATE) => settings::open_page(true),
        _ => panel::open(),
    }
}

/// A file as the address a notification wants.
fn address(file: &Path) -> HSTRING {
    let path = file
        .to_string_lossy()
        .replace('%', "%25")
        .replace('#', "%23");
    HSTRING::from(format!(
        "file:///{}",
        path.replace(' ', "%20").replace('\\', "/")
    ))
}

/// The notification's XML. Names from the network go in as text nodes, never into the markup.
fn document(
    title: &str,
    under: &str,
    click: &str,
    button: Option<(&str, &str)>,
    cover: Option<PathBuf>,
) -> Result<XmlDocument> {
    let xml = XmlDocument::new()?;
    xml.LoadXml(h!(
        "<toast><visual><binding template=\"ToastGeneric\"><text/><text/></binding></visual><audio silent=\"true\"/></toast>"
    ))?;
    let texts = xml.GetElementsByTagName(h!("text"))?;
    texts.Item(0)?.SetInnerText(&HSTRING::from(title))?;
    texts.Item(1)?.SetInnerText(&HSTRING::from(under))?;
    if let Some(cover) = cover {
        let image = xml.CreateElement(h!("image"))?;
        image.SetAttribute(h!("placement"), h!("appLogoOverride"))?;
        image.SetAttribute(h!("src"), &address(&cover))?;
        let binding = xml.GetElementsByTagName(h!("binding"))?.Item(0)?;
        binding.cast::<XmlElement>()?.AppendChild(&image)?;
    }
    let toast = xml.DocumentElement()?;
    toast.SetAttribute(h!("launch"), &HSTRING::from(click))?;
    if let Some((label, argument)) = button {
        let action = xml.CreateElement(h!("action"))?;
        // Only the picture; the words are its tooltip and what a screen reader says.
        action.SetAttribute(h!("content"), h!(""))?;
        action.SetAttribute(
            h!("imageUri"),
            &address(&stations::dir().join("search.png")),
        )?;
        action.SetAttribute(h!("hint-toolTip"), &HSTRING::from(label))?;
        action.SetAttribute(h!("arguments"), &HSTRING::from(argument))?;
        let actions = xml.CreateElement(h!("actions"))?;
        actions.AppendChild(&action)?;
        toast.AppendChild(&actions)?;
    }
    Ok(xml)
}

fn show(
    title: &str,
    under: &str,
    click: &str,
    button: Option<(&str, &str)>,
    cover: Option<PathBuf>,
) -> Result<()> {
    let (owner, flyouts) = app(|a| (a.hwnd.0 as isize, a.flyouts()));
    // SAFETY: plain query about our own windows.
    let busy = unsafe { flyouts.iter().any(|w: &HWND| IsWindowVisible(*w).as_bool()) };
    // An open page already shows it.
    if busy {
        return Ok(());
    }
    let toast =
        ToastNotification::CreateToastNotification(&document(title, under, click, button, cover)?)?;
    toast.SetTag(APP_ID)?;
    toast.SetGroup(APP_ID)?;
    // SAFETY: only returns the time.
    let now = unsafe { GetSystemTimeAsFileTime() };
    let end = DateTime {
        universal_time: ((now.dwHighDateTime as i64) << 32 | now.dwLowDateTime as i64) + KEPT,
    };
    toast
        .SetExpirationTime(&PropertyValue::CreateDateTime(end)?.cast::<IReference<DateTime>>()?)?;
    toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
        move |_, args| {
            if let Some(args) = args.as_ref() {
                let asked = args.cast::<ToastActivatedEventArgs>()?.Arguments()?;
                let what = CLICKS.iter().position(|c| asked == *c).unwrap_or(0);
                crate::post(owner, crate::WM_TOAST, what as u32);
            }
            Ok(())
        },
    ))?;
    ToastNotificationManager::CreateToastNotifierWithId(APP_ID)?.Show(&toast)?;
    SHOWN.set(Some(toast));
    Ok(())
}
