//! Station logos for the list: fetched once from the address the directory has, kept in a folder,
//! decoded by GDI+ and held at badge size.
use crate::{lock, net, panel, post, stations, stations::Station};
use std::result::Result::Ok;
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::Mutex,
    thread,
};
use windows::{
    Win32::{Foundation::RECT, Graphics::Gdi::HDC, Graphics::GdiPlus::*},
    core::HSTRING,
};

/// A logo is small; anything larger is not one.
pub const MOST_BYTES: usize = 200_000;
const MOST_PIXELS: u32 = 1024;
/// Pictures held at once: every song brings one.
const MOST_SHOWN: usize = 64;
/// ARGB with 8 bits each, as GDI+ numbers its formats.
const ARGB: i32 = 0x26200A;

/// Held while a thread fetches, so that there is only one; lists the downloads that failed.
static FAILED: Mutex<Vec<String>> = Mutex::new(Vec::new());

thread_local! {
    /// By address: the picture at badge size, or null when the station has none to show.
    static SHOWN: RefCell<HashMap<String, *mut GpBitmap>> = RefCell::default();
}

pub fn path(url: &str) -> PathBuf {
    let mut hash = DefaultHasher::new();
    url.hash(&mut hash);
    stations::dir()
        .join("logos")
        .join(format!("{:016x}", hash.finish()))
}

/// Fetches the logos not asked for yet. A station without one gets an empty file and is not asked
/// for again; when the directory or the picture cannot be reached, the next run asks again.
pub fn fetch_missing(list: Vec<Station>, hwnd: isize) {
    if list.iter().all(|s| path(&s.url).exists()) {
        return;
    }
    thread::spawn(move || {
        let mut failed = lock(&FAILED);
        let _ = std::fs::create_dir_all(stations::dir().join("logos"));
        for Station { name, url } in list {
            if path(&url).exists() || failed.contains(&url) {
                continue;
            }
            let picture = match net::logo_of(&url, &name) {
                Ok(None) => Ok(Vec::new()),
                Ok(Some(address)) => net::bytes(&address, MOST_BYTES),
                Err(e) => Err(e),
            };
            let Ok(picture) = picture else {
                failed.push(url);
                continue;
            };
            if std::fs::write(path(&url), picture).is_ok() {
                post(hwnd, crate::WM_LOGOS, 0);
            }
        }
    });
}

fn start() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        // SAFETY: the pointers are to locals that outlive the call.
        unsafe { GdiplusStartup(&mut token, &input, null_mut()) };
    });
}

/// The file decoded and shrunk to `size` pixels, or null.
fn load(file: &HSTRING, size: i32) -> *mut GpBitmap {
    let (mut source, mut small, mut graphics) = (null_mut(), null_mut(), null_mut());
    let (mut width, mut height) = (0, 0);
    start();
    // SAFETY: the out pointers are locals; every object made here is deleted here but `small`.
    unsafe {
        if GdipLoadImageFromFile(file, &mut source) != Status(0) {
            return null_mut();
        }
        GdipGetImageWidth(source, &mut width);
        GdipGetImageHeight(source, &mut height);
        let fits = (1..=MOST_PIXELS).contains(&width) && (1..=MOST_PIXELS).contains(&height);
        if fits && GdipCreateBitmapFromScan0(size, size, 0, ARGB, None, &mut small) == Status(0) {
            GdipGetImageGraphicsContext(small.cast(), &mut graphics);
            GdipSetInterpolationMode(graphics, InterpolationModeHighQualityBicubic);
            GdipDrawImageRectI(graphics, source, 0, 0, size, size);
            GdipDeleteGraphics(graphics);
        }
        GdipDisposeImage(source);
    }
    small
}

/// Draws a picture file once, as large as it fits a square of `side` pixels at the DC's corner.
pub fn draw_whole(dc: HDC, file: &Path, side: i32) -> bool {
    start();
    let (mut source, mut graphics) = (null_mut(), null_mut());
    let (mut width, mut height) = (0, 0);
    // SAFETY: the out pointers are locals; every object made here is deleted here.
    unsafe {
        if GdipLoadImageFromFile(&HSTRING::from(file), &mut source) != Status(0) {
            return false;
        }
        GdipGetImageWidth(source, &mut width);
        GdipGetImageHeight(source, &mut height);
        let fits = (1..=MOST_PIXELS).contains(&width) && (1..=MOST_PIXELS).contains(&height);
        let drawn = fits && GdipCreateFromHDC(dc, &mut graphics) == Status(0);
        if drawn {
            let most = width.max(height) as i32;
            let (w, h) = (width as i32 * side / most, height as i32 * side / most);
            GdipSetInterpolationMode(graphics, InterpolationModeHighQualityBicubic);
            GdipDrawImageRectI(graphics, source, (side - w) / 2, (side - h) / 2, w, h);
            GdipDeleteGraphics(graphics);
        }
        GdipDisposeImage(source);
        drawn
    }
}

/// Draws the station's logo into `area`; false when there is none, or none yet.
pub fn draw(dc: HDC, url: &str, area: &RECT) -> bool {
    draw_file(dc, &path(url), area)
}

/// The same for any small picture file.
pub fn draw_file(dc: HDC, file: &Path, area: &RECT) -> bool {
    let size = area.right - area.left;
    let picture = SHOWN.with_borrow_mut(|shown| {
        let key = format!("{size} {}", file.display());
        if let Some(&picture) = shown.get(&key) {
            return picture;
        }
        // Not fetched yet: look again at the next paint.
        if !file.exists() {
            return null_mut();
        }
        let picture = load(&HSTRING::from(file), size.max(panel::px(1)));
        if shown.len() >= MOST_SHOWN {
            for (_, old) in shown.drain().filter(|(_, old)| !old.is_null()) {
                // SAFETY: made by `load` and in no other place; drawing happens on this thread only.
                unsafe { GdipDisposeImage(old.cast()) };
            }
        }
        shown.insert(key, picture);
        picture
    });
    if picture.is_null() {
        return false;
    }
    let mut graphics = null_mut();
    // SAFETY: `dc` is valid for the paint in progress and `picture` stays in the table until another is loaded.
    unsafe {
        if GdipCreateFromHDC(dc, &mut graphics) != Status(0) {
            return false;
        }
        GdipDrawImageRectI(graphics, picture.cast(), area.left, area.top, size, size);
        GdipDeleteGraphics(graphics);
    }
    true
}
