//! Which addresses have been heard to name their songs, and which send none. Learned only from
//! listening; kept in `songs.txt`.
use crate::{lock, stations};
use std::{fs, sync::Mutex};

/// Oldest first, so the cap drops what was heard longest ago.
type Known = Vec<(String, bool)>;
const MOST: usize = 500;

static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

fn path() -> std::path::PathBuf {
    stations::dir().join("songs.txt")
}

fn parse(text: &str) -> Known {
    text.lines()
        .filter_map(|line| {
            let (url, flag) = line.split_once('\t')?;
            stations::is_stream_url(url).then(|| (url.to_owned(), flag == "1"))
        })
        .collect()
}

/// Puts the latest observation last; false when it says nothing new.
fn set(known: &mut Known, url: &str, sends: bool) -> bool {
    if let Some(at) = known.iter().position(|(u, _)| u == url) {
        if known[at].1 == sends {
            return false;
        }
        known.remove(at);
    }
    known.push((url.to_owned(), sends));
    known.drain(..known.len().saturating_sub(MOST));
    true
}

fn with<T>(job: impl FnOnce(&mut Known) -> T) -> T {
    let mut known = lock(&KNOWN);
    job(known.get_or_insert_with(|| parse(&fs::read_to_string(path()).unwrap_or_default())))
}

/// None when the station has not been listened to long enough to tell.
pub fn sends(url: &str) -> Option<bool> {
    with(|k| k.iter().find(|(u, _)| u == url).map(|(_, s)| *s))
}

/// True when this changes what is known.
pub fn mark(url: &str, sends: bool) -> bool {
    with(|known| {
        let changed = set(known, url, sends);
        if changed {
            let text: String = known
                .iter()
                .map(|(u, s)| format!("{u}\t{}\n", u8::from(*s)))
                .collect();
            // Losing it only loses the marks, which listening brings back.
            let _ = fs::create_dir_all(stations::dir());
            let _ = fs::write(path(), text);
        }
        changed
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_wins_and_the_cap_drops_the_oldest() {
        let mut known = parse("http://a\t1\njunk\nftp://b\t1\nhttp://c\t0\n");
        assert_eq!(known.len(), 2);
        assert!(!set(&mut known, "http://a", true));
        assert!(set(&mut known, "http://a", false));
        assert_eq!(known.last(), Some(&("http://a".into(), false)));
        for i in 0..MOST {
            set(&mut known, &format!("http://n{i}"), true);
        }
        assert_eq!(known.len(), MOST);
        assert_eq!(known[0].0, "http://n0");
    }
}
