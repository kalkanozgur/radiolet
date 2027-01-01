//! Finds a newer release on GitHub and swaps the exe for it. Only this repository's file is
//! accepted, only with the SHA-256 GitHub states for it, and only when the user asks.
use crate::{lang, lang::t, lock, net, post};
use std::{
    env, fs,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    thread,
    time::Duration,
};
use windows::{
    Data::Json::JsonObject,
    Foundation::Uri,
    Security::Cryptography::Core::{HashAlgorithmNames, HashAlgorithmProvider},
    Storage::Streams::{DataReader, IBuffer},
    Win32::{
        Foundation::HWND,
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{SW_SHOWNORMAL, WM_APP},
        },
    },
    core::{HSTRING, Result, h, w},
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// To the settings page: the status changed. `wParam` says how, see below.
pub const WM_UPDATE: u32 = WM_APP + 6;
pub const FOUND_BY_ITSELF: u32 = 1;
pub const INSTALLED: u32 = 2;

const LATEST: &str = "https://api.github.com/repos/kalkanozgur/radiolet/releases/latest";
const FILES: &str = "https://github.com/kalkanozgur/radiolet/releases/download/";
const FILE_NAME: &str = "radiolet.exe";
const MAX_SIZE: f64 = 16.0 * 1024.0 * 1024.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    tag: String,
    url: String,
    sha256: String,
}

#[derive(Clone, PartialEq)]
enum Status {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading,
    Installed,
    Failed(&'static str),
}

static STATUS: Mutex<Status> = Mutex::new(Status::Idle);
/// Taken at the start: after the swap Windows may report the old file's new name.
static EXE: OnceLock<PathBuf> = OnceLock::new();

/// "v1.2.3" as numbers; anything else, such as a pre-release, is never offered.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let version = version.strip_prefix('v').unwrap_or(version);
    let parts: Vec<u32> = version
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// By itself the app only speaks up for 1.2 or 2.0; fixes such as 1.1.1 show when asked for.
fn is_wanted(current: &str, tag: &str, asked: bool) -> bool {
    let parts = if asked { 3 } else { 2 };
    match (numbers(current), numbers(tag)) {
        (Some(current), Some(new)) => new[..parts] > current[..parts],
        _ => false,
    }
}

fn parse_release(text: &str) -> Option<Release> {
    let release = JsonObject::Parse(&text.into()).ok()?;
    let files = release.GetNamedArray(h!("assets")).ok()?;
    (0..files.Size().ok()?).find_map(|i| {
        let file = files.GetObjectAt(i).ok()?;
        let text = |key| Some(file.GetNamedString(key).ok()?.to_string_lossy());
        let url = text(h!("browser_download_url"))?;
        let sha256 = text(h!("digest"))?
            .strip_prefix("sha256:")?
            .to_ascii_lowercase();
        let safe = text(h!("name"))? == FILE_NAME
            && url.starts_with(FILES)
            && sha256.len() == 64
            && file.GetNamedNumber(h!("size")).ok()? <= MAX_SIZE;
        safe.then(|| {
            Some(Release {
                tag: release
                    .GetNamedString(h!("tag_name"))
                    .ok()?
                    .to_string_lossy(),
                url,
                sha256,
            })
        })?
    })
}

fn get(url: &str) -> Result<windows::Web::Http::IHttpContent> {
    let client = net::client()?;
    let agent = HSTRING::from(format!("radiolet/{VERSION}"));
    // GitHub refuses requests without one.
    client
        .DefaultRequestHeaders()?
        .UserAgent()?
        .TryParseAdd(&agent)?;
    let response = client.GetAsync(&Uri::CreateUri(&url.into())?)?.join()?;
    response.EnsureSuccessStatusCode()?;
    response.Content()
}

fn latest() -> Result<Option<Release>> {
    let text = get(LATEST)?.ReadAsStringAsync()?.join()?;
    Ok(parse_release(&text.to_string_lossy()))
}

fn bytes(buffer: &IBuffer) -> Result<Vec<u8>> {
    let mut bytes = vec![0; buffer.Length()? as usize];
    DataReader::FromBuffer(buffer)?.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

fn sha256(data: &IBuffer) -> Result<String> {
    let hash = HashAlgorithmProvider::OpenAlgorithm(&HashAlgorithmNames::Sha256()?)?;
    let hash = bytes(&hash.HashData(data)?)?;
    Ok(hash.iter().map(|b| format!("{b:02x}")).collect())
}

/// A running exe cannot be overwritten, but it can be renamed.
fn swap(exe: &PathBuf, new: &[u8]) -> std::io::Result<()> {
    let (fresh, old) = (exe.with_extension("new.exe"), exe.with_extension("old.exe"));
    fs::write(&fresh, new)?;
    let swapped = fs::rename(exe, &old).and_then(|()| {
        fs::rename(&fresh, exe).inspect_err(|_| {
            let _ = fs::rename(&old, exe);
        })
    });
    if swapped.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    swapped
}

fn install(release: &Release) -> std::result::Result<(), &'static str> {
    let file = get(&release.url)
        .and_then(|content| content.ReadAsBufferAsync()?.join())
        .map_err(|_| t(lang::DOWNLOAD_FAILED))?;
    if sha256(&file).ok().as_ref() != Some(&release.sha256) {
        return Err(t(lang::BAD_FILE));
    }
    let new = bytes(&file).map_err(|_| t(lang::DOWNLOAD_FAILED))?;
    let exe = EXE.get().ok_or_else(|| t(lang::NOT_INSTALLED))?;
    swap(exe, &new).map_err(|_| t(lang::NOT_INSTALLED))
}

/// Looks for a release in the background, then sends `WM_UPDATE`.
pub fn check(hwnd: HWND, asked: bool) {
    {
        let mut status = lock(&STATUS);
        if matches!(
            *status,
            Status::Checking | Status::Downloading | Status::Installed
        ) {
            return;
        }
        *status = Status::Checking;
    }
    let hwnd = hwnd.0 as isize;
    thread::spawn(move || {
        let status = match latest() {
            Ok(Some(r)) if is_wanted(VERSION, &r.tag, asked) => Status::Available(r),
            Ok(Some(_)) if asked => Status::UpToDate,
            _ if !asked => Status::Idle,
            Ok(_) => Status::Failed(t(lang::NO_FILE)),
            Err(_) => Status::Failed(t(lang::NO_CONNECTION)),
        };
        let news = !asked && matches!(status, Status::Available(_));
        *lock(&STATUS) = status;
        post(hwnd, WM_UPDATE, if news { FOUND_BY_ITSELF } else { 0 });
    });
}

/// What a click on the version does: look for a release, or install the one that was found.
pub fn go_on(hwnd: HWND) {
    let release = match &mut *lock(&STATUS) {
        status @ Status::Available(_) => match std::mem::replace(status, Status::Downloading) {
            Status::Available(release) => Some(release),
            _ => None,
        },
        _ => None,
    };
    let Some(release) = release else {
        return check(hwnd, true);
    };
    let hwnd = hwnd.0 as isize;
    thread::spawn(move || {
        let done = install(&release);
        *lock(&STATUS) = done.map_or_else(Status::Failed, |()| Status::Installed);
        post(hwnd, WM_UPDATE, if done.is_ok() { INSTALLED } else { 0 });
    });
}

/// The new version's tag, if one was found.
pub fn available() -> Option<String> {
    match &*lock(&STATUS) {
        Status::Available(release) => Some(release.tag.clone()),
        _ => None,
    }
}

pub fn status() -> String {
    match &*lock(&STATUS) {
        Status::Idle => t(lang::CHECK).into(),
        Status::Checking => t(lang::CHECKING).into(),
        Status::UpToDate => t(lang::UP_TO_DATE).into(),
        Status::Available(release) => lang::with(lang::INSTALL, &release.tag),
        Status::Downloading => t(lang::DOWNLOADING).into(),
        Status::Installed => t(lang::RESTARTING).into(),
        Status::Failed(why) => (*why).into(),
    }
}

/// Remembers where the exe is and removes the one an update left behind.
pub fn start() {
    let Ok(exe) = env::current_exe() else { return };
    let old = exe.with_extension("old.exe");
    let _ = EXE.set(exe);
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(5)); // it may still be closing
        let _ = fs::remove_file(old);
    });
}

/// Starts the new exe if an update was installed. Call last, when this copy no longer counts.
pub fn restart(playing: bool) {
    if *lock(&STATUS) == Status::Installed
        && let Some(exe) = EXE.get()
    {
        let (exe, with) = (
            HSTRING::from(exe.as_os_str()),
            if playing { w!("--play") } else { w!("") },
        );
        // SAFETY: the texts outlive the call. The way of the standard library takes 30 KB more.
        unsafe { ShellExecuteW(None, w!("open"), &exe, with, None, SW_SHOWNORMAL) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Storage::Streams::DataWriter;

    #[test]
    fn versions() {
        assert!(is_wanted("0.1.0", "v0.1.1", true));
        assert!(!is_wanted("0.1.0", "v0.1.1", false));
        assert!(is_wanted("0.9.5", "v0.10.0", false));
        assert!(is_wanted("0.9.5", "v1.0.0", false));
        for tag in ["v0.1.0", "v0.0.9", "v0.2.0-rc1", "v0.2", "latest", ""] {
            assert!(!is_wanted("0.1.0", tag, true), "{tag}");
        }
    }

    #[test]
    fn only_our_own_file_with_a_hash() {
        let hash = "A".repeat(64);
        let json = |name: &str, url: &str, digest: &str, size: u32| {
            format!(
                r#"{{"tag_name":"v9.0.0","assets":[{{"name":"notes.txt"}},{{"name":"{name}","browser_download_url":"{url}","digest":"{digest}","size":{size}}}]}}"#
            )
        };
        let (url, digest) = (
            format!("{FILES}v9.0.0/{FILE_NAME}"),
            format!("sha256:{hash}"),
        );
        let good = parse_release(&json(FILE_NAME, &url, &digest, 5)).unwrap();
        assert_eq!((good.tag.as_str(), good.sha256), ("v9.0.0", "a".repeat(64)));
        let other = "https://github.com/other/radiolet/releases/download/v9.0.0/radiolet.exe";
        for bad in [
            json("other.exe", &url, &digest, 5),
            json(FILE_NAME, other, &digest, 5),
            json(FILE_NAME, &url, "md5:abc", 5),
            json(FILE_NAME, &url, "sha256:abc", 5),
            json(FILE_NAME, &url, &digest, u32::MAX),
            "{".into(),
        ] {
            assert_eq!(parse_release(&bad), None, "{bad}");
        }
    }

    #[test]
    fn hash() {
        let writer = DataWriter::new().unwrap();
        writer.WriteBytes(b"abc").unwrap();
        assert_eq!(
            sha256(&writer.DetachBuffer().unwrap()).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn swap_keeps_the_old_file() {
        let dir = env::temp_dir().join(format!("radiolet-swap-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("radiolet.exe");
        fs::write(&exe, "1").unwrap();
        swap(&exe, b"2").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"2");
        assert_eq!(fs::read(dir.join("radiolet.old.exe")).unwrap(), b"1");
        swap(&exe, b"3").unwrap(); // over the one left behind
        assert_eq!(fs::read(&exe).unwrap(), b"3");
        assert!(swap(&dir.join("none.exe"), b"4").is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }
}
