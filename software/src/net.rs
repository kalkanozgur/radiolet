//! Station search (radio-browser.info) and song titles (ICY metadata).
use crate::{
    history::same_as,
    lock,
    settings::search_words,
    stations::{Info, Station, is_stream_url},
    taste::STYLES,
};
use std::{
    collections::BTreeSet,
    ffi::c_void,
    ptr::null_mut,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    Data::Json::{JsonArray, JsonObject},
    Foundation::Uri,
    Storage::Streams::{Buffer, DataReader, IInputStream, InputStreamOptions},
    Web::Http::Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior},
    Web::Http::{
        HttpClient, HttpCompletionOption, HttpMethod, HttpRequestMessage, HttpResponseMessage,
        HttpStatusCode,
    },
    Win32::Foundation::{E_FAIL, SYSTEMTIME},
    Win32::Globalization::{
        FoldStringW, GEO_FRIENDLYNAME, GetGeoInfoEx, GetLocaleInfoEx, LOCALE_SISO3166CTRYNAME,
        MAP_COMPOSITE, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar,
    },
    Win32::Networking::WinHttp::*,
    Win32::System::Memory::{HeapOptimizeResources, HeapSetInformation},
    core::{Error, HSTRING, PCWSTR, Result, h, w},
};

const API: &str = "https://all.api.radio-browser.info/json/stations/search?hidebroken=true&order=clickcount&reverse=true&limit=40";
/// When MusicBrainz may be asked next: it takes one question a second from an address.
static BRAINZ_TURN: Mutex<Option<Instant>> = Mutex::new(None);
/// Enough while the service refuses four questions of five, as it did when it was measured.
const TRIES: u32 = 12;
/// A hundred recordings of a famous song were 1.4 MB.
const MOST_ANSWER: usize = 3_000_000;
const BY_URL: &str = "https://all.api.radio-browser.info/json/stations/byurl?url=";

/// Without this Windows stores streams on disk and answers a reconnect with the old audio.
pub fn client() -> Result<HttpClient> {
    let filter = HttpBaseProtocolFilter::new()?;
    let cache = filter.CacheControl()?;
    cache.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
    cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
    HttpClient::Create(&filter)
}

#[derive(Clone)]
pub struct Found {
    pub station: Station,
    pub info: Info,
    /// The line under the name: country, genres and bit rate.
    pub detail: String,
    pub clicks: u32,
    /// As the directory has it: "turkish", "english,german", or empty.
    pub language: String,
    /// All its tags, before `Info` keeps the first few.
    pub raw_tags: String,
    /// Bit rate in kbit/s; 0 when the directory does not know.
    pub rate: u32,
    /// What a suggestion is there for: "", "near", "abroad" or "surprise".
    pub why: &'static str,
}

fn geo_name(code: &str) -> Option<String> {
    let code = HSTRING::from(code);
    let mut name = [0u16; 80];
    // SAFETY: both buffers outlive the call, which gets the length of the output.
    let n = unsafe { GetGeoInfoEx(&code, GEO_FRIENDLYNAME, Some(&mut name)) };
    (n > 1).then(|| String::from_utf16_lossy(&name[..n as usize - 1]))
}

/// The country's name in the language of Windows, or the code itself.
pub fn country_name(code: &str) -> String {
    geo_name(code).unwrap_or_else(|| code.into())
}

/// The country of the date and number format. Windows' "location" setting stays at the United
/// States on many English installs, so it says less about the listener.
pub fn home_country() -> String {
    let mut code = [0u16; 16];
    // SAFETY: no locale name means the user's own; the buffer has its real length.
    let n = unsafe { GetLocaleInfoEx(None, LOCALE_SISO3166CTRYNAME, Some(&mut code)) };
    let code = String::from_utf16_lossy(&code[..(n.max(1) - 1) as usize]);
    Info::new(&code, "").country
}

fn detail(country: &str, tags: &[String], rate: u32) -> String {
    let mut parts = Vec::new();
    if !country.is_empty() {
        parts.push(country.to_owned());
    }
    if !tags.is_empty() {
        parts.push(tags[..tags.len().min(2)].join(", "));
    }
    if rate > 0 {
        parts.push(format!("{rate} kbps"));
    }
    parts.join(" \u{b7} ")
}

/// Whether Deezer's open catalogue knows the song: the shops themselves do not tell a program.
pub fn is_released(words: &str) -> Result<bool> {
    let words = Uri::EscapeComponent(&HSTRING::from(words))?.to_string_lossy();
    let url = format!("https://api.deezer.com/search?limit=1&q={words}");
    let response = client()?.GetAsync(&Uri::CreateUri(&url.into())?)?.join()?;
    response.EnsureSuccessStatusCode()?;
    let answer = JsonObject::Parse(&response.Content()?.ReadAsStringAsync()?.join()?)?;
    Ok(answer.GetNamedNumber(h!("total"))? > 0.0)
}

fn escape(text: &str) -> Result<String> {
    Ok(Uri::EscapeComponent(&HSTRING::from(text))?.to_string_lossy())
}

fn get_array(url: String) -> Result<JsonArray> {
    let client = client()?;
    client
        .DefaultRequestHeaders()?
        .UserAgent()?
        .TryParseAdd(h!("radiolet/0.1"))?;
    let response = client.GetAsync(&Uri::CreateUri(&url.into())?)?.join()?;
    response.EnsureSuccessStatusCode()?;
    JsonArray::Parse(&response.Content()?.ReadAsStringAsync()?.join()?)
}

fn stations_at(url: String) -> Result<Vec<Found>> {
    let list = get_array(url)?;
    let mut found = Vec::new();
    for i in 0..list.Size()? {
        let o = list.GetObjectAt(i)?;
        let text = |key| {
            o.GetNamedString(key)
                .map(|s| s.to_string_lossy().trim().to_owned())
                .unwrap_or_default()
        };
        let station = Station {
            name: text(h!("name")),
            url: text(h!("url_resolved")),
        };
        if station.name.is_empty() || !is_stream_url(&station.url) {
            continue;
        }
        let rate = o.GetNamedNumber(h!("bitrate")).unwrap_or(0.0) as u32;
        let raw_tags = text(h!("tags"));
        let info = Info::new(&text(h!("countrycode")), &raw_tags);
        let place = if info.country.is_empty() {
            String::new()
        } else {
            country_name(&info.country)
        };
        let detail = detail(&place, &info.tags, rate);
        found.push(Found {
            station,
            info,
            detail,
            clicks: o.GetNamedNumber(h!("clickcount")).unwrap_or(0.0) as u32,
            language: text(h!("language")).to_lowercase(),
            raw_tags,
            rate,
            why: "",
        });
    }
    Ok(found)
}

fn filtered(url: String, country: &str) -> Result<Vec<Found>> {
    // An empty code is a filter too: it finds only stations without a country.
    if country.is_empty() {
        stations_at(url)
    } else {
        stations_at(format!("{url}&countrycode={country}"))
    }
}

/// The most played stations whose name has `query`, in one country when `country` is given.
pub fn search(query: &str, country: &str) -> Result<Vec<Found>> {
    filtered(format!("{API}&name={}", escape(query)?), country)
}

/// The most played stations of one genre.
pub fn tagged(tag: &str, country: &str) -> Result<Vec<Found>> {
    filtered(format!("{API}&tag={}&tagExact=true", escape(tag)?), country)
}

/// The name of an artist and the genres a catalogue gives them.
pub type Artist = (String, Vec<String>);

/// The tags MusicBrainz' listeners gave an artist of exactly this name; none when it has no
/// such artist.
pub fn artist_tags(artist: &str) -> Result<Vec<String>> {
    let first = brainz_artists(artist, 1)?.into_iter().next();
    let same = first.filter(|(name, _)| name.to_lowercase() == artist.to_lowercase());
    Ok(same.map(|(_, tags)| tags).unwrap_or_default())
}

/// One answer of MusicBrainz, which asks for a name with a way to reach the program. When the
/// service is full it refuses most questions, so it is asked up to `tries` times, as long as the
/// answer is `wanted`.
fn ask_brainz(path: &str, tries: u32, wanted: &dyn Fn() -> bool) -> Result<Vec<u8>> {
    let client = client()?;
    let agent = HSTRING::from(concat!(
        "radiolet/",
        env!("CARGO_PKG_VERSION"),
        " (https://github.com/kalkanozgur/radiolet)"
    ));
    client
        .DefaultRequestHeaders()?
        .UserAgent()?
        .TryParseAdd(&agent)?;
    let url = HSTRING::from(format!("https://musicbrainz.org/ws/2/{path}&fmt=json"));
    for _ in 0..tries {
        let now = Instant::now();
        let at = {
            let mut turn = lock(&BRAINZ_TURN);
            let at = turn.map_or(now, |next| next.max(now));
            *turn = Some(at + Duration::from_millis(1100));
            at
        };
        std::thread::sleep(at - now);
        if !wanted() {
            break;
        }
        let response = client
            .GetWithOptionAsync(
                &Uri::CreateUri(&url)?,
                HttpCompletionOption::ResponseHeadersRead,
            )?
            .join()?;
        if response.StatusCode()? == HttpStatusCode::ServiceUnavailable {
            continue;
        }
        response.EnsureSuccessStatusCode()?;
        return body(&response, MOST_ANSWER);
    }
    Err(windows::core::Error::from_hresult(
        windows::Win32::Foundation::E_ABORT,
    ))
}

/// Names and tags, the tag given most often first, of up to `most` artists MusicBrainz finds.
pub fn brainz_artists(artist: &str, most: u32) -> Result<Vec<Artist>> {
    // Quotes and backslashes would end the phrase in the service's query language.
    let phrase = format!("artist:\"{}\"", artist.replace(['"', '\\'], " "));
    let path = format!("artist?limit={most}&query={}", escape(&phrase)?);
    let answer = parsed(&ask_brainz(&path, 4, &|| true)?)?;
    let list = answer.GetNamedArray(h!("artists"))?;
    let mut artists = Vec::new();
    for i in 0..list.Size()? {
        let artist = list.GetObjectAt(i)?;
        let mut tags = Vec::new();
        if let Ok(list) = artist.GetNamedArray(h!("tags")) {
            for i in 0..list.Size()? {
                let tag = list.GetObjectAt(i)?;
                let count = tag.GetNamedNumber(h!("count")).unwrap_or(0.0);
                tags.push((count, tag.GetNamedString(h!("name"))?.to_string_lossy()));
            }
        }
        // Voted down as often as up, a tag says nothing.
        tags.retain(|(count, _)| *count > 0.0);
        tags.sort_by(|a, b| b.0.total_cmp(&a.0));
        artists.push((
            artist.GetNamedString(h!("name"))?.to_string_lossy(),
            tags.into_iter().map(|(_, name)| name).collect(),
        ));
    }
    Ok(artists)
}

/// Names and genre of the artists iTunes finds.
pub fn itunes_artists(words: &str) -> Result<Vec<Artist>> {
    let url = format!(
        "https://itunes.apple.com/search?media=music&entity=musicArtist&limit=20&term={}",
        escape(words)?
    );
    let response = client()?.GetAsync(&Uri::CreateUri(&url.into())?)?.join()?;
    response.EnsureSuccessStatusCode()?;
    let answer = JsonObject::Parse(&response.Content()?.ReadAsStringAsync()?.join()?)?;
    let list = answer.GetNamedArray(h!("results"))?;
    let mut artists = Vec::new();
    for i in 0..list.Size()? {
        let artist = list.GetObjectAt(i)?;
        let text = |key| artist.GetNamedString(key).map(|s| s.to_string_lossy());
        if let (Ok(name), Ok(genre)) = (text(h!("artistName")), text(h!("primaryGenreName"))) {
            artists.push((name, vec![genre]));
        }
    }
    Ok(artists)
}

/// The most played English-language stations of one genre, anywhere.
pub fn tagged_english(tag: &str) -> Result<Vec<Found>> {
    stations_at(format!(
        "{API}&tag={}&tagExact=true&language=english",
        escape(tag)?
    ))
}

/// Whether the directory may be asked about a stream by its address: not when that has a password
/// or a key in it, nor when it leads into a home network. The same rule as in Net.kt and net.js.
/// shortcut: a key inside the path looks like any other path, ask by name alone if that matters.
fn may_ask(url: &str) -> bool {
    let address = url.to_ascii_lowercase();
    let host = address.split('/').nth(2).unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default();
    let second = |rest: &str| rest.split('.').next().and_then(|n| n.parse::<u8>().ok());
    let at_home = ["10.", "127.", "192.168.", "169.254."]
        .iter()
        .any(|start| host.starts_with(start))
        || [".local", ".lan", ".home", ".internal"]
            .iter()
            .any(|end| host.ends_with(end))
        || matches!(host.strip_prefix("172.").and_then(second), Some(16..=31));
    host.contains('.') && !at_home && !address.contains(['?', '#', '@'])
}

/// What the directory knows about an address; none when it is not listed there.
pub fn info_of(url: &str) -> Result<Option<Info>> {
    if !may_ask(url) {
        return Ok(None);
    }
    let found = stations_at(format!("{BY_URL}{}", escape(url)?))?;
    Ok(found
        .into_iter()
        .map(|f| f.info)
        .find(|i| !i.tags.is_empty()))
}

/// The address of the logo the directory has for a station: by its stream address, or else by
/// its exact name, because the directory often knows another address.
pub fn logo_of(url: &str, name: &str) -> Result<Option<String>> {
    if may_ask(url)
        && let Some(logo) = logo_in(format!("{BY_URL}{}", escape(url)?))?
    {
        return Ok(Some(logo));
    }
    logo_in(format!("{API}&nameExact=true&name={}", escape(name)?))
}

fn logo_in(url: String) -> Result<Option<String>> {
    let list = get_array(url)?;
    for i in 0..list.Size()? {
        let logo = list.GetObjectAt(i)?.GetNamedString(h!("favicon"));
        let logo = logo.map(|s| s.to_string_lossy()).unwrap_or_default();
        if logo.starts_with("https://") || logo.starts_with("http://") {
            return Ok(Some(logo));
        }
    }
    Ok(None)
}

/// Something WinHTTP opened; closed when it goes.
struct Opened(*mut c_void);

impl Opened {
    fn new(handle: *mut c_void) -> Result<Self> {
        if handle.is_null() {
            return Err(Error::from_thread());
        }
        Ok(Self(handle))
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and nothing uses it any more.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// A playlist and the address it came from in the end: what it names is relative to that.
pub fn playlist(url: &str) -> Result<(Uri, Vec<u8>)> {
    let request = HttpRequestMessage::Create(&HttpMethod::Get()?, &Uri::CreateUri(&url.into())?)?;
    // Not the whole answer at once: it may turn out to be a stream without an end.
    let response = client()?
        .SendRequestWithOptionAsync(&request, HttpCompletionOption::ResponseHeadersRead)?
        .join()?;
    response.EnsureSuccessStatusCode()?;
    let address = response.RequestMessage()?.RequestUri()?;
    Ok((address, body(&response, 1 << 18)?))
}

/// An address as a playlist gives it, whole.
pub fn joined(base: &Uri, address: &str) -> Result<String> {
    let whole = base.CombineUri(&address.into())?.AbsoluteCanonicalUri()?;
    Ok(whole.to_string_lossy())
}

/// A whole small file; more than `most` bytes is an error, so is nothing.
///
/// Not with `client`: it keeps some 0.3 MB for every server it ever met, and covers come from
/// hundreds of them.
pub fn bytes(url: &str, most: usize) -> Result<Vec<u8>> {
    let answer = ask("GET", url, "", &[], most)?;
    let good = answer.status == 200 && !answer.body.is_empty();
    good.then_some(answer.body).ok_or(E_FAIL.into())
}

pub struct Answer {
    pub status: u32,
    /// The clock of the server.
    pub date: Option<SYSTEMTIME>,
    pub body: Vec<u8>,
}

/// One request; `headers` are lines of their own, and with any it follows no other address.
pub fn ask(method: &str, url: &str, headers: &str, body: &[u8], most: usize) -> Result<Answer> {
    let uri = Uri::CreateUri(&url.into())?;
    // Windows has escaped it already; WinHTTP leaves the letters after the "?" as they are.
    let whole = uri.AbsoluteCanonicalUri()?.to_string_lossy();
    let path = whole
        .split('#')
        .next()
        .and_then(|u| u.splitn(4, '/').nth(3));
    let path = format!("/{}", path.unwrap_or_default());
    let mut flags = WINHTTP_FLAG_ESCAPE_DISABLE;
    if uri.SchemeName()? == *h!("https") {
        flags |= WINHTTP_FLAG_SECURE;
    }
    let mut part = vec![0; 16384];
    let mut all = Vec::new();
    // SAFETY: the texts outlive the calls, the handles close in the opposite order, and every
    // buffer is given with its real length.
    unsafe {
        let proxy = WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY;
        let session = WinHttpOpen(w!("radiolet/0.1"), proxy, PCWSTR::null(), PCWSTR::null(), 0);
        let session = Opened::new(session)?;
        let server = WinHttpConnect(session.0, &uri.Host()?, uri.Port()? as u16, 0);
        let server = Opened::new(server)?;
        let request = Opened::new(WinHttpOpenRequest(
            server.0,
            &HSTRING::from(method),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))?;
        let lines: Vec<u16> = headers.encode_utf16().collect();
        if !headers.is_empty() {
            // They may hold a key that is for this server only.
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
            let policy = WINHTTP_OPTION_REDIRECT_POLICY;
            WinHttpSetOption(Some(request.0), policy, Some(&never))?;
        }
        let lines = (!headers.is_empty()).then_some(&lines[..]);
        let data = (!body.is_empty()).then_some(body.as_ptr().cast());
        let size = body.len() as u32;
        WinHttpSendRequest(request.0, lines, data, size, size, 0)?;
        WinHttpReceiveResponse(request.0, null_mut())?;
        let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            null_mut(),
        )?;
        let (mut date, mut size) = (SYSTEMTIME::default(), size_of::<SYSTEMTIME>() as u32);
        let dated = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_DATE | WINHTTP_QUERY_FLAG_SYSTEMTIME,
            PCWSTR::null(),
            Some((&raw mut date).cast()),
            &mut size,
            null_mut(),
        );
        loop {
            let mut got = 0;
            WinHttpReadData(request.0, part.as_mut_ptr().cast(), 16384, &mut got)?;
            if got == 0 {
                return Ok(Answer {
                    status,
                    date: dated.is_ok().then_some(date),
                    body: all,
                });
            }
            if all.len() + got as usize > most {
                return Err(E_FAIL.into());
            }
            all.extend_from_slice(&part[..got as usize]);
        }
    }
}

/// Gives Windows back what the heap holds free: reading one long answer leaves up to 8 MB.
fn tidy_heap() {
    let version_and_flags = [1u32, 0];
    // SAFETY: the structure this question takes is these two numbers; no heap means all of them.
    let _ = unsafe {
        HeapSetInformation(
            None,
            HeapOptimizeResources,
            Some(version_and_flags.as_ptr().cast()),
            size_of_val(&version_and_flags),
        )
    };
}

/// All of an answer; fails when there is nothing, or more than `most` bytes.
fn body(response: &HttpResponseMessage, most: usize) -> Result<Vec<u8>> {
    let stream = response.Content()?.ReadAsInputStreamAsync()?.join()?;
    let mut all = Vec::new();
    loop {
        let part = read(&stream, 16384)?;
        if part.is_empty() && !all.is_empty() {
            return Ok(all);
        }
        if part.is_empty() || all.len() + part.len() > most {
            return Err(E_FAIL.into());
        }
        all.extend(part);
    }
}

/// A song MusicBrainz knows: its artist, the year it came out, and the albums it is on, the
/// likeliest cover first.
#[derive(Debug, PartialEq)]
pub struct Track {
    artist: String,
    pub year: String,
    albums: Vec<String>,
}

/// One of the recordings MusicBrainz answers with; `artist_id` is its own name for the first artist.
struct Recording {
    artist: String,
    artist_id: String,
    title: String,
    date: String,
    albums: Vec<Album>,
}

/// The lower the rank, the likelier it has the cover people know: an official album of the artist's
/// own.
struct Album {
    id: String,
    rank: u32,
    date: String,
}

/// The words of a name in small letters without their accents.
fn words_of(text: &str) -> BTreeSet<String> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    // One letter becomes at most four: itself and its accents.
    let mut apart = vec![0; wide.len() * 4];
    // SAFETY: both buffers are locals that outlive the call.
    let length = unsafe { FoldStringW(MAP_COMPOSITE, &wide, Some(&mut apart)) };
    let mut plain = String::from_utf16_lossy(&apart[..length.max(0) as usize]).to_lowercase();
    plain.retain(|c| !('\u{300}'..='\u{36f}').contains(&c));
    plain
        .replace('ı', "i")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// Without guests and what stands in brackets, which only some write.
fn bare(text: &str) -> String {
    let words = search_words(text);
    let guest = |w: &str| {
        matches!(
            w.trim_end_matches('.').to_lowercase().as_str(),
            "feat" | "ft"
        )
    };
    let own = words.split(' ').enumerate();
    let own = own.take_while(|(i, w)| *i == 0 || !guest(w));
    own.map(|(_, w)| w).collect::<Vec<_>>().join(" ")
}

/// The two names in "Artist - Title". What follows a second dash is a remark.
fn names_in(song: &str) -> Option<(String, String)> {
    let mut names = song.split(" - ").map(bare);
    let (first, second) = (names.next()?, names.next()?);
    let empty = words_of(&first).is_empty() || words_of(&second).is_empty();
    (!empty).then_some((first, second))
}

/// The song among the recordings found: a catalogue this large always finds something. The whole
/// title has to be the same, and one artist's words all among the other's. Some stations write the
/// title first.
fn matching(song: &str, found: &[Recording]) -> Option<Track> {
    let (first, second) = names_in(song)?;
    let (first, second) = (words_of(&first), words_of(&second));
    let same = |artist: &BTreeSet<String>, title: &BTreeSet<String>| -> Vec<&Recording> {
        let fits = |it: &&Recording| {
            let credit = words_of(&it.artist);
            words_of(&bare(&it.title)) == *title
                && !credit.is_empty()
                && (credit.is_superset(artist) || artist.is_superset(&credit))
        };
        found.iter().filter(fits).collect()
    };
    let mut same_songs = same(&first, &second);
    if same_songs.is_empty() {
        same_songs = same(&second, &first);
    }
    let mut albums: Vec<_> = same_songs.iter().flat_map(|it| &it.albums).collect();
    // Those without a date last.
    albums.sort_by_key(|a| (a.rank, a.date.is_empty(), &a.date));
    let mut ids: Vec<String> = Vec::new();
    for album in albums {
        if !ids.contains(&album.id) {
            ids.push(album.id.clone());
        }
    }
    let dates = same_songs
        .iter()
        .map(|it| &it.date)
        .filter(|d| !d.is_empty());
    Some(Track {
        artist: same_songs.first()?.artist_id.clone(),
        year: dates.min().cloned().unwrap_or_default(),
        albums: ids,
    })
}

fn parsed(json: &[u8]) -> Result<JsonObject> {
    JsonObject::Parse(&HSTRING::from(&*String::from_utf8_lossy(json)))
}

/// The objects one level inside an answer, one by one: a hundred recordings parsed together take
/// 20 MB.
fn inner_objects(json: &[u8]) -> Vec<&[u8]> {
    let (mut depth, mut start) = (0, 0);
    let (mut quoted, mut escaped) = (false, false);
    let mut found = Vec::new();
    for (i, byte) in json.iter().enumerate() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => quoted = !quoted,
            _ if quoted => {}
            b'{' => {
                depth += 1;
                if depth == 2 {
                    start = i;
                }
            }
            b'}' => {
                if depth == 2 {
                    found.push(&json[start..=i]);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    found
}

/// A text of an answer, or nothing.
fn text(it: &JsonObject, name: &HSTRING) -> String {
    let text = it.GetNamedString(name).map(|s| s.to_string_lossy());
    text.unwrap_or_default()
}

/// The objects of a list in an answer; none when there is no such list.
fn objects(it: &JsonObject, name: &HSTRING) -> Vec<JsonObject> {
    let Ok(list) = it.GetNamedArray(name) else {
        return Vec::new();
    };
    let all = 0..list.Size().unwrap_or(0);
    all.filter_map(|i| list.GetObjectAt(i).ok()).collect()
}

fn album(release: &JsonObject) -> Option<Album> {
    let group = release.GetNamedObject(h!("release-group")).ok()?;
    let kinds = group.GetNamedArray(h!("secondary-types"));
    let kinds = kinds.and_then(|k| k.Stringify()).unwrap_or_default();
    let kinds = kinds.to_string_lossy();
    let by = objects(release, h!("artist-credit"));
    let mixed = kinds.contains("Compilation")
        || by.iter().any(|a| text(a, h!("name")) == "Various Artists");
    let mut rank = match text(&group, h!("primary-type")).as_str() {
        "Album" => 0,
        "Single" | "EP" => 1,
        _ => 2,
    };
    rank += if text(release, h!("status")) == "Official" {
        0
    } else {
        12
    };
    rank += if mixed { 6 } else { 0 };
    rank += if kinds.contains('"') { 3 } else { 0 };
    Some(Album {
        id: text(&group, h!("id")),
        rank,
        date: text(release, h!("date")),
    })
}

fn recording(it: &JsonObject) -> Option<Recording> {
    let artists = objects(it, h!("artist-credit"));
    let first = artists.first()?.GetNamedObject(h!("artist")).ok()?;
    let names: Vec<_> = artists.iter().map(|a| text(a, h!("name"))).collect();
    Some(Recording {
        artist: names.join(" "),
        artist_id: text(&first, h!("id")),
        title: text(it, h!("title")),
        date: text(it, h!("first-release-date")),
        albums: objects(it, h!("releases"))
            .iter()
            .filter_map(album)
            .collect(),
    })
}

/// What MusicBrainz knows of "Artist - Title". It may take as many seconds as there are tries.
pub fn find_track(song: &str, wanted: &dyn Fn() -> bool) -> Result<Option<Track>> {
    let Some((first, second)) = names_in(song) else {
        return Ok(None);
    };
    // Without what means something in the service's query language.
    let plain =
        |name: &str| same_as(&name.replace(|c: char| "-+&|!(){}[]^\"~*?:\\/".contains(c), " "));
    let (first, second) = (plain(&first), plain(&second));
    let question =
        |artist: &str, title: &str| format!("(recording:\"{title}\" AND artist:({artist}))");
    let query = format!(
        "{} OR {}",
        question(&first, &second),
        question(&second, &first)
    );
    // Famous songs have hundreds of recordings, and the one people know may be anywhere among the
    // first hundred.
    let path = format!("recording?limit=100&query={}", escape(&query)?);
    let track = {
        let answer = ask_brainz(&path, TRIES, wanted)?;
        let found = inner_objects(&answer).into_iter();
        let found = found.filter_map(|json| recording(&parsed(json).ok()?));
        let found: Vec<_> = found.collect();
        matching(song, &found)
    };
    tidy_heap();
    Ok(track)
}

/// The genre most people give an artist, rather one the station directory has too.
fn likeliest(genres: Vec<(f64, String)>) -> String {
    let known = |name: &String| STYLES.contains(&name.as_str());
    let most = genres
        .into_iter()
        // The first of equals.
        .rev()
        .max_by(|a, b| a.0.total_cmp(&b.0).then(known(&a.1).cmp(&known(&b.1))));
    most.map(|(_, name)| name).unwrap_or_default()
}

pub fn genre_of(track: &Track, wanted: &dyn Fn() -> bool) -> Result<String> {
    let path = format!("artist/{}?inc=genres", track.artist);
    let answer = parsed(&ask_brainz(&path, TRIES, wanted)?)?;
    let genres = objects(&answer, h!("genres"));
    let genre = |g: &JsonObject| {
        (
            g.GetNamedNumber(h!("count")).unwrap_or(0.0),
            text(g, h!("name")),
        )
    };
    Ok(likeliest(genres.iter().map(genre).collect()))
}

/// The cover of the first album that has one in the Cover Art Archive.
pub fn cover_of(track: &Track) -> Option<Vec<u8>> {
    track.albums.iter().take(3).find_map(|id| {
        let url = format!("https://coverartarchive.org/release-group/{id}/front-250");
        bytes(&url, 200_000).ok()
    })
}

/// Both come from the network: a short genre without control characters and a four-digit year.
pub fn facts(genre: &str, date: &str) -> String {
    let mut genre: String = genre.chars().filter(|c| !c.is_control()).take(24).collect();
    if let Some(first) = genre.chars().next() {
        genre.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
    }
    let year = date
        .get(..4)
        .filter(|y| y.bytes().all(|b| b.is_ascii_digit()) && *y != "0000");
    let parts = [Some(genre.trim()).filter(|g| !g.is_empty()), year];
    parts
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

fn read(stream: &IInputStream, count: u32) -> Result<Vec<u8>> {
    let buffer = Buffer::Create(count)?;
    let got = stream
        .ReadAsync(&buffer, count, InputStreamOptions::None)?
        .join()?;
    let mut bytes = vec![0; got.Length()? as usize];
    DataReader::FromBuffer(&got)?.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

/// Audio bytes between two titles, or 0 when the station does not send any.
pub fn title_interval(response: &HttpResponseMessage) -> Result<u32> {
    let value = response.Headers()?.Lookup(h!("icy-metaint"));
    Ok(value
        .ok()
        .and_then(|v| v.to_string_lossy().trim().parse::<u32>().ok())
        .filter(|n| (1..=1 << 20).contains(n))
        .unwrap_or(0))
}

/// Reads just far enough into the stream to get one title, then hangs up.
/// `Ok(None)` means the station does not send titles at all.
pub fn song_title(url: &str) -> Result<Option<String>> {
    let client = client()?;
    let request = HttpRequestMessage::Create(&HttpMethod::Get()?, &Uri::CreateUri(&url.into())?)?;
    request
        .Headers()?
        .TryAppendWithoutValidation(h!("Icy-MetaData"), h!("1"))?;
    let response = client
        .SendRequestWithOptionAsync(&request, HttpCompletionOption::ResponseHeadersRead)?
        .join()?;
    response.EnsureSuccessStatusCode()?;
    let interval = title_interval(&response)?;
    if interval == 0 {
        response.Close()?;
        return Ok(None);
    }
    let stream = response.Content()?.ReadAsInputStreamAsync()?.join()?;
    let head = read(&stream, interval + 1)?;
    let size = if head.len() as u32 == interval + 1 {
        head[interval as usize] as u32 * 16
    } else {
        0
    };
    let title = if size > 0 {
        parse_title(&decode(&read(&stream, size)?))
    } else {
        String::new()
    };
    response.Close()?;
    Ok(Some(title))
}

/// Titles are UTF-8 or, on older Turkish servers, Windows-1254.
pub fn decode(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.into();
    }
    let mut wide = vec![0u16; bytes.len()];
    // SAFETY: `wide` holds one unit per input byte, the most this code page can produce.
    let n = unsafe {
        MultiByteToWideChar(
            1254,
            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
            bytes,
            Some(&mut wide),
        )
    };
    String::from_utf16_lossy(&wide[..n as usize])
}

pub fn parse_title(meta: &str) -> String {
    let Some((_, rest)) = meta.split_once("StreamTitle='") else {
        return String::new();
    };
    let title = rest
        .split_once("';")
        .map_or(rest.trim_end_matches(['\0', '\'']), |(t, _)| t)
        .trim();
    if title == "-" {
        String::new()
    } else {
        // Some stations put a tab between artist and song.
        title.replace('\t', " - ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_small_file_counts() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let (mut stream, mut asked) = (stream.unwrap(), [0; 1024]);
                let n = stream.read(&mut asked).unwrap_or(0);
                let (status, size) = match String::from_utf8_lossy(&asked[..n]).split(' ').nth(1) {
                    Some("/a?b=c" | "/%C5%9F%20a.png?b=%C3%BC") => ("200 OK", 40_000),
                    Some("/empty") => ("200 OK", 0),
                    _ => ("404 Not Found", 10),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(&[head.into_bytes(), vec![7; size]].concat());
            }
        });
        let get = |path: &str, most| bytes(&format!("{site}{path}"), most);
        assert_eq!(get("/a?b=c", 40_000).unwrap(), [7; 40_000]);
        assert!(get("/ş a.png?b=ü#c", 40_000).is_ok());
        assert!(get("/a?b=c", 39_999).is_err());
        assert!(get("/empty", 10).is_err());
        assert!(get("/none", 10).is_err());
        assert!(bytes("not an address", 10).is_err());
    }

    #[test]
    fn song_facts_keep_only_what_reads_well() {
        assert_eq!(facts("Pop", "2001-07-05"), "Pop \u{b7} 2001");
        assert_eq!(facts("", "0000-00-00"), "");
        assert_eq!(facts("Po\tp", "soon"), "Pop");
        assert_eq!(facts("indie rock", ""), "Indie rock");
    }

    #[test]
    fn private_addresses_stay_here() {
        for url in [
            "https://radio.example.com/live",
            "http://46.20.3.204:80/",
            "http://172.40.1.1/a",
            "https://home.example.com/x",
        ] {
            assert!(may_ask(url), "{url}");
        }
        for url in [
            "https://radio.example.com/live?token=abc",
            "https://user:pass@radio.example.com/live",
            "https://radio.example.com/live#key",
            "http://192.168.1.20:8000/radio",
            "http://10.0.0.5/a",
            "http://127.0.0.1/a",
            "http://172.16.0.9/a",
            "http://172.31.0.9/a",
            "http://nas:8000/radio",
            "http://nas.LOCAL/radio",
            "http://[fe80::1]:8000/a",
            "not an address",
        ] {
            assert!(!may_ask(url), "{url}");
        }
    }

    #[test]
    #[ignore = "network"]
    fn the_starting_stations_have_logos() {
        for s in crate::stations::parse(crate::stations::DEFAULTS) {
            let logo = logo_of(&s.url, &s.name).unwrap();
            let size = logo.as_ref().map(|a| bytes(a, 200_000).map(|b| b.len()));
            println!("{} {logo:?} {size:?}", s.name);
        }
    }

    /// Also what the large answer about a famous song costs; the limit is 30 MB for everything.
    #[test]
    #[ignore = "network"]
    fn the_catalogue_knows_famous_songs() {
        for song in [
            "Queen - Don't Stop Me Now",
            "NIRVANA - Smells Like Teen Spirit",
        ] {
            let start = Instant::now();
            let track = find_track(song, &|| true).unwrap().unwrap();
            let cover = cover_of(&track).unwrap();
            let genre = genre_of(&track, &|| true).unwrap();
            let facts = facts(&genre, &track.year);
            println!(
                "{song}: {facts}, {} bytes, {:?}",
                cover.len(),
                start.elapsed()
            );
            assert!(facts.contains(" \u{b7} 19"));
        }
    }

    #[test]
    fn recordings_come_one_by_one() {
        let answer =
            r#"{"count":2,"recordings":[{"title":"a } \" {","of":{"id":"1"}},{"title":"b\\"}]}"#;
        let found = inner_objects(answer.as_bytes()).into_iter();
        let found: Vec<_> = found.map(|f| str::from_utf8(f).unwrap()).collect();
        let first = r#"{"title":"a } \" {","of":{"id":"1"}}"#;
        assert_eq!(found, [first, r#"{"title":"b\\"}"#]);
        assert!(inner_objects(br#"}}{"error":"busy"}"#).is_empty());
    }

    fn by(artist: &str, title: &str, date: &str, albums: &[(&str, u32, &str)]) -> Recording {
        let album = |a: &(&str, u32, &str)| Album {
            id: a.0.into(),
            rank: a.1,
            date: a.2.into(),
        };
        Recording {
            artist: artist.into(),
            artist_id: "artist".into(),
            title: title.into(),
            date: date.into(),
            albums: albums.iter().map(album).collect(),
        }
    }

    #[test]
    fn the_cover_is_of_the_song_asked_for() {
        for (song, artist, title) in [
            ("Alessi - London (Radio Edit)", "Alessi Brothers", "London"),
            (
                "ISIN KARACA - Yetinmeyi Bilir Misin",
                "Işın Karaca",
                "Yetinmeyi Bilir misin?",
            ),
            (
                "Duman feat. Someone - Halo ft. Other - Live",
                "Duman",
                "Halo",
            ),
            ("Kuzu Kuzu - Tarkan", "Tarkan", "Kuzu Kuzu"),
            ("Beyonce - Halo", "Beyoncé", "Halo"),
        ] {
            assert!(
                matching(song, &[by(artist, title, "2001", &[])]).is_some(),
                "{song}"
            );
        }
        for (song, artist, title) in [
            ("Athena - Ben Böyleyim", "Athena Ensemble", "Ben"),
            (
                "Işın Karaca - Yetinmeyi Bilir Misin",
                "Kâni Karaca",
                "Yetinmeyi Bilir Misin",
            ),
            (
                "Winston Wright - Any Day Now",
                "Elvis Presley",
                "Any Day Now",
            ),
            ("Haberler", "Haberler", "Haberler"),
        ] {
            assert_eq!(
                matching(song, &[by(artist, title, "2001", &[])]),
                None,
                "{song}"
            );
        }
    }

    #[test]
    fn the_first_album_of_the_artist_gives_the_cover() {
        let found = [
            by(
                "A",
                "B",
                "1999",
                &[("live", 3, "1998"), ("best", 9, "1997")],
            ),
            by(
                "A",
                "B",
                "1984-02",
                &[
                    ("again", 0, "2009"),
                    ("undated", 0, ""),
                    ("first", 0, "1984"),
                    ("again", 0, "2010"),
                ],
            ),
        ];
        let track = matching("A - B", &found).unwrap();
        assert_eq!(track.albums, ["first", "again", "undated", "live", "best"]);
        assert_eq!(facts("", &track.year), "1984");
        let genres =
            |all: &[(f64, &str)]| likeliest(all.iter().map(|g| (g.0, g.1.into())).collect());
        assert_eq!(
            genres(&[(2.0, "grunge"), (2.0, "electronic")]),
            "electronic"
        );
        assert_eq!(genres(&[(2.0, "grunge"), (2.0, "hard rock")]), "grunge");
        assert_eq!(genres(&[]), "");
    }

    #[test]
    fn an_answer_is_read_as_the_service_writes_it() {
        let answer = r#"{"title":"B","first-release-date":"1984","artist-credit":[{"name":"A","artist":{"id":"a"}},{"name":"C","artist":{"id":"c"}}],
            "releases":[{"status":"Official","date":"1985","release-group":{"id":"own","primary-type":"Album"}},
            {"status":"Official","artist-credit":[{"name":"Various Artists"}],"release-group":{"id":"mix","primary-type":"Album","secondary-types":["Compilation"]}},
            {"release-group":{"id":"other","primary-type":"Single","secondary-types":[]}}]}"#;
        let it = recording(&JsonObject::Parse(&HSTRING::from(answer)).unwrap()).unwrap();
        assert_eq!((it.artist.as_str(), it.artist_id.as_str()), ("A C", "a"));
        let ranks: Vec<_> = it.albums.iter().map(|a| (a.id.as_str(), a.rank)).collect();
        assert_eq!(ranks, [("own", 0), ("mix", 9), ("other", 13)]);
    }

    #[test]
    fn titles() {
        assert_eq!(
            parse_title("StreamTitle='Guns N' Roses - Don't Cry';StreamUrl='';\0\0"),
            "Guns N' Roses - Don't Cry"
        );
        assert_eq!(parse_title("StreamTitle='Yarım\0\0"), "Yarım");
        assert_eq!(parse_title("StreamTitle=' - ';"), "");
        assert_eq!(parse_title("StreamTitle='A\tB';"), "A - B");
        assert_eq!(parse_title("StreamUrl='x';"), "");
        assert_eq!(decode(b"\xDEark\xFD"), "Şarkı");
        assert_eq!(decode("Şarkı".as_bytes()), "Şarkı");
    }

    #[test]
    fn result_details() {
        let tags = ["pop".into(), "rock".into(), "hit".into()];
        assert_eq!(
            detail("Türkiye", &tags, 128),
            "Türkiye \u{b7} pop, rock \u{b7} 128 kbps"
        );
        assert_eq!(detail("", &[], 0), "");
        assert_eq!(country_name("??"), "??");
    }

    // Live network checks: cargo test -- --ignored
    #[test]
    #[ignore]
    fn live_search() {
        assert!(!search("trt haber", "").unwrap().is_empty());
        assert!(!search("", "TR").unwrap().is_empty());
    }

    #[test]
    #[ignore]
    fn live_artist() {
        // Full, the service refuses for a while; the program then asks another time.
        let tags = (0..5).find_map(|_| artist_tags("Tarkan").ok()).unwrap();
        assert!(tags.iter().any(|t| t == "pop"));
    }

    #[test]
    #[ignore]
    fn live_catalogue() {
        assert!(is_released("Fanfare Ciocarlia Godzila").unwrap());
        assert!(!is_released("zqxjk vwpfh qqzzt").unwrap());
    }

    #[test]
    #[ignore]
    fn live_title() {
        let t = song_title("http://29103.live.streamtheworld.com/VIRGIN_RADIO_SC").unwrap();
        println!("title: {t:?}");
        assert!(t.is_some());
    }
}
