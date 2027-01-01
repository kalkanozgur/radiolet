//! Links to a song or a station; the web app and the Android app open them (ADR-0006).
use crate::{app, card, history, lang, logos, settings};
use windows::{
    ApplicationModel::DataTransfer::{Clipboard, DataPackage},
    Foundation::Uri,
    Win32::Foundation::{HWND, POINT},
    core::{HSTRING, Result},
};

const PAGE: &str = "https://kalkanozgur.github.io/radiolet/";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Song,
    Station,
}

/// None for a name the other side would refuse; the same rule as `validTitle` of the web app.
fn escaped(text: &str) -> Option<String> {
    let text = text.trim();
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{fffd}')
    };
    if text.is_empty() || text.encode_utf16().count() > 512 || text.contains(hidden) {
        return None;
    }
    let text = Uri::EscapeComponent(&HSTRING::from(text)).ok()?;
    Some(text.to_string_lossy())
}

fn link(kind: Kind, text: &str) -> Option<String> {
    let kind = match kind {
        Kind::Song => "song",
        Kind::Station => "station",
    };
    Some(format!("{PAGE}#{kind}={}", escaped(text)?))
}

/// What a link is about: the part from its "#" on. The same rules as `sharedItem` of the web app.
pub fn parse(link: &str) -> Option<(Kind, String)> {
    let (kind, value) = link.split_once('#')?.1.split_once('=')?;
    let kind = match kind {
        "song" => Kind::Song,
        "station" => Kind::Station,
        _ => return None,
    };
    if value.contains('&') {
        return None;
    }
    let text = Uri::UnescapeComponent(&HSTRING::from(value.replace('+', " "))).ok()?;
    let text = text.to_string_lossy().trim().to_owned();
    escaped(&text).map(|_| (kind, text))
}

/// The web app makes the Spotify playlist of these songs, the newest first.
pub fn favorites_link<'a>(songs: impl Iterator<Item = &'a str>) -> String {
    let mut link = format!("{PAGE}?web=1#favorites=");
    for (i, song) in songs.filter_map(escaped).enumerate() {
        // shortcut: some 500 songs; Windows was seen to pass on 30 000 characters, send in parts if more are wanted.
        if link.len() + song.len() > 29_000 {
            break;
        }
        if i > 0 {
            link += "%0A";
        }
        link += &song;
    }
    link
}

/// Where this very version is downloaded; `ci.yml` names the page of the test builds instead.
pub fn copy_version() -> Result<()> {
    let tag = option_env!("RELEASE_TAG").unwrap_or(concat!("v", env!("CARGO_PKG_VERSION")));
    copy(&format!(
        "https://github.com/kalkanozgur/radiolet/releases/tag/{tag}"
    ))
}

fn copy(text: &str) -> Result<()> {
    let data = DataPackage::new()?;
    data.SetText(&HSTRING::from(text))?;
    Clipboard::SetContent(&data)?;
    // Stays there after the app is closed.
    Clipboard::Flush()
}

/// The words that go with a card: the song, where it was heard, and the link itself.
fn caption(kind: Kind, text: &str, station: &str, link: &str) -> String {
    let text = text.trim();
    match kind {
        Kind::Song if escaped(station).is_some() => {
            format!("🎵 {text}\r\n📻 {}\r\n{link}", station.trim())
        }
        Kind::Song => format!("🎵 {text}\r\n{link}"),
        Kind::Station => format!("📻 {text}\r\n{link}"),
    }
}

/// The menu of a right click on a song, heard on `station`, or on a station; which of `more`
/// was picked.
pub fn offer(
    hwnd: HWND,
    at: POINT,
    kind: Kind,
    text: &str,
    station: &str,
    more: &[&str],
) -> Option<usize> {
    let link = link(kind, text)?;
    let names = [lang::COPY_LINK, lang::COPY_CARD].map(lang::t);
    let names = [&names, more].concat();
    // Another program can hold the clipboard; the menu is there to try again.
    let _ = match settings::menu(hwnd, at, &names, settings::Marks::None)? {
        0 => copy(&link),
        1 => copy_card(hwnd, kind, text, station, &link),
        picked => return Some(picked - 2),
    };
    None
}

fn copy_card(hwnd: HWND, kind: Kind, text: &str, station: &str, link: &str) -> Result<()> {
    let logo = app(|a| {
        let mut all = a.current.iter().chain(&a.stations);
        all.find(|s| s.name == station).map(|s| logos::path(&s.url))
    });
    let (song, cover) = match kind {
        Kind::Song => (text.trim(), Some(history::cover_of(text))),
        Kind::Station => ("", None),
    };
    let pictures: Vec<_> = cover.into_iter().chain(logo).collect();
    let words = caption(kind, text, station, link);
    card::copy(hwnd, song, station, &pictures, &words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_with_a_card_name_the_song_the_station_and_the_link() {
        let words = |kind, text, station| caption(kind, text, station, "https://x/");
        assert_eq!(
            words(Kind::Song, " A - B ", "Radyo"),
            "🎵 A - B\r\n📻 Radyo\r\nhttps://x/"
        );
        assert_eq!(words(Kind::Song, "A - B", ""), "🎵 A - B\r\nhttps://x/");
        assert_eq!(
            words(Kind::Station, "Radyo", "Radyo"),
            "📻 Radyo\r\nhttps://x/"
        );
    }

    #[test]
    fn a_link_is_read_back_and_anything_else_is_refused() {
        let song = "Björk & Co. - 100% +1 = Şarkı #2";
        let link = link(Kind::Song, song).unwrap();
        assert_eq!(parse(&link), Some((Kind::Song, song.to_owned())));
        // As the web app writes it.
        let web = parse("#station=Radyo+Ad%C4%B1");
        assert_eq!(web, Some((Kind::Station, "Radyo Adı".to_owned())));
        for bad in [
            "",
            "song=A",
            "#song=",
            "#song=+",
            "#play=A",
            "#song=A&station=B",
            "#song=A%0AB",
            "#song=%E2%80%AEA",
            "#song=%FF",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn links_carry_the_name_and_nothing_that_breaks_them() {
        assert_eq!(
            link(Kind::Station, " Radyo Adı ").as_deref(),
            Some("https://kalkanozgur.github.io/radiolet/#station=Radyo%20Ad%C4%B1")
        );
        assert_eq!(
            link(Kind::Song, "A&B - 100% #1+?").as_deref(),
            Some("https://kalkanozgur.github.io/radiolet/#song=A%26B%20-%20100%25%20%231%2B%3F")
        );
        let songs = ["A&B - Ç+1", "a\u{202e}b", " C - D "];
        assert_eq!(
            favorites_link(songs.into_iter()),
            "https://kalkanozgur.github.io/radiolet/?web=1#favorites=A%26B%20-%20%C3%87%2B1%0AC%20-%20D"
        );
        assert!(favorites_link(std::iter::repeat_n("Ç", 9000)).len() <= 29_003);
        for bad in ["", "  ", "a\nb", "a\u{202e}b", &"a".repeat(513)] {
            assert_eq!(link(Kind::Song, bad), None);
        }
    }
}
