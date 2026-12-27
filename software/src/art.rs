//! The cover, genre and year of the song heard, from MusicBrainz and the Cover Art Archive, for the
//! notification, the panel and the history.
use crate::{PLAY_ID, SONG, history, lock, net, post, stations};
use std::{
    path::PathBuf,
    sync::{Mutex, atomic::Ordering::SeqCst, mpsc::channel},
    thread,
    time::Duration,
};

/// How long the notification waits for a cover; the service is often busy for longer.
const PATIENCE: Duration = Duration::from_secs(4);

pub struct Art {
    pub song: String,
    /// "Pop · 2001", one of them alone, or empty.
    pub facts: String,
    pub cover: Option<Vec<u8>>,
    /// Whether the notification has waited for this.
    pub tell: bool,
}

/// What was found and not yet shown, with the number of the station it belongs to.
pub static FOUND: Mutex<Vec<(u32, Art)>> = Mutex::new(Vec::new());

/// The notification's picture.
pub fn cover() -> PathBuf {
    stations::dir().join("cover.jpg")
}

/// Looks "Artist - Title" up and posts `WM_ART` for everything it finds: first what the notification
/// shows, later what took longer. A song heard before has its cover at once.
pub fn fetch(id: u32, song: String, hwnd: isize) {
    thread::spawn(move || {
        let found = |facts, cover, tell| {
            let song = song.clone();
            let art = Art {
                song,
                facts,
                cover,
                tell,
            };
            lock(&FOUND).push((id, art));
            post(hwnd, crate::WM_ART, id);
        };
        let kept = std::fs::read(history::cover_of(&song)).ok();
        let told = kept.is_some();
        if told {
            found(String::new(), kept, true);
            if !history::facts_of(&song).is_empty() {
                return;
            }
        }
        let (answer, asked) = channel();
        let name = song.clone();
        thread::spawn(move || {
            let wanted = || PLAY_ID.load(SeqCst) == id && *lock(&SONG) == name;
            let Ok(Some(track)) = net::find_track(&name, &wanted) else {
                return; // Asked again when the song is heard again.
            };
            let _ = answer.send((net::facts("", &track.year), net::cover_of(&track)));
            if let Ok(genre) = net::genre_of(&track, &wanted)
                && !genre.is_empty()
            {
                let _ = answer.send((net::facts(&genre, &track.year), None));
            }
        });
        if !told {
            let (facts, cover) = asked.recv_timeout(PATIENCE).unwrap_or_default();
            found(facts, cover, true);
        }
        for (facts, cover) in asked {
            found(facts, cover, false);
        }
    });
}
