//! The cover, genre and year of the song heard, from Deezer, for the notification and history.
use crate::{lock, net, post, stations};
use std::{path::PathBuf, sync::Mutex, sync::mpsc::channel, thread, time::Duration};

pub struct Art {
    pub song: String,
    /// "Pop · 2001", one of them alone, or empty.
    pub facts: String,
    /// Whether `cover()` holds this song's picture.
    pub cover: bool,
}

pub static FOUND: Mutex<Option<(u32, Art)>> = Mutex::new(None);

pub fn cover() -> PathBuf {
    stations::dir().join("cover.jpg")
}

/// Looks "Artist - Title" up and posts `WM_ART` with the answer. A slow or failed search answers
/// with nothing, so that the notification never waits long.
pub fn fetch(id: u32, song: String, hwnd: isize) {
    thread::spawn(move || {
        let (answer, asked) = channel();
        let words = crate::settings::search_words(&song);
        thread::spawn(move || answer.send(net::track(&words)));
        let track = asked.recv_timeout(Duration::from_secs(4));
        let track = track.ok().and_then(Result::ok).flatten();
        let _ = std::fs::remove_file(cover());
        let art = Art {
            song,
            facts: track.as_ref().map(|t| t.facts.clone()).unwrap_or_default(),
            cover: track
                .and_then(|t| t.cover)
                .is_some_and(|picture| std::fs::write(cover(), picture).is_ok()),
        };
        *lock(&FOUND) = Some((id, art));
        post(hwnd, crate::WM_ART, id);
    });
}
