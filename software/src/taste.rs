//! What the next station is chosen by; the rules of web/app/suggest.js.
use crate::{
    history::{self, Heard},
    net::Found,
    suggest,
};
use std::collections::{HashMap, HashSet};

/// Genres and how much of the taste each one is, largest first.
pub type Shares = Vec<(String, f64)>;

/// Positions in the settings' menu.
const ARTIST: usize = 1;
const STYLE: usize = 2;
pub const PREFERENCES: usize = 3;

/// As the station directory spells them; the settings keep positions in here.
pub const STYLES: [&str; 24] = [
    "indie rock",
    "psychedelic pop",
    "alternative rock",
    "electronic",
    "classic rock",
    "dream pop",
    "pop",
    "rock",
    "metal",
    "jazz",
    "blues",
    "classical",
    "hip hop",
    "rnb",
    "soul",
    "house",
    "ambient",
    "reggae",
    "latin",
    "folk",
    "oldies",
    "turkish pop",
    "arabesk",
    "türkü",
];
/// Each one is a question to the directory.
pub const MOST_STYLES: usize = 6;

/// A station that was discovered, for not coming back to it at once.
pub struct Recent {
    pub url: String,
    pub tags: Vec<String>,
    pub skipped: bool,
}

#[derive(Clone, Copy)]
pub struct Taste {
    pub priority: usize,
    /// One bit for each of `STYLES`.
    pub styles: usize,
    pub boost_favorites: bool,
}

/// What is on, and what was heard before.
pub struct Listening<'a> {
    pub history: &'a [Heard],
    pub favorites: &'a [Heard],
    pub day: u64,
    pub song: &'a str,
    pub station_tags: &'a [String],
}

impl Taste {
    /// The genres picked by hand, when they are what counts.
    pub fn chosen(&self) -> Vec<&'static str> {
        let on = |i: usize| self.priority == PREFERENCES && self.styles >> i & 1 == 1;
        let all = STYLES.iter().enumerate();
        all.filter(|(i, _)| on(*i)).map(|(_, s)| *s).collect()
    }

    /// Genres picked by hand are looked for in every country.
    pub fn by_hand(&self) -> bool {
        !self.chosen().is_empty()
    }

    /// The genres to look for; without what the priority needs, `base` and the songs decide.
    pub fn shares(&self, base: &Shares, on: &Listening) -> Shares {
        let liked = if self.boost_favorites {
            on.favorites
        } else {
            &[]
        };
        let own = personal(base, on.history, liked, on.day, 0.35);
        if self.priority == ARTIST && on.song.contains(" - ") {
            let artist = artist_of(on.song);
            let tracks: Vec<Heard> = (on.history.iter().chain(liked))
                .filter(|h| h.song.contains(" - ") && !h.facts.is_empty())
                .filter(|h| artist_of(&h.song) == artist)
                .cloned()
                .collect();
            let song = history::same_as(on.song);
            let exact = tracks
                .iter()
                .rposition(|h| history::same_as(&h.song) == song);
            let told = exact.map_or(&tracks[..], |i| &tracks[i..=i]);
            return personal(&own, &[], told, on.day, 0.75);
        }
        if self.priority == STYLE {
            let tags = on.station_tags.iter().filter(|t| suggest::is_music(t));
            let tags: Vec<_> = tags.take(3).collect();
            if !tags.is_empty() {
                let share = 1.0 / tags.len() as f64;
                return tags.into_iter().map(|t| (t.clone(), share)).collect();
            }
        }
        let chosen = self.chosen();
        if chosen.is_empty() {
            return own;
        }
        let share = 1.0 / chosen.len() as f64;
        let chosen = chosen.into_iter().map(|s| (s.into(), share)).collect();
        personal(&chosen, &[], liked, on.day, 0.2)
    }

    /// The genres to ask the directory for; what favorites add never pushes out a chosen one.
    pub fn seeds(&self, shares: &Shares) -> Vec<String> {
        let mut seeds: Vec<String> = self.chosen().into_iter().map(String::from).collect();
        let most = if seeds.is_empty() { 3 } else { MOST_STYLES };
        for (tag, _) in shares {
            if !seeds.contains(tag) {
                seeds.push(tag.clone());
            }
        }
        seeds.truncate(most);
        seeds
    }
}

fn artist_of(song: &str) -> String {
    history::same_as(song.split(" - ").next().unwrap_or(song))
}

/// A catalogue's genre as the station directory spells it: catalogues write "Rap/Hip Hop".
pub fn genre(name: &str) -> String {
    let name = name.trim().to_lowercase();
    let Some((first, _)) = name.split_once('/') else {
        return name;
    };
    let known = suggest::genres_of(std::slice::from_ref(&name));
    let known = known.into_iter().next();
    known.unwrap_or_else(|| first.trim().into())
}

/// Days since 1970 of a "2026-12-25 15:04".
fn day_of(when: &str) -> Option<i64> {
    let mut parts = when.get(..10)?.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&m) {
        return None;
    }
    // Counted from March, so that the leap day is the last of its year.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    Some(365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468)
}

/// `base` with the genres of the songs mixed in, at most `limit` of the whole. An artist counts
/// from two different songs or one favorite on, and never for more than three.
fn personal(base: &Shares, history: &[Heard], favorites: &[Heard], day: u64, limit: f64) -> Shares {
    let mut artists: HashMap<String, (u32, HashMap<String, f64>)> = HashMap::new();
    let mut seen = HashSet::new();
    let all = favorites.iter().map(|h| (h, true));
    for (heard, favorite) in all.chain(history.iter().map(|h| (h, false))) {
        let song = history::same_as(&heard.song);
        let Some((artist, title)) = song.split_once(" - ") else {
            continue;
        };
        let genre = genre(heard.facts.split(" \u{b7} ").next().unwrap_or_default());
        let plain = |c: char| c.is_alphanumeric() || " &./+-".contains(c);
        if artist.is_empty()
            || title.is_empty()
            || seen.contains(&song)
            || !suggest::is_music(&genre)
            || genre.chars().count() > 32
            || !genre.chars().all(plain)
            || !genre.contains(char::is_alphabetic)
        {
            continue;
        }
        let weight = if favorite {
            3.0
        } else {
            let Some(heard) = day_of(&heard.when) else {
                continue;
            };
            // Kept in local time, which may be a day ahead.
            let age = (day as i64 - heard).max(0);
            if age >= suggest::KEPT_DAYS as i64 {
                continue;
            }
            0.5_f64.powf(age as f64 / suggest::HALF_LIFE)
        };
        let (count, genres) = artists.entry(artist.into()).or_default();
        *count += if favorite { 2 } else { 1 };
        *genres.entry(genre).or_default() += weight;
        seen.insert(song);
    }
    let mut gains: HashMap<String, f64> = HashMap::new();
    for (_, genres) in artists.into_values().filter(|(count, _)| *count >= 2) {
        let most = (3.0 / genres.values().sum::<f64>()).min(1.0);
        for (genre, weight) in genres {
            *gains.entry(genre).or_default() += weight * most;
        }
    }
    if gains.is_empty() {
        return base.clone();
    }
    let total: f64 = gains.values().sum();
    let part = if base.is_empty() {
        1.0
    } else {
        limit * (total / 2.0).min(1.0)
    };
    let mut all: HashMap<String, f64> = HashMap::new();
    for (tag, share) in base {
        all.insert(tag.clone(), share * (1.0 - part));
    }
    for (tag, weight) in gains {
        *all.entry(tag).or_default() += part * weight / total;
    }
    suggest::ranked(all)
}

/// The station to go on to from `url`: around the ranking, leaving out what was heard or skipped
/// just now while there is something else; `recent` has the latest first. `explore` looks for
/// another genre than the last two.
pub fn next<'a>(
    found: &'a [Found],
    url: &str,
    recent: &[&Recent],
    explore: bool,
) -> Option<&'a Found> {
    let start = found.iter().position(|f| f.station.url == url);
    let (before, after) = found.split_at(start.map_or(0, |i| i + 1));
    let around = after.iter().chain(before);
    let choices: Vec<_> = around.filter(|f| f.station.url != url).collect();
    let skipped = |f: &Found| {
        let mut all = recent.iter();
        all.any(|r| r.skipped && r.url == f.station.url)
    };
    let preferred: Vec<_> = choices.iter().copied().filter(|f| !skipped(f)).collect();
    let age = |f: &Found| {
        let at = recent.iter().position(|r| r.url == f.station.url);
        at.unwrap_or(recent.len())
    };
    let last = recent.len().min(3);
    let mut fresh: Vec<_> = preferred
        .iter()
        .copied()
        .filter(|f| age(f) >= last)
        .collect();
    // Oldest first, so that a detour does not jump over the same stations for good.
    fresh.sort_by_key(|f| std::cmp::Reverse(age(f)));
    if explore && fresh.len() > 1 {
        let familiar = |tag: &String| recent.iter().take(2).any(|r| r.tags.contains(tag));
        let new = |f: &&&Found| {
            let mut tags = f.info.tags.iter();
            tags.any(|t| suggest::says_something(t) && !familiar(t))
        };
        if let Some(other) = fresh.iter().find(new) {
            return Some(other);
        }
    }
    let first = fresh.first().or(preferred.first()).or(choices.first());
    first.copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suggest::tests::found;

    // The cases of web/app/suggest.test.mjs.
    const DAY: u64 = 20_813; // 2026-12-26

    fn track(song: &str, facts: &str) -> Heard {
        Heard {
            when: "2026-12-26 12:00".into(),
            station: "S".into(),
            song: song.into(),
            facts: facts.into(),
        }
    }

    fn jazz(song: &str) -> Heard {
        track(song, "Jazz \u{b7} 1980")
    }

    fn base() -> Shares {
        vec![("rock".into(), 1.0)]
    }

    #[track_caller]
    fn same(got: &Shares, expected: &[(&str, f64)]) {
        assert_eq!(got.len(), expected.len(), "{got:?}");
        for (a, b) in got.iter().zip(expected) {
            assert!(a.0 == b.0 && (a.1 - b.1).abs() < 1e-9, "{got:?}");
        }
    }

    #[test]
    fn an_artist_counts_from_two_songs_or_a_favorite_on() {
        assert_eq!(day_of("1970-01-01"), Some(0));
        assert_eq!(day_of("2024-03-01").zip(day_of("2024-02-28")), {
            Some((19_783, 19_781))
        });
        assert_eq!(day_of(&jazz("").when), Some(DAY as i64));
        let one = jazz("İz - One");
        let mix = |history: &[Heard], liked: &[Heard]| personal(&base(), history, liked, DAY, 0.35);
        same(
            &mix(&[one.clone(), jazz("iz - ONE")], &[]),
            &[("rock", 1.0)],
        );
        same(
            &mix(&[one.clone(), jazz("Other - Two")], &[]),
            &[("rock", 1.0)],
        );
        let expected = [("rock", 0.65), ("jazz", 0.35)];
        same(&mix(&[one.clone(), jazz("iz - Two")], &[]), &expected);
        same(
            &mix(std::slice::from_ref(&one), std::slice::from_ref(&one)),
            &expected,
        );
    }

    #[test]
    fn old_songs_fade_and_odd_genres_never_become_questions() {
        let songs = [jazz("Band - One"), jazz("Band - Two")];
        let at = |day| personal(&base(), &songs, &[], day, 0.35);
        same(&at(DAY + 30), &[("rock", 0.825), ("jazz", 0.175)]);
        same(&at(DAY + 90), &[("rock", 1.0)]);
        let bad = [
            jazz("Radio"),
            track("X - Y", "1990"),
            track("X - Z", "rock&url=bad"),
            track("X - N", "News"),
        ];
        same(&personal(&base(), &[], &bad, DAY, 0.35), &[("rock", 1.0)]);
        assert_eq!(genre("Rap/Hip Hop"), "hip hop");
        // One artist does not drown the others.
        let liked = [jazz("A - One"), jazz("A - Two"), track("B - Three", "Folk")];
        let even = [("folk", 0.5), ("jazz", 0.5)];
        same(&personal(&Vec::new(), &[], &liked, DAY, 0.35), &even);
    }

    #[test]
    fn the_priority_chooses_the_genres() {
        let (song, liked) = ([jazz("Artist - New")], [track("B - Song", "Folk")]);
        let tags = ["radio".to_owned(), "metal".to_owned()];
        let on = Listening {
            history: &song,
            favorites: &liked,
            day: DAY,
            song: "Artist - New",
            station_tags: &tags,
        };
        let dream_pop = 1 << 5;
        let by = |priority, boost_favorites| {
            let taste = Taste {
                priority,
                styles: dream_pop,
                boost_favorites,
            };
            taste.shares(&base(), &on)
        };
        assert_eq!(by(0, true)[0].0, "rock");
        assert_eq!(by(ARTIST, true)[0].0, "jazz");
        same(&by(STYLE, true), &[("metal", 1.0)]);
        same(&by(PREFERENCES, true), &[("dream pop", 0.8), ("folk", 0.2)]);
        same(&by(PREFERENCES, false), &[("dream pop", 1.0)]);
        let nothing = Listening {
            history: &[],
            favorites: &[],
            song: "",
            station_tags: &[],
            ..on
        };
        for priority in 0..4 {
            let taste = Taste {
                priority,
                styles: 0,
                boost_favorites: true,
            };
            same(&taste.shares(&base(), &nothing), &[("rock", 1.0)]);
        }
        let all = Taste {
            priority: PREFERENCES,
            styles: 0b111111,
            boost_favorites: true,
        };
        let liked = [jazz("A - B")];
        let shares = all.shares(
            &base(),
            &Listening {
                favorites: &liked,
                ..nothing
            },
        );
        assert_eq!(shares[0].0, "jazz");
        assert_eq!(all.seeds(&shares), STYLES[..MOST_STYLES]);
    }

    fn recent(url: &str, skipped: bool) -> Recent {
        Recent {
            url: format!("http://{url}"),
            tags: Vec::new(),
            skipped,
        }
    }

    #[test]
    fn next_goes_around_and_relaxes_on_short_lists() {
        let picks = ["a", "b", "c", "d"].map(|n| found(n, "rock", "", "TR"));
        let (a, b, c) = (recent("a", false), recent("b", true), recent("c", false));
        let go = |from: &[Found], url: &str, recent: &[&Recent]| {
            let url = format!("http://{url}");
            next(from, &url, recent, false).map(|f| f.station.name.clone())
        };
        assert_eq!(go(&picks, "listed", &[]).as_deref(), Some("a"));
        assert_eq!(go(&picks, "a", &[]).as_deref(), Some("b"));
        assert_eq!(go(&picks, "d", &[]).as_deref(), Some("a"));
        assert_eq!(go(&picks[..1], "a", &[]), None);
        let heard = [&a, &b, &c];
        assert_eq!(go(&picks, "a", &heard).as_deref(), Some("d"));
        assert_eq!(go(&picks[..3], "a", &heard).as_deref(), Some("c"));
        assert_eq!(go(&picks[..2], "a", &heard).as_deref(), Some("b"));
    }

    #[test]
    fn detours_and_skips_starve_no_station() {
        for size in 2..8 {
            let tag = |i| if i == size - 1 { "jazz" } else { "rock" };
            let pool: Vec<_> = (0..size)
                .map(|i| found(&i.to_string(), tag(i), "", "TR"))
                .collect();
            let (mut heard, mut chosen) = (Vec::<Recent>::new(), HashSet::new());
            let mut now = String::new();
            for i in 1..=50 {
                let known: Vec<_> = heard.iter().collect();
                let pick = next(&pool, &now, &known, i % 5 == 0).unwrap();
                assert_ne!(pick.station.url, now);
                now = pick.station.url.clone();
                chosen.insert(now.clone());
                let skipped = pick.station.name == "0";
                let tags = pick.info.tags.clone();
                heard.insert(
                    0,
                    Recent {
                        url: now.clone(),
                        tags,
                        skipped,
                    },
                );
                heard.truncate(8);
            }
            assert_eq!(chosen.len(), size);
        }
    }
}
