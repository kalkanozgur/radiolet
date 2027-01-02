//! Signs in with Google and keeps the favorites, the lists and, if wanted, the history the same as
//! on the user's other devices, through the app's own files in the user's Drive (ADR-0015;
//! docs/data-format.md, §4).
use crate::{
    app, even_out, history,
    lang::{self, Text, t},
    lists, lock, net,
    remote::{self, Peer},
    settings, stations,
    sync::{self, LIMIT, Local, Writer, is_id},
};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Data::Json::JsonObject,
    Win32::{
        Foundation::{FILETIME, HLOCAL, HWND, LPARAM, LocalFree, POINT, SYSTEMTIME, WPARAM},
        Security::Cryptography::*,
        System::Time::*,
        UI::WindowsAndMessaging::*,
    },
    core::{HSTRING, h},
};

/// Given to the build, as they are not for the repository; without them nothing is offered.
const CLIENT: Option<&str> = option_env!("RADIOLET_GOOGLE_ID");
const SECRET: Option<&str> = option_env!("RADIOLET_GOOGLE_SECRET");
const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const DRIVE: &str = "https://www.googleapis.com/drive/v3/";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files/";
const FOLDER: &str = "application/vnd.google-apps.folder";

/// To the main window from the thread that talks to Google; `wParam` is a `STEP_*`.
pub const WM_SYNC: u32 = WM_APP + 13;
const STEP_TAKE: usize = 1;
const STEP_SIGNED_IN: usize = 2;
const STEP_STATUS: usize = 3;
const STEP_NOTE: usize = 4;
/// For the main window: when it runs out, the lists are synced.
pub const TIMER_SYNC: usize = 6;
const AT_START: u32 = 3_000;
const SOON: u32 = 30_000;
const OFTEN: u32 = 15 * 60_000;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Idle,
    Waiting,
    Busy,
    Done,
    Again,
    Offline,
    Full,
    Denied,
}

/// What is kept in `sync.txt`, always written as a whole.
#[derive(Clone, Debug, Default, PartialEq)]
struct State {
    device: String,
    /// The account the lines belong to; stays after signing out.
    account: String,
    email: String,
    /// Google's key for this device; empty when signed out or refused.
    refresh: String,
    signed_in: bool,
    /// Signs what this device tells the others on the network (ADR-0018).
    sign: Vec<u8>,
    history: bool,
    /// How far the server's clock is ahead, in ms.
    offset: i64,
    /// The lines are newer than the lists: writing those was cut off.
    pending: bool,
    /// The others' files as they were read last: id and MD5.
    files: FileSums,
    /// The first lines of those files, which say whose they are; by the id of the file.
    heads: FileSums,
    /// MD5 of the own file and hash of the lines in it.
    own: String,
    sent: String,
    lines: Vec<String>,
    /// The lists as the lines know them.
    seen: Local,
}

/// Files of Drive by id, with the MD5 they had.
type FileSums = Vec<(String, String)>;

static STATE: Mutex<Option<State>> = Mutex::new(None);
static STATUS: Mutex<Status> = Mutex::new(Status::Idle);
static BUSY: AtomicBool = AtomicBool::new(false);
static OWNER: AtomicIsize = AtomicIsize::new(0);
/// Bumped by every sign-in, so an older one that still waits gives up.
static SIGN_IN: AtomicU32 = AtomicU32::new(0);
/// Of the account in the state, never of one that still waits for a yes.
static ACCESS: Mutex<Option<Access>> = Mutex::new(None);
/// On the way to the UI thread: what was read, or who signed in with which key.
static TAKEN: Mutex<Option<Taken>> = Mutex::new(None);
static SIGNED_IN: Mutex<Option<(State, Access)>> = Mutex::new(None);

/// Google's short key and until when it is good.
type Access = (String, Instant);

struct Taken {
    /// Whose files they are, and whether their history was wanted.
    account: String,
    history: bool,
    read: Vec<String>,
    sums: FileSums,
    /// Of the files just read, and the files that only the user can write to.
    heads: FileSums,
    own: Vec<String>,
}

// --- time ---

pub fn parse_when(when: &str) -> Option<SYSTEMTIME> {
    let numbers: Option<Vec<u16>> = when
        .split(['-', ' ', ':'])
        .map(|n| n.parse().ok())
        .collect();
    let [year, month, day, hour, minute] = numbers?[..] else {
        return None;
    };
    Some(SYSTEMTIME {
        wYear: year,
        wMonth: month,
        wDay: day,
        wHour: hour,
        wMinute: minute,
        ..Default::default()
    })
}

/// Windows counts tenths of a microsecond from 1601.
const SINCE_1601: u64 = 11_644_473_600_000;

pub fn to_ms(time: &SYSTEMTIME) -> Option<u64> {
    let mut file = FILETIME::default();
    // SAFETY: both point to locals.
    unsafe { SystemTimeToFileTime(time, &mut file) }.ok()?;
    let ticks = (file.dwHighDateTime as u64) << 32 | file.dwLowDateTime as u64;
    (ticks / 10_000).checked_sub(SINCE_1601)
}

pub fn from_ms(ms: u64) -> SYSTEMTIME {
    let ticks = (ms + SINCE_1601) * 10_000;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut time = SYSTEMTIME::default();
    // SAFETY: both point to locals.
    let _ = unsafe { FileTimeToSystemTime(&file, &mut time) };
    time
}

pub fn shown(t: &SYSTEMTIME) -> String {
    format!(
        "{}-{:02}-{:02} {:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute
    )
}

fn ms_of(when: &str) -> Option<u64> {
    let (local, mut utc) = (parse_when(when)?, SYSTEMTIME::default());
    // SAFETY: both point to locals; no zone means the one of this computer.
    unsafe { TzSpecificLocalTimeToSystemTime(None, &local, &mut utc) }.ok()?;
    to_ms(&utc)
}

fn text_of(ms: u64) -> String {
    let (utc, mut local) = (from_ms(ms), SYSTEMTIME::default());
    // SAFETY: as above.
    let _ = unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local) };
    shown(&local)
}

fn clock() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_millis() as i64)
}

// --- keys ---

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    let pairs = text.as_bytes().chunks(2);
    let byte = |pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
    pairs.map(byte).collect()
}

pub fn random<const N: usize>() -> io::Result<String> {
    let mut bytes = [0; N];
    // SAFETY: fills the given buffer.
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok()?;
    Ok(hex(&bytes))
}

/// SHA-256 in the letters an address may have (base64url).
fn challenge(text: &str) -> io::Result<String> {
    let mut hash = [0; 32];
    let data = text.as_bytes();
    // SAFETY: the handle is a constant of Windows; the buffers know their lengths.
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut hash) }.ok()?;
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut to = String::new();
    for three in hash.chunks(3) {
        let bits = three
            .iter()
            .enumerate()
            .fold(0, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..=three.len() {
            to.push(LETTERS[(bits >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    Ok(to)
}

/// Locks the data to this user of this computer, or opens it again.
fn guard(data: &[u8], lock: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut to = CRYPT_INTEGER_BLOB::default();
    let quiet = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: `from` points to `data`, which is only read; Windows allocates `to`, which is copied
    // and then freed.
    unsafe {
        let done = if lock {
            CryptProtectData(&from, None, None, None, None, quiet, &mut to)
        } else {
            CryptUnprotectData(&from, None, None, None, None, quiet, &mut to)
        };
        done.ok()?;
        let bytes = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData.cast())));
        Some(bytes)
    }
}

// --- what is kept ---

fn path() -> PathBuf {
    stations::dir().join("sync.txt")
}

impl State {
    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        let mut lists = String::new();
        for line in text.lines() {
            let (name, value) = line.split_once('\t').unwrap_or((line, ""));
            match name {
                "account" => s.account = value.into(),
                "email" => s.email = value.into(),
                "signed_in" => s.signed_in = value == "1",
                "history" => s.history = value == "1",
                "pending" => s.pending = value == "1",
                "offset" => s.offset = value.parse().unwrap_or_default(),
                "own" => s.own = value.into(),
                "sent" => s.sent = value.into(),
                "file" => s
                    .files
                    .extend(value.split_once('\t').map(|(a, b)| (a.into(), b.into()))),
                "head" => s
                    .heads
                    .extend(value.split_once('\t').map(|(a, b)| (a.into(), b.into()))),
                // The device is locked in with its key: a copied folder is another device, and two
                // of them must not write the same file.
                "key" => {
                    let open = unhex(value).and_then(|v| guard(&v, false));
                    let open = open.and_then(|v| String::from_utf8(v).ok());
                    let open: Vec<_> = open.iter().flat_map(|v| v.split(' ')).collect();
                    if let [device, refresh, sign @ ..] = &open[..] {
                        (s.device, s.refresh) = ((*device).into(), (*refresh).into());
                        s.sign = sign.first().and_then(|v| unhex(v)).unwrap_or_default();
                    }
                }
                "line" => s.lines.push(value.into()),
                "fav" => s.seen.favorites.extend(history::parse(value)),
                "heard" => {
                    let all = s.seen.history.get_or_insert_default();
                    all.extend(history::parse(value));
                }
                "lists" => {
                    lists += value;
                    lists += "\n";
                }
                _ => {}
            }
        }
        s.seen.lists = lists::parse(&lists);
        if !is_id(&s.device) {
            (s.device, s.own, s.sent) = Default::default();
            s.files.clear();
        }
        s
    }

    fn text(&self) -> Option<String> {
        let key = format!("{} {} {}", self.device, self.refresh, hex(&self.sign));
        let key = guard(key.as_bytes(), true)?;
        let on = |on: bool| (on as u8).to_string();
        let mut text = String::new();
        let mut put = |name: &str, value: &str| {
            for line in value.lines() {
                text += &format!("{name}\t{line}\n");
            }
        };
        put("key", &hex(&key));
        put("account", &self.account);
        put("email", &self.email);
        put("signed_in", &on(self.signed_in));
        put("history", &on(self.history));
        put("pending", &on(self.pending));
        put("offset", &self.offset.to_string());
        put("own", &self.own);
        put("sent", &self.sent);
        for (id, md5) in &self.files {
            put("file", &format!("{id}\t{md5}"));
        }
        for (id, head) in &self.heads {
            put("head", &format!("{id}\t{head}"));
        }
        put("line", &self.lines.join("\n"));
        put("fav", &history::written(&self.seen.favorites));
        put("lists", &lists::written(&self.seen.lists));
        if let Some(heard) = &self.seen.history {
            put("heard", &history::written(heard));
        }
        Some(text)
    }

    fn save(&self) -> io::Result<()> {
        let text = self.text().ok_or(io::ErrorKind::Other)?;
        stations::replace(&path(), &text)
    }

    fn now(&self) -> u64 {
        (clock() + self.offset).max(0) as u64
    }

    fn file_name(&self) -> String {
        format!("radiolet-{}.txt", self.device)
    }

    /// Nothing of this account has been written down yet, so what was taken out elsewhere is not
    /// known.
    fn is_new(&self) -> bool {
        let seen = &self.seen;
        let heard = seen.history.as_ref().is_some_and(|h| !h.is_empty());
        !self.pending && seen.favorites.is_empty() && seen.lists.is_empty() && !heard
    }

    /// Writes the lists as the lines have them.
    fn put(&mut self) -> io::Result<()> {
        let local = local(self.history)?;
        let next = sync::apply(&self.lines, &local, text_of);
        if next != local {
            self.pending = true;
            self.save()?;
            stations::replace(&history::liked_path(), &history::written(&next.favorites))?;
            stations::replace(&lists::path(), &lists::written(&next.lists))?;
            if let Some(heard) = &next.history {
                stations::replace(&history::path(), &history::written(heard))?;
            }
            app(|a| a.levels.replace(next.loudness));
        }
        self.seen = crate::account::local(self.history)?;
        self.pending = false;
        self.save()
    }

    /// Writes down what changed here; needs no network.
    fn note(&mut self) -> io::Result<()> {
        if self.pending {
            return self.put();
        }
        let local = local(self.history)?;
        let by = Writer {
            device: &self.device,
            now: self.now(),
            ms: ms_of,
        };
        self.lines = sync::changes(&self.lines, &local, &self.seen, &by);
        self.seen = local;
        Ok(())
    }
}

/// The lists as they are on this computer. One that cannot be read must not look empty: its songs
/// would be taken out everywhere.
fn local(with_history: bool) -> io::Result<Local> {
    let read = |path: PathBuf| match fs::read_to_string(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        text => Ok(text.unwrap_or_default()),
    };
    let heard = with_history.then(|| read(history::path())).transpose()?;
    Ok(Local {
        favorites: history::parse(&read(history::liked_path())?),
        lists: lists::parse(&read(lists::path())?),
        history: heard.map(|text| history::parse(&text)),
        loudness: app(|a| a.levels.all().to_vec()),
    })
}

fn with<T>(what: impl FnOnce(&mut State) -> T) -> T {
    let mut state = lock(&STATE);
    what(state.get_or_insert_with(|| {
        let mut s = State::parse(&fs::read_to_string(path()).unwrap_or_default());
        if s.device.is_empty() {
            s.device = random::<8>().unwrap_or_default();
        }
        if s.sign.is_empty() {
            s.sign = remote::new_key().unwrap_or_default();
        }
        s
    }))
}

// --- Google ---

/// What an answer of Google is, or what the page says instead.
type Answered<T> = Result<T, Status>;

fn parsed(answer: net::Answer) -> Answered<JsonObject> {
    let text = String::from_utf8_lossy(&answer.body);
    JsonObject::Parse(&HSTRING::from(&*text)).map_err(|_| Status::Offline)
}

fn text_in(object: &JsonObject, name: &HSTRING) -> Answered<String> {
    let text = object.GetNamedString(name).map_err(|_| Status::Offline)?;
    Ok(text.to_string_lossy())
}

/// Asks for keys; `form` says what for.
fn keys(form: &str) -> Answered<JsonObject> {
    let (client, secret) = (CLIENT.unwrap_or_default(), SECRET.unwrap_or_default());
    let form = format!("client_id={client}&client_secret={secret}&{form}");
    let kind = "Content-Type: application/x-www-form-urlencoded";
    let answer =
        net::ask("POST", TOKEN, kind, form.as_bytes(), LIMIT).map_err(|_| Status::Offline)?;
    match answer.status {
        200 => parsed(answer),
        // The key was taken back, or has run out.
        400 | 401 => Err(Status::Again),
        _ => Err(Status::Offline),
    }
}

fn access_in(keys: &JsonObject) -> Answered<Access> {
    let access = text_in(keys, h!("access_token"))?;
    let seconds = keys.GetNamedNumber(h!("expires_in")).unwrap_or(0.0);
    let until = Instant::now() + Duration::from_secs(seconds.clamp(60.0, 86_400.0) as u64 - 60);
    Ok((access, until))
}

fn access() -> Answered<String> {
    if let Some((access, _)) = lock(&ACCESS)
        .as_ref()
        .filter(|(_, until)| Instant::now() < *until)
    {
        return Ok(access.clone());
    }
    let refresh = with(|s| s.refresh.clone());
    if refresh.is_empty() {
        return Err(Status::Again);
    }
    let form = format!("grant_type=refresh_token&refresh_token={refresh}");
    let new = access_in(&keys(&form)?)?;
    // Another account may have come meanwhile.
    with(|s| {
        if s.refresh == refresh {
            *lock(&ACCESS) = Some(new.clone());
        }
    });
    Ok(new.0)
}

struct File {
    id: String,
    name: String,
    folder: bool,
    size: usize,
    md5: String,
    /// Others may be able to write to it.
    shared: bool,
}

impl File {
    fn from(object: &JsonObject) -> Answered<Self> {
        let text = |name| text_in(object, name).unwrap_or_default();
        let id = text(h!("id"));
        // It becomes part of an address.
        let plain = |c: u8| c.is_ascii_alphanumeric() || c == b'-' || c == b'_';
        if id.is_empty() || !id.bytes().all(plain) {
            return Err(Status::Offline);
        }
        Ok(Self {
            id,
            name: text(h!("name")),
            folder: text(h!("mimeType")) == FOLDER,
            size: text(h!("size")).parse().unwrap_or_default(),
            md5: text(h!("md5Checksum")),
            shared: object.GetNamedBoolean(h!("shared")).unwrap_or(true),
        })
    }

    /// One that a device wrote.
    fn is_ours(&self) -> bool {
        let id = self.name.strip_prefix("radiolet-");
        id.and_then(|n| n.strip_suffix(".txt")).is_some_and(is_id)
    }
}

const FIELDS: &str = "id,name,mimeType,size,md5Checksum,shared";

/// One request to Drive, with the short key of an account.
fn drive(key: &str, method: &str, url: &str, kind: &str, body: &str) -> Answered<net::Answer> {
    let headers = format!("Authorization: Bearer {key}\r\nContent-Type: {kind}");
    let answer =
        net::ask(method, url, &headers, body.as_bytes(), LIMIT * 2).map_err(|_| Status::Offline)?;
    match answer.status {
        200 => Ok(answer),
        401 => {
            // The next try gets a new one.
            *lock(&ACCESS) = None;
            Err(Status::Offline)
        }
        _ => Err(Status::Offline),
    }
}

fn change(key: &str, method: &str, url: &str, kind: &str, body: &str) -> Answered<File> {
    File::from(&parsed(drive(key, method, url, kind, body)?)?)
}

/// The app's files and folder; the server's clock comes with them.
/// shortcut: the first 100, go on with nextPageToken if anyone has more devices.
fn files(key: &str) -> Answered<Vec<File>> {
    let url = format!("{DRIVE}files?q=trashed%3Dfalse&pageSize=100&fields=files({FIELDS})");
    let answer = drive(key, "GET", &url, "", "")?;
    if let Some(server) = answer.date.as_ref().and_then(to_ms) {
        with(|s| s.offset = server as i64 - clock());
    }
    let list = parsed(answer)?
        .GetNamedArray(h!("files"))
        .map_err(|_| Status::Offline)?;
    let all = (0..list.Size().unwrap_or_default()).filter_map(|i| list.GetObjectAt(i).ok());
    all.map(|object| File::from(&object)).collect()
}

/// The whole own file: the lines after who this is and how its signature is known.
fn body_of(s: &State) -> String {
    let name = std::env::var("COMPUTERNAME").unwrap_or_default();
    let name = name.replace(char::is_control, " ");
    let head = format!("\tWindows\t{name}\t{}\n", hex(remote::public(&s.sign)));
    sync::file_of(&s.device, &s.lines).replacen("\tWindows\n", &head, 1)
}

fn upload(key: &str, files: &[File], body: &str) -> Answered<String> {
    let name = with(|s| s.file_name());
    if body.len() > LIMIT {
        return Err(Status::Full);
    }
    let make = format!("{DRIVE}files?fields={FIELDS}");
    let json = "application/json";
    let id = match files.iter().find(|f| f.name == name) {
        Some(own) => own.id.clone(),
        None => {
            let folder = match files.iter().find(|f| f.folder) {
                Some(folder) => folder.id.clone(),
                None => {
                    let new = format!(r#"{{"name":"RadioLet","mimeType":"{FOLDER}"}}"#);
                    change(key, "POST", &make, json, &new)?.id
                }
            };
            let new =
                format!(r#"{{"name":"{name}","mimeType":"text/plain","parents":["{folder}"]}}"#);
            change(key, "POST", &make, json, &new)?.id
        }
    };
    let url = format!("{UPLOAD}{id}?uploadType=media&fields={FIELDS}");
    Ok(change(key, "PATCH", &url, "text/plain", body)?.md5)
}

fn hash(body: &str) -> String {
    let mut hasher = DefaultHasher::new();
    body.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn owner() -> HWND {
    HWND(OWNER.load(SeqCst) as _)
}

/// Lets the UI thread do a step, so that no list changes meanwhile, and waits for it.
fn step(step: usize) -> bool {
    // SAFETY: the window belongs to this process; without it the answer is 0.
    unsafe { SendMessageW(owner(), WM_SYNC, Some(WPARAM(step)), Some(LPARAM(0))) }.0 == 1
}

fn exchange() -> Answered<()> {
    let (name, account, history, known) = with(|s| {
        let known = s.files.clone();
        (s.file_name(), s.account.clone(), s.history, known)
    });
    // One key to the end: the songs of this account go nowhere else, whoever signs in meanwhile.
    let key = &access()?;
    let files = files(key)?;
    let others = files
        .iter()
        .filter(|f| f.name != name && f.is_ours() && f.size <= LIMIT);
    let (mut read, mut sums) = (Vec::new(), Vec::new());
    let (mut heads, mut own) = (Vec::new(), Vec::new());
    for file in others {
        let now = (file.id.clone(), file.md5.clone());
        if !known.contains(&now) {
            let url = format!("{DRIVE}files/{}?alt=media", file.id);
            let text = drive(key, "GET", &url, "", "")?;
            let text = String::from_utf8_lossy(&text.body).into_owned();
            let head = text.lines().next().unwrap_or_default();
            heads.push((file.id.clone(), head.into()));
            read.push(text);
        }
        if !file.shared {
            own.push(file.id.clone());
        }
        sums.push(now);
    }
    *lock(&TAKEN) = Some(Taken {
        account: account.clone(),
        history,
        read,
        sums,
        heads,
        own,
    });
    if !step(STEP_TAKE) {
        return Err(Status::Offline);
    }
    let ours = |s: &State| s.signed_in && s.account == account;
    let now = with(|s| ours(s).then(|| (body_of(s), s.sent.clone(), s.own.clone())));
    let (body, sent, own) = now.ok_or(Status::Offline)?;
    let hash = hash(&body);
    let there = files.iter().find(|f| f.name == name);
    if hash != sent || there.is_none_or(|f| f.md5 != own) {
        let md5 = upload(key, &files, &body)?;
        with(|s| {
            // Signed out meanwhile: that is not taken back.
            if ours(s) {
                (s.own, s.sent) = (md5, hash);
                let _ = s.save();
            }
        });
    }
    Ok(())
}

/// On the UI thread: joins what was read with what is here.
fn take() -> io::Result<()> {
    let Some(mut taken) = lock(&TAKEN).take() else {
        return Ok(());
    };
    with(|s| {
        if !s.signed_in || s.account != taken.account {
            return Err(io::ErrorKind::Other.into());
        }
        // At first what was taken out elsewhere, so that the songs here come after it and stay.
        if s.is_new() {
            taken.read.push(sync::file_of(&s.device, &s.lines));
            s.lines = sync::merge(&taken.read, s.now());
        }
        s.note()?;
        taken.read.push(sync::file_of(&s.device, &s.lines));
        s.lines = sync::merge(&taken.read, s.now());
        if !s.history {
            sync::without_history(&mut s.lines);
        }
        let new = |id: &String| taken.heads.iter().any(|h| h.0 == *id);
        s.heads.retain(|h| !new(&h.0));
        s.heads.append(&mut taken.heads);
        s.heads.retain(|h| taken.own.contains(&h.0));
        // Allowed meanwhile: the files that were passed over have to be read for their history.
        s.files = if s.history == taken.history {
            taken.sums
        } else {
            Vec::new()
        };
        s.put()
    })?;
    history::changed_elsewhere();
    even_out(owner());
    crate::refresh();
    Ok(())
}

fn report(status: Status) {
    *lock(&STATUS) = status;
    crate::post(OWNER.load(SeqCst), WM_SYNC, STEP_STATUS as u32);
}

/// Runs one at a time beside the UI thread and reports how it went.
fn work(what: impl FnOnce() -> Answered<Status> + Send + 'static) {
    if BUSY.swap(true, SeqCst) {
        return;
    }
    thread::spawn(move || do_work(what));
}

/// On a thread of its own, which has taken `BUSY`.
fn do_work(what: impl FnOnce() -> Answered<Status>) {
    report(Status::Busy);
    let status = what().unwrap_or_else(|e| e);
    if status == Status::Again {
        with(|s| s.refresh.clear());
    }
    BUSY.store(false, SeqCst);
    report(status);
}

pub fn sync() {
    set_timer(OFTEN);
    if with(|s| s.signed_in) {
        work(|| exchange().map(|()| Status::Done));
    }
}

fn set_timer(after: u32) {
    // SAFETY: a timer of our own window.
    unsafe { SetTimer(Some(owner()), TIMER_SYNC, after, None) };
}

// --- signing in ---

/// Waits for the browser to come back with Google's answer; the code in it.
fn answer(listener: &TcpListener, state: &str, turn: u32) -> Option<String> {
    listener.set_nonblocking(true).ok()?;
    let end = Instant::now() + Duration::from_secs(300);
    while Instant::now() < end && SIGN_IN.load(SeqCst) == turn {
        let Ok((mut stream, _)) = listener.accept() else {
            thread::sleep(Duration::from_millis(200));
            continue;
        };
        // A browser also opens connections it then does not use.
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut head = [0; 4096];
        let size = stream.read(&mut head).unwrap_or_default();
        let head = String::from_utf8_lossy(&head[..size]);
        let query = head
            .strip_prefix("GET /?")
            .and_then(|r| r.split(' ').next());
        let of = |name: &str| {
            let mut all = query?.split('&').filter_map(|p| p.split_once('='));
            all.find(|p| p.0 == name).map(|p| p.1.to_owned())
        };
        if of("state").as_deref() != Some(state) {
            continue;
        }
        // Without a title the tab would show the address, with the code in it.
        let words = format!("<title>Radiolet</title>{}", t(lang::BACK_TO_APP));
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{words}",
            words.len()
        );
        // It stays as the address had it, which is how it goes back to Google.
        // Google sends its slash as it is: 4/0A…
        let plain = |c: u8| c.is_ascii_alphanumeric() || b"%-._~/".contains(&c);
        return of("code").filter(|code| code.bytes().all(plain));
    }
    None
}

fn enter(history: bool, turn: u32) -> Answered<(State, Access)> {
    let failed = |_| Status::Denied;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(failed)?;
    let back = listener.local_addr().map_err(failed)?;
    let (state, secret) = (
        random::<16>().map_err(failed)?,
        random::<32>().map_err(failed)?,
    );
    let (client, hash) = (
        CLIENT.unwrap_or_default(),
        challenge(&secret).map_err(failed)?,
    );
    settings::open_web(&format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={client}&redirect_uri=http://{back}&response_type=code&scope={SCOPE}&state={state}&code_challenge={hash}&code_challenge_method=S256&prompt=select_account"
    ));
    let code = answer(&listener, &state, turn).ok_or(Status::Denied)?;
    let keys = keys(&format!(
        "grant_type=authorization_code&code={code}&code_verifier={secret}&redirect_uri=http://{back}"
    ))
    .map_err(|_| Status::Denied)?;
    // The user may leave the one permission unticked.
    if !text_in(&keys, h!("scope"))?.split(' ').any(|s| s == SCOPE) {
        return Err(Status::Denied);
    }
    let refresh = text_in(&keys, h!("refresh_token"))?;
    let access = access_in(&keys)?;
    let about = format!("{DRIVE}about?fields=user(permissionId,emailAddress)");
    let about = parsed(drive(&access.0, "GET", &about, "", "")?)?;
    let user = about
        .GetNamedObject(h!("user"))
        .map_err(|_| Status::Offline)?;
    let new = State {
        account: text_in(&user, h!("permissionId"))?,
        email: text_in(&user, h!("emailAddress")).unwrap_or_default(),
        refresh,
        signed_in: true,
        history,
        ..Default::default()
    };
    Ok((new, access))
}

fn sign_in(history: bool) {
    let turn = SIGN_IN.fetch_add(1, SeqCst) + 1;
    report(Status::Waiting);
    thread::spawn(move || {
        let entered = enter(history, turn);
        if SIGN_IN.load(SeqCst) != turn {
            return;
        }
        match entered {
            Ok(new) => {
                *lock(&SIGNED_IN) = Some(new);
                step(STEP_SIGNED_IN);
            }
            Err(status) => report(status),
        }
    });
}

/// On the UI thread. The songs here go to an account they were not in only after a yes.
fn signed_in() {
    let Some((new, access)) = lock(&SIGNED_IN).take() else {
        return;
    };
    let before = with(|s| s.account.clone());
    if !before.is_empty() && before != new.account {
        let question = HSTRING::from(lang::with(lang::ADD_TO_ACCOUNT, &new.email));
        // SAFETY: the texts outlive the call. No lock is held: timers go on meanwhile.
        let answer = unsafe {
            MessageBoxW(
                None,
                &question,
                crate::APP,
                MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND,
            )
        };
        if answer != IDYES {
            return report(Status::Idle);
        }
    }
    let saved = with(|s| {
        *lock(&ACCESS) = Some(access);
        if s.account == new.account {
            // Files already read are read again, as they may be wanted with their history now.
            s.files.clear();
            (s.email, s.refresh, s.signed_in) = (new.email, new.refresh, true);
            s.history = new.history;
        } else {
            *s = State {
                device: s.device.clone(),
                offset: s.offset,
                sign: std::mem::take(&mut s.sign),
                ..new
            };
        }
        s.save()
    });
    match saved {
        Ok(()) => sync(),
        Err(e) => crate::error_box(&lang::with(lang::FAILED, &e.to_string())),
    }
}

/// Takes the key for signing out of the own file, so that the other devices stop trusting it.
fn retire() -> Answered<()> {
    let key = &access()?;
    let all = files(key)?;
    with(|s| s.sign.clear());
    let (name, body) = with(|s| (s.file_name(), body_of(s)));
    if all.iter().any(|f| f.name == name) {
        upload(key, &all, &body)?;
    }
    Ok(())
}

/// The lists and what is known of them stay, so the same account goes on where it was.
fn leave(trash: bool) {
    let gone = move || {
        if trash {
            let key = &access()?;
            for file in files(key)?.iter().filter(|f| f.folder || f.is_ours()) {
                let url = format!("{DRIVE}files/{}?fields={FIELDS}", file.id);
                let trashed = r#"{"trashed":true}"#;
                // To the trash, where the user can still get it back. Those in the folder went along.
                change(key, "PATCH", &url, "application/json", trashed)?;
            }
        } else {
            // Without network the old key stays there, but nobody has its other half any more.
            let _ = retire();
        }
        with(|s| {
            s.signed_in = false;
            (s.refresh, s.own, s.sent) = Default::default();
            s.files.clear();
            s.heads.clear();
            s.sign = remote::new_key().unwrap_or_default();
            let _ = s.save();
        });
        *lock(&ACCESS) = None;
        Ok(Status::Idle)
    };
    thread::spawn(move || {
        // After the exchange that may be going on.
        while BUSY.swap(true, SeqCst) {
            thread::sleep(Duration::from_millis(100));
        }
        do_work(gone);
    });
}

// --- for the rest of the program, on the UI thread ---

pub fn start(hwnd: HWND) {
    OWNER.store(hwnd.0 as isize, SeqCst);
    if !path().exists() {
        return;
    }
    // Before anything changes in the lists, which would be taken for what was cut off.
    with(|s| {
        if s.pending {
            let _ = s.put();
        }
    });
    if CLIENT.is_some_and(|c| !c.is_empty()) {
        set_timer(AT_START);
    }
}

/// A list changed here; the other devices get it a little later.
pub fn changed() {
    if OWNER.load(SeqCst) != 0 && with(|s| s.signed_in) {
        set_timer(SOON);
        // Not at once: the caller may be holding the state of the app.
        crate::post(OWNER.load(SeqCst), WM_SYNC, STEP_NOTE as u32);
    }
}

fn note() {
    with(|s| {
        // One that fails is found again by the next exchange.
        if s.signed_in && !s.is_new() && s.note().is_ok() {
            let _ = s.save();
        }
    });
}

/// The user cleared the history, which goes for the other devices too. Called before it is gone.
pub fn clear_history() {
    with(|s| {
        // Signed out, it is for this computer alone.
        if s.signed_in && s.history && (s.is_new() || s.note().is_ok()) {
            s.lines = sync::cleared(&s.lines, &s.device, s.now());
            s.seen.history = Some(Vec::new());
            let _ = s.save();
        }
    });
    changed();
}

/// This device and its key for signing. None once Google refuses, as then nobody tells which devices
/// are still trusted.
pub fn me() -> Option<(String, Vec<u8>)> {
    with(|s| {
        (!s.refresh.is_empty() && !s.sign.is_empty()).then(|| (s.device.clone(), s.sign.clone()))
    })
}

pub fn device_id() -> Option<String> {
    with(|s| (s.signed_in && !s.refresh.is_empty() && !s.sign.is_empty()).then(|| s.device.clone()))
}

/// The other devices of the account that can be told something or tell this one.
pub fn peers() -> Vec<Peer> {
    with(|s| s.heads.iter().filter_map(|h| peer(&h.1)).collect())
}

fn peer(head: &str) -> Option<Peer> {
    let ["radiolet-sync", "1", id, kind, name, key, ..] = head.split('\t').collect::<Vec<_>>()[..]
    else {
        return None;
    };
    let key = unhex(key).filter(|k| k.len() == 64 && is_id(id))?;
    let name = if name.is_empty() { kind } else { name };
    let (id, name) = (id.into(), name.replace(char::is_control, " "));
    Some(Peer { id, name, key })
}

/// Whether clearing the history reaches the other devices.
pub fn shares_history() -> bool {
    with(|s| s.signed_in && s.history)
}

/// Whether the history goes along; without it this device neither writes nor carries any.
pub fn set_history(on: bool) {
    with(|s| {
        if s.account.is_empty() || s.history == on || !s.is_new() && s.note().is_err() {
            return;
        }
        s.history = on;
        s.seen.history = None;
        s.files.clear();
        if !on {
            sync::without_history(&mut s.lines);
        }
        let _ = s.save();
    });
    sync();
}

pub fn on_message(step: usize) -> bool {
    match step {
        STEP_TAKE => return take().is_ok(),
        STEP_SIGNED_IN => signed_in(),
        STEP_NOTE => note(),
        STEP_STATUS => {
            remote::refresh();
            settings::account_changed();
            crate::devices::account_changed();
        }
        _ => {}
    }
    true
}

pub fn on_timer() {
    sync();
}

/// The state for the row of the settings; none when this build cannot sign in.
pub fn status() -> Option<&'static str> {
    if CLIENT.is_none_or(str::is_empty) {
        return None;
    }
    let (signed_in, refused) = with(|s| (s.signed_in, s.refresh.is_empty()));
    let text: Text = match *lock(&STATUS) {
        Status::Waiting => lang::IN_BROWSER,
        Status::Denied => lang::NOT_SIGNED_IN,
        _ if !signed_in => lang::OFF,
        Status::Busy => lang::SYNCING,
        _ if refused => lang::CONNECT_AGAIN,
        Status::Offline => lang::NO_CONNECTION,
        Status::Full => lang::FILE_TOO_LARGE,
        _ => lang::UP_TO_DATE_LISTS,
    };
    Some(t(text))
}

/// What can be done with the account, as a menu at the row.
pub fn open(hwnd: HWND, at: POINT) {
    let (signed_in, refused, email, history) = with(|s| {
        (
            s.signed_in,
            s.refresh.is_empty(),
            s.email.clone(),
            s.history,
        )
    });
    let keeps = app(|a| a.settings.history);
    if !signed_in || refused {
        let mut names = vec![t(lang::SIGN_IN)];
        if keeps {
            names.push(t(lang::SIGN_IN_HISTORY));
        }
        if signed_in {
            names.push(t(lang::SIGN_OUT));
        }
        match settings::menu(hwnd, at, &names, settings::Marks::Any(0, usize::MAX)) {
            Some(i) if signed_in && i + 1 == names.len() => leave(false),
            Some(i) => sign_in(i == 1),
            None => {}
        }
        return;
    }
    let now = format!("{} ({email})", t(lang::SYNC_NOW));
    let mut names = vec![&*now, t(lang::SIGN_OUT), t(lang::SIGN_OUT_TRASH)];
    if keeps {
        names.push(t(lang::SYNC_HISTORY));
    }
    let marks = settings::Marks::Any((history as usize) << 3, usize::MAX);
    match settings::menu(hwnd, at, &names, marks) {
        Some(0) => sync(),
        Some(3) => set_history(!history),
        Some(i) => leave(i == 2),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{history::Heard, lists::List};

    #[test]
    fn the_state_survives_a_round_trip_and_a_copy_is_another_device() {
        let song = |song: &str| Heard {
            when: "2026-12-31 20:00".into(),
            station: "Eksen".into(),
            song: song.into(),
            facts: "rock, 1994".into(),
        };
        let s = State {
            device: "0123456789abcdef".into(),
            account: "7".into(),
            email: "someone@example.com".into(),
            refresh: "1//key".into(),
            signed_in: true,
            history: true,
            offset: -5,
            pending: true,
            files: vec![("a".into(), "b".into())],
            heads: vec![("a".into(), "radiolet-sync\t1\tx".into())],
            sign: vec![1, 2, 255],
            own: "c".into(),
            sent: "d".into(),
            lines: vec!["5\tx".into(), "6\ty".into()],
            seen: Local {
                favorites: vec![song("A - B")],
                lists: vec![List {
                    id: "3f9a0c51d2e87b46".into(),
                    name: "Gece".into(),
                    songs: vec![song("C - D")],
                }],
                history: Some(vec![song("E - F"), song("G - H")]),
                loudness: Vec::new(),
            },
        };
        let text = s.text().unwrap();
        assert!(!text.contains("1//key") && !text.contains("0123456789abcdef"));
        assert_eq!(State::parse(&text), s);
        // Windows opens the key for nobody else.
        let copied = State::parse(&text.replacen("key\t", "key\t00", 1));
        assert_eq!(
            (&*copied.device, &*copied.refresh, &*copied.own),
            ("", "", "")
        );
        assert_eq!((copied.lines, copied.files.len()), (s.lines, 0));
    }

    #[test]
    fn google_gets_the_hash_it_expects() {
        // The example of RFC 7636.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap(),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn a_local_time_comes_back() {
        let when = "2027-01-01 15:04";
        assert_eq!(text_of(ms_of(when).unwrap()), when);
        assert_eq!(ms_of("yesterday"), None);
        assert_eq!(shown(&from_ms(1_798_761_600_000)), "2027-01-01 00:00");
    }

    #[test]
    fn only_the_answer_to_our_question_counts() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let turn = SIGN_IN.load(SeqCst);
        let browser = thread::spawn(move || {
            let ask = |path: &str| {
                let mut s = std::net::TcpStream::connect(at).unwrap();
                write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                let mut text = String::new();
                let _ = s.read_to_string(&mut text);
                text
            };
            let others = ask("/favicon.ico") + &ask("/?code=bad&state=other");
            (others, ask("/?state=mine&code=4/0A_g-d&scope=x"))
        });
        assert_eq!(answer(&listener, "mine", turn).as_deref(), Some("4/0A_g-d"));
        let (others, ours) = browser.join().unwrap();
        assert!(others.is_empty() && ours.starts_with("HTTP/1.1 200"));
    }
}
