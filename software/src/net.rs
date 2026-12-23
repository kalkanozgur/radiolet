//! Station search (radio-browser.info) and song titles (ICY metadata).
use crate::stations::{Station, is_stream_url};
use windows::{
    Data::Json::JsonArray,
    Foundation::Uri,
    Storage::Streams::{Buffer, DataReader, IInputStream, InputStreamOptions},
    Web::Http::{HttpClient, HttpCompletionOption, HttpMethod, HttpRequestMessage},
    Win32::Globalization::{MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar},
    core::{HSTRING, Result, h},
};

const API: &str = "https://all.api.radio-browser.info/json/stations/search?hidebroken=true&order=clickcount&reverse=true&limit=100&name=";

pub struct Found {
    pub station: Station,
    pub label: String,
}

pub fn search(query: &str) -> Result<Vec<Found>> {
    let client = HttpClient::new()?;
    client
        .DefaultRequestHeaders()?
        .UserAgent()?
        .TryParseAdd(h!("radiolet/0.1"))?;
    let url = format!(
        "{API}{}",
        Uri::EscapeComponent(&HSTRING::from(query))?.to_string_lossy()
    );
    let response = client.GetAsync(&Uri::CreateUri(&url.into())?)?.join()?;
    response.EnsureSuccessStatusCode()?;
    let list = JsonArray::Parse(&response.Content()?.ReadAsStringAsync()?.join()?)?;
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
        let rate = o.GetNamedNumber(h!("bitrate")).unwrap_or(0.0);
        let label = format!(
            "{}  ({} {} {rate})",
            station.name,
            text(h!("countrycode")),
            text(h!("codec"))
        );
        found.push(Found { station, label });
    }
    Ok(found)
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

/// Reads just far enough into the stream to get one title, then hangs up.
/// `Ok(None)` means the station does not send titles at all.
pub fn song_title(url: &str) -> Result<Option<String>> {
    let client = HttpClient::new()?;
    let request = HttpRequestMessage::Create(&HttpMethod::Get()?, &Uri::CreateUri(&url.into())?)?;
    request
        .Headers()?
        .TryAppendWithoutValidation(h!("Icy-MetaData"), h!("1"))?;
    let response = client
        .SendRequestWithOptionAsync(&request, HttpCompletionOption::ResponseHeadersRead)?
        .join()?;
    response.EnsureSuccessStatusCode()?;
    let interval = response
        .Headers()?
        .Lookup(h!("icy-metaint"))
        .ok()
        .and_then(|v| v.to_string_lossy().trim().parse::<u32>().ok())
        .filter(|n| (1..=1 << 20).contains(n));
    let Some(interval) = interval else {
        response.Close()?;
        return Ok(None);
    };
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
fn decode(bytes: &[u8]) -> String {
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

fn parse_title(meta: &str) -> String {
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
        title.into()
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
        assert_eq!(parse_title("StreamUrl='x';"), "");
        assert_eq!(decode(b"\xDEark\xFD"), "Şarkı");
        assert_eq!(decode("Şarkı".as_bytes()), "Şarkı");
    }

    // Live network checks: cargo test -- --ignored
    #[test]
    #[ignore]
    fn live_search() {
        let found = search("fenomen türk").unwrap().len() + search("metro fm").unwrap().len();
        assert!(found > 0);
    }

    #[test]
    #[ignore]
    fn live_title() {
        let t = song_title("http://29103.live.streamtheworld.com/VIRGIN_RADIO_SC").unwrap();
        println!("title: {t:?}");
        assert!(t.is_some());
    }
}
