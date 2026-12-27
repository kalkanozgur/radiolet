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
fn link(kind: Kind, text: &str) -> Option<String> {
    let text = text.trim();
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{fffd}')
    };
    if text.is_empty() || text.encode_utf16().count() > 512 || text.contains(hidden) {
        return None;
    }
    let kind = match kind {
        Kind::Song => "song",
        Kind::Station => "station",
    };
    let text = Uri::EscapeComponent(&HSTRING::from(text)).ok()?;
    Some(format!("{PAGE}#{kind}={}", text.to_string_lossy()))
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
        for bad in ["", "  ", "a\nb", "a\u{202e}b", &"a".repeat(513)] {
            assert_eq!(link(Kind::Song, bad), None);
        }
    }
}
