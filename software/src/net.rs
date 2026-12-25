//! Station search (radio-browser.info) and song titles (ICY metadata).
use crate::stations::{Info, Station, is_stream_url};
use windows::{
    Data::Json::{JsonArray, JsonObject},
    Foundation::Uri,
    Storage::Streams::{Buffer, DataReader, IInputStream, InputStreamOptions},
    Web::Http::Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior},
    Web::Http::{
        HttpClient, HttpCompletionOption, HttpMethod, HttpRequestMessage, HttpResponseMessage,
    },
    Win32::Globalization::{
        GEO_FRIENDLYNAME, GetGeoInfoEx, GetLocaleInfoEx, LOCALE_SISO3166CTRYNAME,
        MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar,
    },
    core::{HSTRING, Result, h},
};

const API: &str = "https://all.api.radio-browser.info/json/stations/search?hidebroken=true&order=clickcount&reverse=true&limit=40";
const ARTISTS: &str = "https://musicbrainz.org/ws/2/artist/?fmt=json&limit=1&query=";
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

/// The tags MusicBrainz' listeners gave an artist of exactly this name; none when it has no
/// such artist. The service asks for a name with a way to reach the program, and at most one
/// request a second.
pub fn artist_tags(artist: &str) -> Result<Vec<String>> {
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
    // Quotes and backslashes would end the phrase in the service's query language.
    let phrase = format!("artist:\"{}\"", artist.replace(['"', '\\'], " "));
    let url = format!("{ARTISTS}{}", escape(&phrase)?);
    let response = client.GetAsync(&Uri::CreateUri(&url.into())?)?.join()?;
    response.EnsureSuccessStatusCode()?;
    let answer = JsonObject::Parse(&response.Content()?.ReadAsStringAsync()?.join()?)?;
    let list = answer.GetNamedArray(h!("artists"))?;
    if list.Size()? == 0 {
        return Ok(Vec::new());
    }
    let first = list.GetObjectAt(0)?;
    if first
        .GetNamedString(h!("name"))?
        .to_string_lossy()
        .to_lowercase()
        != artist.to_lowercase()
    {
        return Ok(Vec::new());
    }
    let mut tags = Vec::new();
    if let Ok(list) = first.GetNamedArray(h!("tags")) {
        for i in 0..list.Size()? {
            tags.push(
                list.GetObjectAt(i)?
                    .GetNamedString(h!("name"))?
                    .to_string_lossy(),
            );
        }
    }
    Ok(tags)
}

/// The most played English-language stations of one genre, anywhere.
pub fn tagged_english(tag: &str) -> Result<Vec<Found>> {
    stations_at(format!(
        "{API}&tag={}&tagExact=true&language=english",
        escape(tag)?
    ))
}

/// What the directory knows about an address; none when it is not listed there.
pub fn info_of(url: &str) -> Result<Option<Info>> {
    let found = stations_at(format!("{BY_URL}{}", escape(url)?))?;
    Ok(found
        .into_iter()
        .map(|f| f.info)
        .find(|i| !i.tags.is_empty()))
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
        assert!(artist_tags("Tarkan").unwrap().iter().any(|t| t == "pop"));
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
