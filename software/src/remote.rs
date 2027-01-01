//! The user's other devices on the same network: finds them, tells them what to do, and lets them
//! do the same here when the settings allow it (ADR-0018).
use crate::{
    account::{self, hex, random, unhex},
    app, command,
    lang::{self, t},
    lock, panel, settings,
};
use std::{
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        Mutex,
        atomic::{AtomicIsize, AtomicU16, AtomicU32, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        NetworkManagement::Dns::*,
        Security::Cryptography::*,
        UI::WindowsAndMessaging::*,
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

/// To the main window from a thread of this file; `wParam` is a `STEP_*`.
pub const WM_REMOTE: u32 = WM_APP + 14;
const STEP_ACT: usize = 1;
const STEP_FOUND: usize = 2;
const STEP_ANSWERED: usize = 3;

const SERVICE: PCWSTR = w!("_radiolet._tcp.local");
const MOST: usize = 64 * 1024;
const PATIENCE: Duration = Duration::from_secs(3);
/// How long an answer to hello may be used, and how many wait at most.
const ONCE_FOR: Duration = Duration::from_secs(30);
const MOST_WAITING: usize = 16;
const MOST_FOUND: usize = 32;

/// Another device of the account, as the head of its file in Drive says.
#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub key: Vec<u8>,
}

/// What a device plays.
#[derive(Clone, Debug, Default, PartialEq)]
struct Playing {
    on: bool,
    /// None where it cannot be changed.
    volume: Option<u32>,
    station: String,
    name: String,
    song: String,
    /// What it can play: the hash of the address and the name.
    items: Vec<(String, String)>,
}

/// Where one answered, which one it is and what it plays.
type Device = (SocketAddr, Peer, Playing);

static OWNER: AtomicIsize = AtomicIsize::new(0);
/// Bumped to end the thread that listens; its port, 0 when nothing listens.
static TURN: AtomicU32 = AtomicU32::new(0);
static PORT: AtomicU16 = AtomicU16::new(0);
/// The address that was shown with it.
static HERE: Mutex<Option<Ipv4Addr>> = Mutex::new(None);
/// What `DnsServiceRegister` was given, to take it back.
static SHOWN: AtomicIsize = AtomicIsize::new(0);
/// Numbers given out: for whom and when.
static ONCE: Mutex<Vec<(String, String, Instant)>> = Mutex::new(Vec::new());
/// On the way to the UI thread and back.
static ASKED: Mutex<Option<(String, String)>> = Mutex::new(None);
static TOLD: Mutex<String> = Mutex::new(String::new());
static NEARBY: Mutex<Vec<SocketAddr>> = Mutex::new(Vec::new());
static FOUND: Mutex<Vec<Device>> = Mutex::new(Vec::new());
/// What the device that was told something said, or the name of one that said nothing.
static ANSWERED: Mutex<Option<Result<Device, String>>> = Mutex::new(None);
static SEARCHING: Mutex<Option<bool>> = Mutex::new(None);

// --- signing ---

/// ECDSA P-256; the first 8 bytes of a key of Windows say what it is, then come X, Y and, in a
/// private one, the secret.
pub fn new_key() -> Option<Vec<u8>> {
    let (mut key, mut blob, mut size) = (BCRYPT_KEY_HANDLE::default(), vec![0; 104], 0);
    // SAFETY: the algorithm is a constant of Windows; the key is destroyed before returning.
    unsafe {
        BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut key, 256, 0)
            .ok()
            .ok()?;
        let done = BCryptFinalizeKeyPair(key, 0).ok().and_then(|()| {
            BCryptExportKey(
                key,
                None,
                BCRYPT_ECCPRIVATE_BLOB,
                Some(&mut blob),
                &mut size,
                0,
            )
            .ok()
        });
        let _ = BCryptDestroyKey(key);
        done.ok()?;
    }
    (size == 104).then_some(blob)
}

/// X and Y of a key from `new_key`.
pub fn public(key: &[u8]) -> &[u8] {
    key.get(8..72).unwrap_or_default()
}

fn sha256(text: &str) -> Option<[u8; 32]> {
    let mut hash = [0; 32];
    // SAFETY: the handle is a constant of Windows; the buffers know their lengths.
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, text.as_bytes(), &mut hash) }
        .ok()
        .ok()?;
    Some(hash)
}

/// Opens a key, uses it and closes it.
fn with_key(
    kind: PCWSTR,
    blob: &[u8],
    what: impl FnOnce(BCRYPT_KEY_HANDLE) -> windows::core::Result<()>,
) -> bool {
    let mut key = BCRYPT_KEY_HANDLE::default();
    // SAFETY: the blob knows its length; the key is destroyed after its only use.
    unsafe {
        let done = BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, kind, &mut key, blob, 0);
        if done.is_err() {
            return false;
        }
        let done = what(key).is_ok();
        let _ = BCryptDestroyKey(key);
        done
    }
}

fn signature(key: &[u8], text: &str) -> Option<String> {
    let (hash, mut to, mut size) = (sha256(text)?, [0; 64], 0);
    let sign = |key| {
        // SAFETY: an open key; the buffers know their lengths.
        unsafe { BCryptSignHash(key, None, &hash, Some(&mut to), &mut size, BCRYPT_FLAGS(0)) }.ok()
    };
    with_key(BCRYPT_ECCPRIVATE_BLOB, key, sign).then(|| hex(&to))
}

fn is_signed(public: &[u8], text: &str, signature: &str) -> bool {
    let (Some(hash), Some(signature)) = (sha256(text), unhex(signature)) else {
        return false;
    };
    if public.len() != 64 || signature.len() != 64 {
        return false;
    }
    let mut blob = BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes().to_vec();
    blob.extend(32u32.to_le_bytes());
    blob.extend(public);
    with_key(BCRYPT_ECCPUBLIC_BLOB, &blob, |key| {
        // SAFETY: an open key; the buffers know their lengths.
        unsafe { BCryptVerifySignature(key, None, &hash, &signature, BCRYPT_FLAGS(0)) }.ok()
    })
}

fn hash_of(url: &str) -> String {
    sha256(url).map_or_else(String::new, |hash| hex(&hash[..8]))
}

/// The text before its last line, if that line is its signature.
fn signed<'a>(text: &'a str, public: &[u8]) -> Option<&'a str> {
    let (text, signature) = text.rsplit_once('\n')?;
    is_signed(public, text, signature).then_some(text)
}

// --- messages ---

/// A whole HTTP message: its first line and its body.
fn read(stream: &mut TcpStream) -> Option<(String, String)> {
    let (end, mut all, mut part) = (Instant::now() + PATIENCE, Vec::new(), [0; 4096]);
    loop {
        let head = all.windows(4).position(|w| w == b"\r\n\r\n");
        if let Some(at) = head {
            let head = String::from_utf8_lossy(&all[..at]);
            let size = head.lines().filter_map(|l| l.split_once(':'));
            let mut size = size.filter(|(name, _)| name.eq_ignore_ascii_case("content-length"));
            let size: usize = size.next()?.1.trim().parse().ok()?;
            if size > MOST {
                return None;
            }
            if let Some(body) = all.get(at + 4..at + 4 + size) {
                let first = head.lines().next().unwrap_or_default().into();
                return Some((first, String::from_utf8(body.to_vec()).ok()?));
            }
        }
        let left = end.checked_duration_since(Instant::now())?;
        stream.set_read_timeout(Some(left)).ok()?;
        let size = stream.read(&mut part).ok().filter(|n| *n > 0)?;
        all.extend(&part[..size]);
        if all.len() > MOST + 4096 {
            return None;
        }
    }
}

fn write(stream: &mut TcpStream, first: &str, body: &str) -> io::Result<()> {
    stream.set_write_timeout(Some(PATIENCE))?;
    let head = format!(
        "{first}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all((head + body).as_bytes())
}

fn is_near(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() || ip.is_loopback())
}

/// What to answer; none when it is not for the asker.
fn answer(
    body: &str,
    (me, key): &(String, Vec<u8>),
    peers: &[Peer],
    act: impl FnOnce(&str, &str) -> String,
) -> Option<String> {
    let first: Vec<_> = body.lines().next()?.split('\t').collect();
    let from = |id: &str| peers.iter().find(|p| p.id == id);
    match first[..] {
        ["radiolet-hello", "1", id] => {
            from(id)?;
            let once = random::<16>().ok()?;
            let mut all = lock(&ONCE);
            all.retain(|o| o.2.elapsed() < ONCE_FOR);
            if all.len() == MOST_WAITING {
                all.remove(0);
            }
            all.push((once.clone(), id.into(), Instant::now()));
            Some(format!("radiolet-hello\t1\t{me}\t{once}"))
        }
        ["radiolet-control", "1", id, to, once, own, command, value] if to == me => {
            signed(body, &from(id)?.key)?;
            {
                let mut all = lock(&ONCE);
                let at = all
                    .iter()
                    .position(|o| o.0 == once && o.1 == id && o.2.elapsed() < ONCE_FOR)?;
                all.remove(at);
            }
            let told = format!(
                "radiolet-answer\t1\t{me}\t{id}\t{own}\n{}",
                act(command, value)
            );
            Some(format!("{told}\n{}", signature(key, &told)?))
        }
        _ => None,
    }
}

fn text_of(now: &Playing) -> String {
    let plain = |text: &str| text.replace(char::is_control, " ");
    let mut text = format!("playing\t{}", now.on as u8);
    if let Some(volume) = now.volume {
        text += &format!("\nvolume\t{volume}");
    }
    if !now.station.is_empty() {
        let (name, song) = (plain(&now.name), plain(&now.song));
        text += &format!("\non\t{}\t{name}\t{song}", now.station);
    }
    for (hash, name) in &now.items {
        let item = format!("\nitem\t{hash}\t{}", plain(name));
        // The first line and the signature need some room, too.
        if text.len() + item.len() > MOST - 1024 {
            break;
        }
        text += &item;
    }
    text
}

fn parse(text: &str) -> Playing {
    let mut now = Playing::default();
    for line in text.lines() {
        match line.split('\t').collect::<Vec<_>>()[..] {
            ["playing", on] => now.on = on == "1",
            ["volume", volume] => now.volume = volume.parse().ok().filter(|v| *v <= 100),
            ["on", hash, name, song] => {
                (now.station, now.name, now.song) = (hash.into(), name.into(), song.into());
            }
            ["item", hash, name] => now.items.push((hash.into(), name.into())),
            _ => {}
        }
    }
    now
}

// --- being told ---

fn step(step: usize) {
    // SAFETY: the window belongs to this process; without it nothing happens.
    unsafe {
        let owner = HWND(OWNER.load(SeqCst) as _);
        SendMessageW(owner, WM_REMOTE, Some(WPARAM(step)), Some(LPARAM(0)));
    }
}

/// On the UI thread.
fn act(what: &str, value: &str) -> String {
    let (playing, stations) = app(|a| (a.playing, a.stations.clone()));
    let place = || stations.iter().position(|s| hash_of(&s.url) == value);
    match what {
        "play" if !playing => command(crate::CMD_TOGGLE),
        "stop" if playing => command(crate::CMD_TOGGLE),
        "volume" => {
            if let Some(volume) = value.parse::<usize>().ok().filter(|v| *v <= 100) {
                command(crate::CMD_VOLUME + volume);
            }
        }
        "station" => {
            if let Some(at) = place() {
                command(crate::CMD_STATION + at);
            }
        }
        _ => {}
    }
    let song = lock(&crate::SONG).clone();
    let (on, volume, current) = app(|a| (a.playing, a.volume, a.current.clone()));
    let items = stations.iter().map(|s| (hash_of(&s.url), s.name.clone()));
    let mut now = Playing {
        on,
        volume: Some(volume),
        items: items.collect(),
        ..Default::default()
    };
    if let Some(station) = current {
        (now.station, now.name) = (hash_of(&station.url), station.name);
        now.song = if on { song } else { String::new() };
    }
    text_of(&now)
}

fn serve(listener: &TcpListener, turn: u32) {
    for stream in listener.incoming() {
        if TURN.load(SeqCst) != turn {
            return;
        }
        let Ok(mut stream) = stream else {
            thread::sleep(Duration::from_millis(200));
            continue;
        };
        if !stream.peer_addr().is_ok_and(|a| is_near(a.ip())) {
            continue;
        }
        let Some((first, body)) = read(&mut stream) else {
            continue;
        };
        let told = first.starts_with("POST / ").then(account::me).flatten();
        let told = told.and_then(|me| {
            answer(&body, &me, &account::peers(), |what, value| {
                *lock(&ASKED) = Some((what.into(), value.into()));
                step(STEP_ACT);
                std::mem::take(&mut *lock(&TOLD))
            })
        });
        let _ = match told {
            Some(body) => write(&mut stream, "HTTP/1.1 200 OK", &body),
            None => write(&mut stream, "HTTP/1.1 403 Forbidden", ""),
        };
    }
}

unsafe extern "system" fn registered(
    _: u32,
    _: *const core::ffi::c_void,
    copy: *const DNS_SERVICE_INSTANCE,
) {
    if !copy.is_null() {
        // SAFETY: a copy made for this call, which has to free it.
        unsafe { DnsServiceFreeInstance(copy) };
    }
}

/// The address of this computer towards the internet, which is the one in the home network. Left to
/// itself, Windows may show that of a VPN or a virtual machine.
fn here() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // Sends nothing; it only picks the way.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if is_near(ip.into()) => Some(ip),
        _ => None,
    }
}

/// Shows the port to the network under a name that says nothing, or takes it back.
fn show(port: u16) {
    let request = |instance| DNS_SERVICE_REGISTER_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1.0,
        pServiceInstance: instance,
        pRegisterCompletionCallback: Some(registered),
        ..Default::default()
    };
    let before = SHOWN.swap(0, SeqCst);
    if before != 0 {
        // SAFETY: the instance below, which is never freed, as Windows may still be using it.
        unsafe { DnsServiceDeRegister(&request(before as _), None) };
    }
    let ip = here().filter(|_| port != 0);
    *lock(&HERE) = ip;
    let (Some(ip), Ok(name)) = (ip, random::<8>()) else {
        return;
    };
    let ip = u32::from_ne_bytes(ip.octets());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "radiolet".into());
    let (name, host) = (
        HSTRING::from(format!("{name}._radiolet._tcp.local")),
        HSTRING::from(format!("{host}.local")),
    );
    // SAFETY: the texts outlive the call, which copies them; there are no properties to read.
    unsafe {
        let none = std::ptr::null();
        let instance =
            DnsServiceConstructInstance(&name, &host, Some(&ip), None, port, 0, 0, 0, none, none);
        if !instance.is_null() {
            SHOWN.store(instance as isize, SeqCst);
            DnsServiceRegister(&request(instance), None);
        }
    }
}

/// Listens while the settings allow it and the account is there.
pub fn refresh() {
    let want = app(|a| a.settings.remote) && account::me().is_some();
    let port = PORT.load(SeqCst);
    if want == (port != 0) {
        // The computer went to another network.
        if want && here() != *lock(&HERE) {
            show(port);
        }
        return;
    }
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    if !want {
        PORT.store(0, SeqCst);
        show(0);
        // Wakes the thread, which then ends.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, port));
        return;
    }
    let Ok(listener) = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
        return;
    };
    let port = listener.local_addr().map_or(0, |a| a.port());
    PORT.store(port, SeqCst);
    thread::spawn(move || serve(&listener, turn));
    show(port);
}

// --- telling ---

fn post(to: SocketAddr, body: &str) -> Option<String> {
    let mut stream = TcpStream::connect_timeout(&to, Duration::from_secs(1)).ok()?;
    write(&mut stream, &format!("POST / HTTP/1.1\r\nHost: {to}"), body).ok()?;
    let (first, body) = read(&mut stream)?;
    first.starts_with("HTTP/1.1 200").then_some(body)
}

/// Tells the device there what to do, if it is the one that is meant; who it is and what it plays then.
fn tell(
    to: SocketAddr,
    (me, key): &(String, Vec<u8>),
    peers: &[Peer],
    to_whom: Option<&Peer>,
    what: &str,
    value: &str,
) -> Option<(Peer, Playing)> {
    let hello = post(to, &format!("radiolet-hello\t1\t{me}"))?;
    let ["radiolet-hello", "1", id, once] = hello.split('\t').collect::<Vec<_>>()[..] else {
        return None;
    };
    let peer = peers.iter().find(|p| p.id == id)?;
    // Another one may have the address by now.
    if to_whom.is_some_and(|p| p != peer) {
        return None;
    }
    let own = random::<16>().ok()?;
    let ask = format!("radiolet-control\t1\t{me}\t{id}\t{once}\t{own}\t{what}\t{value}");
    let told = post(to, &format!("{ask}\n{}", signature(key, &ask)?))?;
    let told = signed(&told, &peer.key)?;
    let now = told.strip_prefix(&format!("radiolet-answer\t1\t{id}\t{me}\t{own}\n"))?;
    Some((peer.clone(), parse(now)))
}

unsafe extern "system" fn resolved(
    status: u32,
    _: *const core::ffi::c_void,
    found: *const DNS_SERVICE_INSTANCE,
) {
    if found.is_null() {
        return;
    }
    // SAFETY: a copy made for this call, which has to free it; the address may be missing.
    unsafe {
        if status == 0 && !(*found).ip4Address.is_null() {
            let ip = Ipv4Addr::from((*(*found).ip4Address).to_ne_bytes());
            let at = SocketAddr::from((ip, (*found).wPort));
            let mut all = lock(&NEARBY);
            if is_near(at.ip()) && !all.contains(&at) && all.len() < MOST_FOUND {
                all.push(at);
            }
        }
        DnsServiceFreeInstance(found);
    }
}

unsafe extern "system" fn browsed(
    status: u32,
    _: *const core::ffi::c_void,
    records: *const DNS_RECORDW,
) {
    // SAFETY: a list made for this call, which has to free it. Windows copies the name; where it
    // keeps the way to cancel, which nobody uses, must stay for as long as it asks.
    unsafe {
        let mut record = records;
        while status == 0 && !record.is_null() {
            if (*record).wType == DNS_TYPE_PTR.0 {
                let request = DNS_SERVICE_RESOLVE_REQUEST {
                    Version: DNS_QUERY_REQUEST_VERSION1.0,
                    QueryName: PWSTR((*record).Data.PTR.pNameHost.0),
                    pResolveCompletionCallback: Some(resolved),
                    ..Default::default()
                };
                DnsServiceResolve(&request, Box::leak(Box::default()));
            }
            record = (*record).pNext;
        }
        if !records.is_null() {
            DnsFree(Some(records.cast()), DnsFreeRecordList);
        }
    }
}

/// The addresses that answer: a second after the first, or none within five.
fn nearby() -> Vec<SocketAddr> {
    lock(&NEARBY).clear();
    let request = DNS_SERVICE_BROWSE_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1.0,
        QueryName: SERVICE,
        Anonymous: DNS_SERVICE_BROWSE_REQUEST_0 {
            pBrowseCallback: Some(browsed),
        },
        ..Default::default()
    };
    let mut cancel = DNS_SERVICE_CANCEL::default();
    // SAFETY: both outlive the browsing, which is over when the cancelling returns.
    unsafe {
        DnsServiceBrowse(&request, &mut cancel);
        for _ in 0..8 {
            thread::sleep(Duration::from_millis(500));
            if !lock(&NEARBY).is_empty() {
                break;
            }
        }
        thread::sleep(Duration::from_secs(1));
        DnsServiceBrowseCancel(&cancel);
    }
    lock(&NEARBY).clone()
}

/// The value of the row in the settings.
pub fn status() -> &'static str {
    t(match *lock(&SEARCHING) {
        None => lang::FIND,
        Some(true) => lang::FINDING,
        Some(false) => lang::NOBODY_FOUND,
    })
}

/// Looks for the others; what was found opens as a menu.
pub fn find() {
    if lock(&SEARCHING).replace(true) == Some(true) {
        return;
    }
    // A device that came since the last exchange brings its key with the next one.
    account::sync();
    thread::spawn(|| {
        let near = nearby();
        let asked: Vec<_> = near
            .into_iter()
            .map(|at| {
                thread::spawn(move || {
                    let (me, peers) = (account::me()?, account::peers());
                    let (peer, now) = tell(at, &me, &peers, None, "status", "")?;
                    Some((at, peer, now))
                })
            })
            .collect();
        let found = asked.into_iter().filter_map(|t| t.join().ok()?).collect();
        *lock(&FOUND) = found;
        crate::post(OWNER.load(SeqCst), WM_REMOTE, STEP_FOUND as u32);
    });
}

const VOLUMES: [u32; 5] = [0, 25, 50, 75, 100];
/// A menu with more than this would not fit the screen.
const MOST_ITEMS: usize = 40;

/// What can be done with the device. Its answer comes back to here, until the menu is closed.
fn control((to, peer, now): Device) {
    let Some((hwnd, at)) = settings::devices_row() else {
        return;
    };
    let mut names = vec![t(if now.on { lang::STOP } else { lang::PLAY }).to_owned()];
    let volumes = now.volume.map_or(&[][..], |_| &VOLUMES);
    names.extend(volumes.iter().map(|v| format!("{} {v}", t(lang::VOLUME))));
    let first = names.len();
    let items = &now.items[..now.items.len().min(MOST_ITEMS)];
    names.extend(items.iter().map(|i| i.1.clone()));
    let on = items.iter().position(|i| i.0 == now.station);
    let mut marks = on.map_or(0, |i| 1 << (first + i));
    if let Some(i) = volumes.iter().position(|v| Some(*v) == now.volume) {
        marks |= 2 << i;
    }
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let picked = settings::menu(hwnd, at, &names, settings::Marks::Any(marks, usize::MAX));
    let (what, value) = match picked {
        None => return,
        Some(0) => (if now.on { "stop" } else { "play" }, String::new()),
        Some(i) if i < first => ("volume", VOLUMES[i - 1].to_string()),
        Some(i) => ("station", items[i - first].0.clone()),
    };
    // Not here: two computers that tell each other something would both wait.
    thread::spawn(move || {
        let (me, peers) = (account::me(), account::peers());
        let told = me.and_then(|me| tell(to, &me, &peers, Some(&peer), what, &value));
        *lock(&ANSWERED) = Some(match told {
            Some((peer, now)) => Ok((to, peer, now)),
            None => Err(peer.name),
        });
        crate::post(OWNER.load(SeqCst), WM_REMOTE, STEP_ANSWERED as u32);
    });
}

fn found() {
    let all = std::mem::take(&mut *lock(&FOUND));
    *lock(&SEARCHING) = all.is_empty().then_some(false);
    settings::account_changed();
    let Some((hwnd, at)) = settings::devices_row().filter(|_| !all.is_empty()) else {
        return;
    };
    let names: Vec<_> = all
        .iter()
        .map(|(_, peer, now)| match now.on {
            true => format!("{} · {}", peer.name, now.name),
            false => peer.name.clone(),
        })
        .collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    if let Some(i) = settings::menu(hwnd, at, &names, settings::Marks::Any(0, usize::MAX)) {
        control(all[i].clone());
    }
}

pub fn start(hwnd: HWND) {
    OWNER.store(hwnd.0 as isize, SeqCst);
    refresh();
}

pub fn on_message(step: usize) {
    match step {
        STEP_ACT => {
            let asked = lock(&ASKED).take();
            // Switched off while the message was being read.
            let asked = asked.filter(|_| PORT.load(SeqCst) != 0);
            if let Some((what, value)) = asked {
                let told = act(&what, &value);
                *lock(&TOLD) = told;
                panel::refresh_lists();
            }
        }
        STEP_FOUND => found(),
        STEP_ANSWERED => {
            let answered = lock(&ANSWERED).take();
            match answered {
                Some(Ok(device)) => control(device),
                Some(Err(name)) => crate::error_box(&lang::with(lang::DEVICE_SILENT, &name)),
                None => {}
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_hashes_and_answers_are_those_of_the_other_platforms() {
        let text = include_str!("../../testdata/control.txt");
        let lines = text.lines().filter(|l| !l.starts_with('#'));
        let mut key = Vec::new();
        for line in lines {
            let (kind, rest) = line.split_once('\t').unwrap();
            let (first, rest) = rest.split_once('\t').unwrap_or((rest, ""));
            match kind {
                "key" => key = unhex(first).unwrap(),
                "hash" => assert_eq!(hash_of(first), rest),
                "good" => assert!(is_signed(&key, rest, first)),
                "bad" => assert!(!is_signed(&key, rest, first)),
                _ => {
                    let told = rest.replace('|', "\n");
                    let all = format!("{told}\n{first}");
                    assert_eq!(signed(&all, &key), Some(&*told));
                    let now = parse(&told);
                    assert!(now.on && now.volume == Some(40) && now.items.len() == 2);
                    assert_eq!((&*now.name, &*now.song), ("Eksen Ş", "A - B"));
                    assert!(told.ends_with(&text_of(&now)));
                }
            }
        }
    }

    /// Two devices that know each other, and the address of the second, which says what it was told.
    fn two() -> ((String, Vec<u8>), Vec<Peer>, SocketAddr) {
        let device = |id: char| (id.to_string().repeat(16), new_key().unwrap());
        let (a, b) = (device('a'), device('b'));
        let peers: Vec<_> = [&a, &b]
            .map(|(id, key)| Peer {
                id: id.clone(),
                name: id[..1].into(),
                key: public(key).into(),
            })
            .into();
        // Only to this computer, so the firewall has nothing to ask.
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let (at, known) = (listener.local_addr().unwrap(), peers.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let Some((_, body)) = read(&mut stream) else {
                    continue;
                };
                let told = answer(&body, &b, &known, |what, value| {
                    format!("playing\t1\non\t\t{what}\t{value}")
                });
                let (first, body) = match &told {
                    Some(body) => ("HTTP/1.1 200 OK", &**body),
                    None => ("HTTP/1.1 403 Forbidden", ""),
                };
                write(&mut stream, first, body).unwrap();
            }
        });
        (a, peers, at)
    }

    #[test]
    fn a_device_does_what_one_of_the_account_says_once() {
        let (a, peers, at) = two();
        let (peer, now) = tell(at, &a, &peers, Some(&peers[1]), "volume", "40").unwrap();
        assert_eq!((&*peer.name, &*now.name, &*now.song), ("b", "volume", "40"));

        // The same words again, those of a stranger, and a number given to somebody else.
        let hello = |id: &str| post(at, &format!("radiolet-hello\t1\t{id}"));
        let once = hello(&a.0).unwrap().rsplit_once('\t').unwrap().1.to_owned();
        let ask = |once: &str, to: &str| {
            let to = to.repeat(16);
            format!("radiolet-control\t1\t{}\t{to}\t{once}\t1\tstop\t", a.0)
        };
        let send = |key: &[u8], text: &str| {
            post(at, &format!("{text}\n{}", signature(key, text).unwrap()))
        };
        let stop = ask(&once, "b");
        assert_eq!(send(&new_key().unwrap(), &stop), None);
        assert_eq!(send(&a.1, &ask(&once, "c")), None);
        assert!(send(&a.1, &stop).is_some());
        assert_eq!(send(&a.1, &stop), None);
        assert_eq!(hello(&"c".repeat(16)), None);
        let other = hello(&"b".repeat(16)).unwrap();
        let other = other.rsplit_once('\t').unwrap().1;
        assert_eq!(send(&a.1, &ask(other, "b")), None);

        // Somebody who answers in the place of the device.
        let mut others = peers.clone();
        others[1].key = public(&new_key().unwrap()).into();
        assert!(tell(at, &a, &others, None, "status", "").is_none());
        // Another device of the account at the address of the one that is meant.
        assert!(tell(at, &a, &peers, Some(&peers[0]), "stop", "").is_none());
    }

    #[test]
    fn a_long_list_still_fits_an_answer() {
        let items = (0..5000).map(|i| (format!("{i:016x}"), "x".repeat(40)));
        let now = Playing {
            items: items.collect(),
            ..Default::default()
        };
        let text = text_of(&now);
        assert!(text.len() < MOST - 512 && parse(&text).items.len() > 500);
    }

    /// Asks the real network, so not for every run.
    #[test]
    #[ignore]
    fn a_service_shown_here_is_found() {
        show(45678);
        // Windows first asks whether the name is taken.
        thread::sleep(Duration::from_secs(2));
        let found = nearby();
        show(0);
        assert!(found.iter().any(|a| a.port() == 45678), "{found:?}");
    }
}
