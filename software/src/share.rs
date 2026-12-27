//! Links to a song or a station; the web app and the Android app open them (ADR-0006).
use crate::{lang, settings};
use windows::{
    ApplicationModel::DataTransfer::{Clipboard, DataPackage},
    Foundation::Uri,
    Win32::Foundation::{HWND, POINT},
    core::{HSTRING, Result},
};

const PAGE: &str = "https://kalkanozgur.github.io/radiolet/";

#[derive(Clone, Copy)]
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

/// The menu of a right click on a song or a station.
pub fn offer(hwnd: HWND, at: POINT, kind: Kind, text: &str) {
    let Some(link) = link(kind, text) else { return };
    if settings::menu(hwnd, at, &[lang::t(lang::COPY_LINK)], settings::Marks::None).is_some() {
        // Another program can hold the clipboard; the menu is there to try again.
        let _ = copy(&link);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
