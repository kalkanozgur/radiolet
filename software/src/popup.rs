//! The Windows notification: the song changed, or a new version is out. Windows draws it, keeps
//! it while the mouse is over it and gives it its close button.
use crate::{app, art, history, lang, lock, panel, settings, stations};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering::SeqCst},
};
use windows::{
    Data::Xml::Dom::{XmlDocument, XmlElement},
    Foundation::{DateTime, IReference, PropertyValue, TypedEventHandler},
    UI::Notifications::*,
    Win32::{
        Foundation::HWND,
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile,
                StructuredStorage::PROPVARIANT,
            },
            Registry::*,
            SystemInformation::GetSystemTimeAsFileTime,
        },
        UI::{
            Shell::{
                IShellLinkW, PropertiesSystem::IPropertyStore,
                SetCurrentProcessExplicitAppUserModelID, ShellLink,
            },
            WindowsAndMessaging::IsWindowVisible,
        },
    },
    core::{HSTRING, IInspectable, Interface, Result, h, w},
};

/// Under this name Windows knows the app's notifications, one of which is kept at a time.
const APP_ID: &HSTRING = h!("Radiolet");
/// Gone from the notification centre after this long, in FILETIME's 100 ns.
const KEPT: i64 = 3 * 60 * 10_000_000;

/// The pictures on the two buttons, and the app's own beside its name.
const PICTURES: [(&str, &[u8]); 3] = [
    ("badge.png", include_bytes!("badge.png")),
    ("search.png", include_bytes!("search.png")),
    ("heart.png", include_bytes!("heart.png")),
];

/// What a click asks for.
const PANEL: &str = "panel";
const SEARCH: &str = "search";
const UPDATE: &str = "update";
const LIKE: &str = "like";
const CLICKS: [&str; 4] = [PANEL, SEARCH, UPDATE, LIKE];

/// Set when a station is chosen: its first song is told even while a page is open.
pub static NEW_STATION: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The one shown: its events are only heard while it lives.
    static SHOWN: RefCell<Option<ToastNotification>> = const { RefCell::new(None) };
    /// The song it told about.
    static SONG: RefCell<(String, String)> = const { RefCell::new((String::new(), String::new())) };
}

/// Names this process to Windows, so the media card says the app's name, not "unknown app".
pub fn identify() {
    let exe = std::env::current_exe().unwrap_or_default();
    let file = exe.file_name().unwrap_or_default().to_string_lossy();
    // The end-to-end test's copy keeps a name of its own, to press its media buttons alone.
    let id = if file.ends_with("-e2e.exe") {
        HSTRING::from(file.as_ref())
    } else {
        APP_ID.clone()
    };
    // SAFETY: a string that lives through the call.
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&id) };
}

/// The media card takes an app's name and icon from the Start menu entry that carries its id.
/// Written at every start, so it follows the exe.
fn shortcut() -> Result<()> {
    let exe = std::env::current_exe().unwrap_or_default();
    // The end-to-end test's copy is not the app.
    if exe.to_string_lossy().ends_with("-e2e.exe") {
        return Ok(());
    }
    let Some(roaming) = std::env::var_os("APPDATA") else {
        return Ok(());
    };
    let file =
        PathBuf::from(roaming).join("Microsoft/Windows/Start Menu/Programs/RadioLet Radyo.lnk");
    // SAFETY: COM is up on this thread; every string lives through its call.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        // The second icon in the exe, see build.rs.
        link.SetIconLocation(&HSTRING::from(exe.as_os_str()), 1)?;
        let store: IPropertyStore = link.cast()?;
        store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from("Radiolet"))?;
        store.Commit()?;
        let path = file.to_string_lossy().replace('/', "\\");
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(path), true)
    }
}

/// Windows shows a notification only for a name it has been told.
pub fn register() {
    let _ = std::fs::create_dir_all(stations::dir());
    for (name, picture) in PICTURES {
        let _ = std::fs::write(stations::dir().join(name), picture);
    }
    // Without it only the media card is poorer.
    let _ = shortcut();
    let icon = stations::dir().join("badge.png");
    for (value, text) in [
        (w!("DisplayName"), HSTRING::from("RadioLet")),
        (w!("IconUri"), HSTRING::from(icon.as_os_str())),
    ] {
        // SAFETY: the size covers the characters and the closing zero.
        unsafe {
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Classes\\AppUserModelId\\Radiolet"),
                value,
                REG_SZ.0,
                Some(text.as_ptr().cast()),
                (text.len() as u32 + 1) * 2,
            );
        }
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
    let search = app(|a| a.settings.song_button);
    let search = search.then(|| (lang::t(lang::SEARCH_BUTTON), SEARCH, "search.png"));
    let like = Some((lang::t(lang::ADD_FAVORITE), LIKE, "heart.png"));
    let buttons: Vec<_> = [search, like].into_iter().flatten().collect();
    let heard_on = app(|a| a.current.as_ref().map(|s| s.name.clone())).unwrap_or_default();
    SONG.set((heard_on, song.clone()));
    // Notifications switched off are not worth a word.
    let cover = cover.then(art::cover);
    let first = NEW_STATION.swap(false, SeqCst);
    let _ = show(title, &under, PANEL, &buttons, cover, first);
}

/// Must not be called from inside `app()`.
pub fn new_version(tag: &str) {
    let title = lang::with(lang::IS_OUT, tag);
    let _ = show(
        &title,
        lang::t(lang::CLICK_TO_INSTALL),
        UPDATE,
        &[],
        None,
        false,
    );
}

/// A click on the notification, passed on from the thread Windows told.
pub fn clicked(what: usize) {
    match CLICKS.get(what) {
        Some(&SEARCH) => settings::search_for(SONG.with_borrow(|s| s.1.clone())),
        Some(&LIKE) => SONG.with_borrow(|(station, song)| history::like(station, song)),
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
    buttons: &[(&str, &str, &str)],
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
    // About 25 seconds on screen instead of 5.
    toast.SetAttribute(h!("duration"), h!("long"))?;
    if !buttons.is_empty() {
        let actions = xml.CreateElement(h!("actions"))?;
        for (label, argument, picture) in buttons {
            let action = xml.CreateElement(h!("action"))?;
            // Only the picture; the words are its tooltip and what a screen reader says.
            action.SetAttribute(h!("content"), h!(""))?;
            let picture = address(&stations::dir().join(picture));
            action.SetAttribute(h!("imageUri"), &picture)?;
            action.SetAttribute(h!("hint-toolTip"), &HSTRING::from(*label))?;
            action.SetAttribute(h!("arguments"), &HSTRING::from(*argument))?;
            actions.AppendChild(&action)?;
        }
        toast.AppendChild(&actions)?;
    }
    Ok(xml)
}

fn show(
    title: &str,
    under: &str,
    click: &str,
    buttons: &[(&str, &str, &str)],
    cover: Option<PathBuf>,
    over_pages: bool,
) -> Result<()> {
    let (owner, flyouts) = app(|a| (a.hwnd.0 as isize, a.flyouts()));
    // SAFETY: plain query about our own windows.
    let busy = unsafe { flyouts.iter().any(|w: &HWND| IsWindowVisible(*w).as_bool()) };
    // An open page already shows it.
    if busy && !over_pages {
        return Ok(());
    }
    let toast = ToastNotification::CreateToastNotification(&document(
        title, under, click, buttons, cover,
    )?)?;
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
