//! What Enter in the search finds: names, a genre, and the genres of an artist; the rules of
//! web/app/net.js.
use crate::{
    history::{self, Heard},
    net::{self, Artist, Found},
    taste,
};
use std::{
    collections::HashSet,
    sync::mpsc::{Receiver, channel},
    thread,
    time::{Duration, Instant},
};
use windows::core::Result;

/// A genre with this many stations needs no artist's help.
const MANY: usize = 40;
/// The stations already found wait this long for the music catalogues; the web app's number.
const PATIENCE: Duration = Duration::from_secs(4);

/// The answers to one question about each item, all asked at once.
pub fn together<T: Sync, R: Send>(items: &[T], ask: impl Fn(&T) -> R + Sync) -> Vec<R> {
    thread::scope(|scope| {
        let ask = &ask;
        let asked: Vec<_> = items
            .iter()
            .map(|item| scope.spawn(move || ask(item)))
            .collect();
        asked.into_iter().filter_map(|a| a.join().ok()).collect()
    })
}

/// Every genre that all artists of this name share: two artists can have one name.
fn shared(artists: &[Artist], wanted: &str) -> Vec<String> {
    let of_name = artists.iter().filter(|a| history::same_as(&a.0) == wanted);
    let groups: Vec<Vec<String>> = of_name
        .map(|(_, tags)| {
            let plain = |t: &String| {
                t.contains(char::is_alphabetic)
                    && t.chars().count() <= 48
                    && !t.contains(|c: char| c.is_control() || c == ',')
            };
            tags.iter().map(|t| taste::genre(t)).filter(plain).collect()
        })
        .collect();
    let mut all = groups.first().cloned().unwrap_or_default();
    all.retain(|tag| groups.iter().all(|g| g.contains(tag)));
    all
}

/// The stations that carry the genre first; a long list of tags says little.
fn focused(mut found: Vec<Found>, tag: &str) -> Vec<Found> {
    found.sort_by_key(|f| {
        if f.raw_tags.split(',').count() > 10 {
            2
        } else if f.info.tags.iter().any(|t| t == tag) {
            0
        } else {
            1
        }
    });
    found
}

/// Exact names and the genre before the stations of the artist's genres, then the other names.
fn find(
    words: &str,
    named: impl Fn() -> Result<Vec<Found>> + Sync,
    tagged: impl Fn(&str) -> Result<Vec<Found>> + Sync,
    genres: impl Fn() -> Vec<String>,
) -> Result<Vec<Found>> {
    let wanted = history::same_as(words);
    if wanted.is_empty() || wanted.chars().count() > 120 {
        return Ok(Vec::new());
    }
    let (names, direct) = thread::scope(|scope| {
        let names = scope.spawn(&named);
        let direct = tagged(&wanted);
        (names.join().unwrap_or_else(|_| Ok(Vec::new())), direct)
    });
    if direct.is_err() {
        // One failed question does no harm while the other was answered.
        names.as_ref().map_err(Clone::clone)?;
    }
    let by_name = names.unwrap_or_default();
    let by_tag = focused(direct.unwrap_or_default(), &wanted);
    let few = by_tag.len() < MANY && !wanted.contains([':', '@']);
    let exact = |f: &&Found| history::same_as(&f.station.name) == wanted;
    let mut found: Vec<Found> = by_name.iter().filter(exact).cloned().collect();
    found.extend(by_tag);
    if few {
        let mut others = genres();
        others.retain(|g| *g != wanted);
        let answers = together(&others, |genre| tagged(genre));
        if by_name.is_empty()
            && found.is_empty()
            && let Some(Err(e)) = answers.first()
            && answers.iter().all(Result::is_err)
        {
            return Err(e.clone());
        }
        for (genre, answer) in others.iter().zip(answers) {
            for mut f in focused(answer.unwrap_or_default(), genre) {
                f.detail = format!("{words} \u{2192} {genre} \u{b7} {}", f.detail);
                found.push(f);
            }
        }
    }
    found.extend(by_name);
    let mut urls = HashSet::new();
    found.retain(|f| urls.insert(f.station.url.clone()));
    Ok(found)
}

fn started<T: Send + 'static>(ask: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send, answer) = channel();
    // Nobody listens any more when the answer comes late.
    thread::spawn(move || send.send(ask()));
    answer
}

/// The answer, or nothing when it is not there by `end`.
fn answer_by<T: Default>(end: Instant, answer: &Receiver<T>) -> T {
    let left = end.saturating_duration_since(Instant::now());
    answer.recv_timeout(left).unwrap_or_default()
}

/// The genres of an artist: from the songs heard, or else, when `ask` allows it, from iTunes and
/// MusicBrainz. None when the two disagree.
fn genres_of(words: &str, heard: &[Heard], ask: bool) -> Vec<String> {
    let wanted = history::same_as(words);
    let local: Vec<_> = heard
        .iter()
        .filter_map(|h| {
            let artist = h.song.split_once(" - ")?.0;
            let genre = h.facts.split(" \u{b7} ").next()?;
            Some((artist.to_owned(), vec![genre.to_owned()]))
        })
        .collect();
    let local = shared(&local, &wanted);
    if !local.is_empty() || !ask {
        return local;
    }
    let end = Instant::now() + PATIENCE;
    let (itunes, brainz) = (words.to_owned(), words.to_owned());
    let primary = started(move || net::itunes_artists(&itunes).unwrap_or_default());
    let tags = started(move || match net::may_ask_brainz() {
        true => net::brainz_artists(&brainz, 10).unwrap_or_default(),
        false => Vec::new(),
    });
    let primary = shared(&answer_by(end, &primary), &wanted);
    let tags = shared(&answer_by(end, &tags), &wanted);
    match primary.first() {
        None => tags.into_iter().take(2).collect(),
        Some(first) if !agree(first, &tags) => Vec::new(),
        Some(_) => primary,
    }
}

/// "Alternative" and "alternative rock" agree.
fn agree(genre: &str, tags: &[String]) -> bool {
    let near = |t: &String| t.contains(genre) || genre.contains(t.as_str());
    tags.is_empty() || tags.iter().any(near)
}

/// `ask`: whether the words may go to the music catalogues too.
pub fn search(words: &str, country: &str, ask: bool) -> Result<Vec<Found>> {
    find(
        words,
        || net::search(words, country),
        |tag| net::tagged(tag, country),
        || genres_of(words, &history::songs(), ask),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suggest::tests::found;
    use windows::{Win32::Foundation::E_FAIL, core::Error};

    #[test]
    fn a_slow_catalogue_does_not_hold_the_search_up() {
        let end = Instant::now() + Duration::from_millis(200);
        let quick = started(|| 1);
        let slow = started(|| {
            thread::sleep(Duration::from_secs(5));
            2
        });
        assert_eq!((answer_by(end, &slow), answer_by(end, &quick)), (0, 1));
        assert!(end.elapsed() < Duration::from_secs(2));
    }

    // The cases of web/app/net.test.mjs.
    #[test]
    fn enter_finds_names_then_the_genre_then_the_artists_genres() {
        let station = |name: &str, tags: &str| found(name, tags, "", "TR");
        let names = find(
            "Jazz",
            || {
                Ok(vec![
                    station("Jazzville", ""),
                    station("Jazz", ""),
                    station("Bop", "jazz"),
                ])
            },
            |_| {
                Ok(vec![
                    station("Mix", "a,b,c,d,e,f,g,h,i,j,jazz"),
                    station("Bop", "jazz"),
                ])
            },
            Vec::new,
        );
        let names: Vec<_> = names.unwrap().into_iter().map(|f| f.station.name).collect();
        assert_eq!(names, ["Jazz", "Bop", "Mix", "Jazzville"]);
        let rock = |tag: &str| {
            Ok(if tag == "rock" {
                vec![station("R", "rock")]
            } else {
                Vec::new()
            })
        };
        let failed = || Err(Error::from_hresult(E_FAIL));
        let artist = find("Can", failed, rock, || vec!["rock".into()]).unwrap();
        assert!(artist.len() == 1 && artist[0].detail.starts_with("Can \u{2192} rock"));
        assert!(find("Can", failed, |_| failed(), Vec::new).is_err());
    }

    #[test]
    fn artists_of_one_name_must_agree() {
        let of = |genres: [&str; 2]| {
            let named = |g: &str| ("İZ".to_owned(), vec![g.to_owned()]);
            let mut all = genres.map(named).to_vec();
            all.push(("İzmir".into(), vec!["Pop".into()]));
            shared(&all, "iz")
        };
        assert_eq!(of(["Rock", "rock"]), ["rock"]);
        assert!(of(["Rock", "Pop"]).is_empty());
        let tags = ["alternative rock".to_owned()];
        assert!(agree("alternative", &tags) && !agree("pop", &tags) && agree("pop", &[]));
    }

    #[test]
    #[ignore = "network"]
    fn live_artist_search() {
        let found = search("Radiohead", "", true).unwrap();
        println!("{:?}", found.iter().map(|f| &f.detail).collect::<Vec<_>>());
        assert!(!found.is_empty());
    }
}
