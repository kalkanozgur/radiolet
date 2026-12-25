//! "For you": what was listened to, kept on this computer, and which genres that points at.
//! Off until asked for; turning it off deletes the history. With a second switch the artists of
//! the songs heard are counted too, and MusicBrainz is asked what kind of music they make.
use crate::{
    history, lang, lock,
    net::{self, Found},
    stations::{self, Info, Station},
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::core::Result;

const KEPT_DAYS: u64 = 90;
/// A minute heard this long ago counts half.
const HALF_LIFE: f64 = 30.0;
/// Less than this says too little about anyone's taste.
pub const ENOUGH_MINUTES: u32 = 30;
/// Tags that name no kind of music.
const EMPTY_TAGS: [&str; 10] = [
    "radio", "radyo", "fm", "music", "müzik", "turkey", "türkiye", "turkiye", "live", "online",
];

/// Words of tags or names that mean talking, not music.
const TALK: [&str; 15] = [
    "news",
    "talk",
    "haber",
    "haberler",
    "sport",
    "sports",
    "spor",
    "politics",
    "podcast",
    "religious",
    "religion",
    "quran",
    "kuran",
    "christian",
    "gospel",
];
/// Suggestions this young are shown again without asking.
const FRESH: Duration = Duration::from_secs(6 * 60 * 60);

struct Last {
    at: Instant,
    key: String,
    found: Vec<Found>,
    reason: String,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

/// The last suggestions, if they were made from the same things not long ago.
pub fn remembered(key: &str) -> Option<(Vec<Found>, String)> {
    let last = lock(&LAST);
    let last = last.as_ref()?;
    (last.key == key && last.at.elapsed() < FRESH)
        .then(|| (last.found.clone(), last.reason.clone()))
}

pub fn remember(key: String, found: &[Found], reason: &str) {
    *lock(&LAST) = Some(Last {
        at: Instant::now(),
        key,
        found: found.to_vec(),
        reason: reason.into(),
    });
}

pub fn drop_remembered() {
    *lock(&LAST) = None;
}

/// Lines of artists kept at most.
const ARTIST_LINES: usize = 500;
/// The genres an artist's tags are turned into, as the station directory spells them. Anything
/// else (nationalities, instruments, jokes) is dropped.
const GENRES: [(&str, &str); 14] = [
    ("turkish pop", "turkish pop"),
    ("arabesk", "arabesk"),
    ("folk", "folk"),
    ("hip hop", "hip hop"),
    ("rap", "hip hop"),
    ("metal", "metal"),
    ("rock", "rock"),
    ("grunge", "rock"),
    ("jazz", "jazz"),
    ("classical", "classical"),
    ("electro", "electronic"),
    ("dance", "dance"),
    ("pop", "pop"),
    ("blues", "blues"),
];

/// Minutes of one station on one day.
#[derive(Debug, PartialEq)]
pub struct Heard {
    pub day: u64,
    pub url: String,
    pub minutes: u32,
}

fn path() -> PathBuf {
    stations::dir().join("listen.txt")
}

pub fn today() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs() / 86_400)
}

fn parse(text: &str) -> Vec<Heard> {
    let line = |line: &str| {
        let mut parts = line.split('\t');
        Some(Heard {
            day: parts.next()?.parse().ok()?,
            url: parts.next()?.into(),
            minutes: parts.next()?.parse().ok()?,
        })
    };
    text.lines().filter_map(line).collect()
}

/// One more minute of `url` today; old days fall out.
fn add_minute(log: &mut Vec<Heard>, url: &str, day: u64) {
    log.retain(|h| h.day + KEPT_DAYS > day);
    match log.iter_mut().find(|h| h.day == day && h.url == url) {
        Some(h) => h.minutes += 1,
        None => log.push(Heard {
            day,
            url: url.into(),
            minutes: 1,
        }),
    }
}

pub fn load() -> Vec<Heard> {
    parse(&fs::read_to_string(path()).unwrap_or_default())
}

pub fn record(url: &str) {
    let mut log = load();
    add_minute(&mut log, url, today());
    let text: String = log
        .iter()
        .map(|h| format!("{}\t{}\t{}\n", h.day, h.url, h.minutes))
        .collect();
    // A lost minute does no harm, so a failed write is ignored.
    let _ = fs::write(path(), text);
}

pub fn forget() {
    let _ = fs::remove_file(path());
    forget_artists();
}

pub fn forget_artists() {
    drop_remembered();
    let _ = fs::remove_file(stations::dir().join("artists.txt"));
    let _ = fs::remove_file(stations::dir().join("genres.txt"));
}

/// The artist of an "Artist - Song" title; none for adverts, programme names and web addresses.
fn artist_of(title: &str, station: &str) -> Option<String> {
    let artist = title.split_once(" - ")?.0.trim();
    let lower = artist.to_lowercase();
    let junk = ["http", "www.", ".com", "reklam"]
        .iter()
        .any(|j| lower.contains(j));
    let plain = (2..=60).contains(&artist.chars().count()) && !artist.contains(char::is_control);
    (plain && !junk && lower != station.to_lowercase()).then(|| artist.into())
}

/// One more song of its artist. The lines have the shape of the listening log, the artist in the
/// place of the address and songs in the place of minutes.
pub fn record_song(title: &str, station: &str) {
    let Some(artist) = artist_of(title, station) else {
        return;
    };
    let file = stations::dir().join("artists.txt");
    let mut log = parse(&fs::read_to_string(&file).unwrap_or_default());
    add_minute(&mut log, &artist, today());
    let skip = log.len().saturating_sub(ARTIST_LINES);
    let text: String = log[skip..]
        .iter()
        .map(|h| format!("{}\t{}\t{}\n", h.day, h.url, h.minutes))
        .collect();
    let _ = fs::write(file, text);
}

fn genres_of(tags: &[String]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.to_lowercase();
        // The first match only, so "turkish pop" does not count as "pop" as well.
        if let Some((_, genre)) = GENRES.iter().find(|(word, _)| tag.contains(word))
            && !found.iter().any(|f| f == genre)
        {
            found.push((*genre).into());
        }
    }
    found
}

/// A favorite says as much as half an hour of listening, and does not fade.
fn liked(key: impl Fn(&str, &str) -> Option<String>) -> impl Iterator<Item = Heard> {
    let songs = history::liked_songs().into_iter();
    songs.filter_map(move |(station, song)| {
        Some(Heard {
            url: key(&station, &song)?,
            day: today(),
            minutes: ENOUGH_MINUTES,
        })
    })
}

fn artists_heard() -> Vec<Heard> {
    let file = stations::dir().join("artists.txt");
    let mut log = parse(&fs::read_to_string(file).unwrap_or_default());
    log.extend(liked(|station, song| artist_of(song, station)));
    log
}

fn saved<'a>(genres: &'a str, artist: &str) -> Option<&'a str> {
    genres
        .lines()
        .find_map(|l| l.strip_prefix(artist)?.strip_prefix('\t'))
}

/// Genres of the most heard artists, from what was already asked. Stored as the station
/// information is, with the artist in the place of the address.
fn artist_genres() -> Vec<(String, f64)> {
    let text = fs::read_to_string(stations::dir().join("genres.txt")).unwrap_or_default();
    let log = artists_heard();
    let heard = favourites(&log, today());
    let known: HashMap<_, _> = heard
        .iter()
        .take(8)
        .filter_map(|(a, _)| Some(((*a).to_owned(), Info::new("", saved(&text, a)?))))
        .collect();
    profile(&heard, &known)
}

/// Asks about the most heard artists not asked about before. True when something was learned.
pub fn learn_artists() -> bool {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, SeqCst) {
        return false;
    }
    let file = stations::dir().join("genres.txt");
    let mut text = fs::read_to_string(&file).unwrap_or_default();
    let log = artists_heard();
    let unknown: Vec<_> = favourites(&log, today())
        .into_iter()
        .take(8)
        .filter(|(artist, _)| saved(&text, artist).is_none())
        .collect();
    let mut learned = false;
    for (i, (artist, _)) in unknown.iter().enumerate() {
        if i > 0 {
            thread::sleep(Duration::from_millis(1100));
        }
        // A busy service is asked again another time.
        if let Ok(tags) = net::artist_tags(artist) {
            text += &format!("{artist}\t{}\n", genres_of(&tags).join(","));
            learned = true;
        }
    }
    // Not written back when the history was deleted in the meantime.
    if learned && stations::dir().join("artists.txt").exists() {
        let _ = fs::write(file, &text);
    }
    BUSY.store(false, SeqCst);
    learned
}

/// Songs say more than the station they came from; either alone stands for both.
fn blend(songs: Vec<(String, f64)>, stations: Vec<(String, f64)>) -> Vec<(String, f64)> {
    if songs.is_empty() {
        return stations;
    }
    if stations.is_empty() {
        return songs;
    }
    let mut all: HashMap<String, f64> = HashMap::new();
    for (list, part) in [(songs, 0.6), (stations, 0.4)] {
        for (tag, share) in list {
            *all.entry(tag).or_default() += part * share;
        }
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all
}

/// Stations by how much they were listened to lately, most first.
pub fn favourites(log: &[Heard], day: u64) -> Vec<(&str, f64)> {
    let mut by_url: HashMap<&str, f64> = HashMap::new();
    for h in log {
        let age = day.saturating_sub(h.day) as f64;
        *by_url.entry(&h.url).or_default() += h.minutes as f64 * 0.5_f64.powf(age / HALF_LIFE);
    }
    let mut all: Vec<_> = by_url.into_iter().collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    all
}

fn music_tags(info: &Info) -> impl Iterator<Item = &String> {
    info.tags
        .iter()
        .filter(|t| !EMPTY_TAGS.contains(&t.as_str()))
}

/// The share of each genre in what was heard, largest first; the shares add up to 1.
pub fn profile(favourites: &[(&str, f64)], info: &HashMap<String, Info>) -> Vec<(String, f64)> {
    let mut tags: HashMap<&str, f64> = HashMap::new();
    for (url, weight) in favourites {
        let Some(info) = info.get(*url) else { continue };
        let count = music_tags(info).count();
        for tag in music_tags(info) {
            // A station with many tags says less about each of them.
            *tags.entry(tag).or_default() += weight / count as f64;
        }
    }
    let total: f64 = tags.values().sum();
    let mut all: Vec<_> = tags
        .into_iter()
        .map(|(t, w)| (t.to_owned(), w / total))
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all
}

fn words(text: &str) -> impl Iterator<Item = String> {
    text.replace('İ', "i")
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .into_iter()
}

fn talk(text: &str) -> bool {
    words(text).any(|w| TALK.contains(&w.as_str()))
}

/// Turkish and English are understood here.
fn spoken(language: &str) -> bool {
    language.contains("turkish") || language.contains("english")
}

/// How much of what was heard is of this station's genres.
fn fits(info: &Info, profile: &[(String, f64)]) -> f64 {
    let shares = profile.iter().filter(|(tag, _)| info.tags.contains(tag));
    shares.map(|(_, share)| share).sum::<f64>().min(1.0)
}

/// Whether a station may be suggested at all. Talk only to those who listen to it; no station
/// tagged with everything, with a poor sound, abroad in a language not understood, or of a
/// genre less liked than the favourite one by far.
fn allowed(f: &Found, profile: &[(String, f64)], home: &str) -> bool {
    let talked: f64 = profile.iter().filter(|p| talk(&p.0)).map(|p| p.1).sum();
    let tags = f.raw_tags.split(',').filter(|t| !t.trim().is_empty());
    let least = profile.first().map_or(0.0, |p| p.1.min(0.2));
    (talked >= 0.1 || !(talk(&f.raw_tags) || talk(&f.station.name)))
        && tags.count() <= 10
        && !(1..48).contains(&f.rate)
        && (f.info.country == home || spoken(&f.language))
        && fits(&f.info, profile) >= least
}

/// Mostly how well the genres fit and how much of the station is about them, a little the
/// language and how popular the station is.
fn score(f: &Found, profile: &[(String, f64)], home: &str, most: u32) -> f64 {
    let tags = f.raw_tags.split(',').map(str::trim);
    let count = tags
        .filter(|t| !t.is_empty() && !EMPTY_TAGS.contains(t))
        .count();
    let liked = profile
        .iter()
        .filter(|p| f.info.tags.contains(&p.0))
        .count();
    // Three at least, so one lucky tag does not count as a pure station.
    let purity = liked as f64 / count.max(3) as f64;
    let place = if f.info.country == home || spoken(&f.language) {
        1.0
    } else if f.language.is_empty() {
        0.5
    } else {
        0.0
    };
    let popular = (1.0 + f.clicks as f64).ln() / (2.0 + most as f64).ln();
    0.6 * fits(&f.info, profile) + 0.2 * purity.min(1.0) + 0.1 * place + 0.1 * popular
}

/// What makes two entries the same broadcast: the name without the words that only say it is a
/// radio or how it is encoded.
fn same_as(name: &str) -> String {
    const NOISE: [&str; 13] = [
        "radio", "radyo", "fm", "hd", "hq", "mp3", "aac", "kbps", "live", "64", "128", "192", "320",
    ];
    let bare = name.split('(').next().unwrap_or(name);
    let kept: Vec<_> = words(bare)
        .filter(|w| !NOISE.contains(&w.as_str()))
        .collect();
    if kept.is_empty() {
        name.to_lowercase()
    } else {
        kept.join(" ")
    }
}

/// Stations to try, with the line that says why.
pub struct Picks {
    pub found: Vec<Found>,
    pub reason: String,
    /// Genres looked up on the way, to be remembered.
    pub learned: Vec<(String, Info)>,
}

/// By address, or else by the name the list gives it.
fn look_up(url: &str, listed: &[Station], country: &str) -> Result<Option<Info>> {
    if let Some(info) = net::info_of(url)? {
        return Ok(Some(info));
    }
    let Some(station) = listed.iter().find(|s| s.url == url) else {
        return Ok(None);
    };
    let name = station.name.to_lowercase();
    let same = |f: &Found| !f.info.tags.is_empty() && f.station.name.to_lowercase() == name;
    Ok(net::search(&station.name, country)?
        .into_iter()
        .find(same)
        .map(|f| f.info))
}

/// Asks the directory, at home and abroad, for stations of the favourite genres that are not in
/// the list yet. Until enough was listened to, the list itself says what is liked.
/// None when no genre is known.
pub fn picks(
    mut info: HashMap<String, Info>,
    listed: &[Station],
    country: &str,
    artists: bool,
) -> Result<Option<Picks>> {
    let mut log = load();
    // The station a favorite was heard on counts as listened to.
    log.extend(liked(|station, _| {
        let found = listed.iter().find(|s| s.name == station);
        found.map(|s| s.url.clone())
    }));
    let short = log.iter().map(|h| h.minutes).sum::<u32>() < ENOUGH_MINUTES;
    let heard = if short {
        listed.iter().map(|s| (s.url.as_str(), 1.0)).collect()
    } else {
        favourites(&log, today())
    };
    let mut learned = Vec::new();
    // Stations typed in by hand have no genres yet; ask for the ones heard the most.
    for (url, _) in heard.iter().take(5) {
        if info.get(*url).is_none_or(|i| i.tags.is_empty())
            && let Some(found) = look_up(url, listed, country)?
        {
            info.insert((*url).into(), found.clone());
            learned.push(((*url).into(), found));
        }
    }
    let songs = if artists { artist_genres() } else { Vec::new() };
    let profile = blend(songs, profile(&heard, &info));
    // All at once: one after another they took many seconds.
    let answers: Vec<Result<Vec<Found>>> = thread::scope(|scope| {
        let mut asked = Vec::new();
        for (tag, _) in profile.iter().take(3) {
            asked.push(scope.spawn(move || net::tagged_english(tag)));
            if !country.is_empty() {
                asked.push(scope.spawn(move || net::tagged(tag, country)));
            }
        }
        asked.into_iter().filter_map(|a| a.join().ok()).collect()
    });
    let mut found = Vec::new();
    let mut failed = None;
    for answer in answers {
        match answer {
            Ok(list) => found.extend(list),
            Err(e) => failed = Some(e),
        }
    }
    // One failed question does no harm while the others answered.
    if let Some(e) = failed
        && found.is_empty()
    {
        return Err(e);
    }
    found.retain(|f| allowed(f, &profile, country));
    let most = found.iter().map(|f| f.clicks).max().unwrap_or(0);
    let value = |f: &Found| score(f, &profile, country, most);
    found.sort_by(|a, b| value(b).total_cmp(&value(a)));
    // The best of each broadcast, and none that the list already has.
    let mut names: HashSet<_> = listed.iter().map(|s| same_as(&s.name)).collect();
    let mut urls: HashSet<_> = listed.iter().map(|s| s.url.clone()).collect();
    found.retain(|f| {
        let new_name = names.insert(same_as(&f.station.name));
        urls.insert(f.station.url.clone()) && new_name
    });
    if found.is_empty() {
        return Ok(None);
    }
    // Neither home nor the rest of the world fills the whole page.
    let (mut home, mut abroad) = (0, 0);
    found.retain(|f| {
        let count = if f.info.country == country {
            &mut home
        } else {
            &mut abroad
        };
        *count += 1;
        *count <= 4
    });
    found.truncate(7);
    let liked: Vec<_> = profile.iter().take(2).map(|p| p.0.as_str()).collect();
    Ok(Some(Picks {
        found,
        reason: if short {
            lang::with(lang::BY_LIST, &liked.join(", "))
        } else {
            lang::with(lang::BY_HISTORY, &liked.join(", "))
        },
        learned,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_adds_up_and_forgets_old_days() {
        let mut log = parse("10\thttp://a\t5\nbozuk\n200\thttp://a\t1\n");
        add_minute(&mut log, "http://a", 200);
        add_minute(&mut log, "http://b", 200);
        let got: Vec<_> = log
            .iter()
            .map(|h| (h.day, h.url.as_str(), h.minutes))
            .collect();
        assert_eq!(got, [(200, "http://a", 2), (200, "http://b", 1)]);
    }

    #[test]
    fn only_artists_of_songs_are_kept_and_their_tags_become_genres() {
        assert_eq!(
            artist_of("Tarkan - Kuzu Kuzu", "Metro FM").as_deref(),
            Some("Tarkan")
        );
        assert_eq!(artist_of("Metro FM - Sabah", "metro fm"), None);
        assert_eq!(artist_of("www.radio.com - x", "A"), None);
        assert_eq!(artist_of("Haberler", "A"), None);
        let tags: Vec<String> = [
            "Turkish",
            "turkish pop",
            "alternative rock",
            "pianist",
            "grunge",
        ]
        .map(String::from)
        .into();
        assert_eq!(genres_of(&tags), ["turkish pop", "rock"]);
        let mixed = blend(vec![("rock".into(), 1.0)], vec![("pop".into(), 1.0)]);
        assert_eq!(mixed, [("rock".into(), 0.6), ("pop".into(), 0.4)]);
    }

    #[test]
    fn recent_listening_decides_the_genres() {
        let log = parse("100\thttp://old\t60\n190\thttp://new\t40\n190\thttp://bare\t5\n");
        let heard = favourites(&log, 190);
        assert_eq!(heard[0].0, "http://new");
        let info = HashMap::from([
            ("http://old".into(), Info::new("TR", "rock")),
            ("http://new".into(), Info::new("TR", "pop,radio")),
        ]);
        let profile = profile(&heard, &info);
        assert_eq!(profile[0].0, "pop");
        assert!((profile.iter().map(|p| p.1).sum::<f64>() - 1.0).abs() < 1e-9);
        // A fitting station beats a popular one that does not fit.
        let pop = score(&found("A", "pop", "turkish", "TR"), &profile, "TR", 1000);
        let mut loud = found("B", "jazz", "turkish", "TR");
        loud.clicks = 1000;
        assert!(pop > score(&loud, &profile, "TR", 1000));
        // A station of the genre alone beats one that has it among many.
        let many = found("C", "pop,a,b,c,d,e", "turkish", "TR");
        assert!(pop > score(&many, &profile, "TR", 1000));
    }

    fn found(name: &str, tags: &str, language: &str, country: &str) -> Found {
        Found {
            station: Station {
                name: name.into(),
                url: format!("http://{name}"),
            },
            info: Info::new(country, tags),
            raw_tags: tags.into(),
            language: language.into(),
            rate: 128,
            clicks: 0,
            detail: String::new(),
        }
    }

    #[test]
    fn talk_spam_poor_sound_and_strange_tongues_are_not_suggested() {
        let profile = vec![("pop".to_owned(), 0.6), ("rock".to_owned(), 0.4)];
        let ok = |f: &Found| allowed(f, &profile, "TR");
        assert!(ok(&found("A", "pop", "", "TR")));
        assert!(ok(&found("A", "pop", "english", "GB")));
        assert!(!ok(&found("A", "pop", "", "RS")));
        assert!(!ok(&found("A", "pop", "serbian", "RS")));
        assert!(!ok(&found("A", "pop,a,b,c,d,e,news", "turkish", "TR")));
        assert!(!ok(&found("Spor FM", "pop", "turkish", "TR")));
        assert!(!ok(&found("A", "pop,a,b,c,d,e,f,g,h,i,j", "turkish", "TR")));
        assert!(!ok(&found("A", "jazz", "turkish", "TR")));
        let mut poor = found("A", "pop", "turkish", "TR");
        poor.rate = 32;
        assert!(!ok(&poor));
        // Those who listen to news may be offered more of it.
        let news = vec![("news".to_owned(), 0.5), ("pop".to_owned(), 0.5)];
        assert!(allowed(
            &found("A", "news,pop", "turkish", "TR"),
            &news,
            "TR"
        ));
        assert_eq!(same_as("Metro FM 128 kbps"), same_as("METRO (HD)"));
        assert_ne!(same_as("Radyo 7"), same_as("Radyo 45"));
    }
}
