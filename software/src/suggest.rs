//! "For you": what was listened to, kept on this computer, and which genres that points at.
//! Off until asked for; turning it off deletes the history.
use crate::{
    net::{self, Found},
    stations::{self, Info, Station},
};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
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

/// Mostly how well the genres fit, a little how popular the station is.
pub fn score(info: &Info, profile: &[(String, f64)], clicks: u32, most: u32) -> f64 {
    let fits: f64 = profile
        .iter()
        .filter(|(tag, _)| info.tags.contains(tag))
        .map(|(_, share)| share)
        .sum();
    let popular = (1.0 + clicks as f64).ln() / (2.0 + most as f64).ln();
    0.8 * fits.min(1.0) + 0.2 * popular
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

/// Asks the directory for stations of the favourite genres that are not in the list yet.
/// None when the history is too short or no genre is known.
pub fn picks(
    mut info: HashMap<String, Info>,
    listed: &[Station],
    country: &str,
) -> Result<Option<Picks>> {
    let log = load();
    if log.iter().map(|h| h.minutes).sum::<u32>() < ENOUGH_MINUTES {
        return Ok(None);
    }
    let heard = favourites(&log, today());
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
    let profile = profile(&heard, &info);
    let mut found: Vec<Found> = Vec::new();
    for (tag, _) in profile.iter().take(3) {
        for f in net::tagged(tag, country)? {
            let name = f.station.name.to_lowercase();
            let known = |s: &Station| s.url == f.station.url || s.name.to_lowercase() == name;
            if !listed.iter().any(known) && !found.iter().any(|x| known(&x.station)) {
                found.push(f);
            }
        }
    }
    if found.is_empty() {
        return Ok(None);
    }
    let most = found.iter().map(|f| f.clicks).max().unwrap_or(0);
    let value = |f: &Found| score(&f.info, &profile, f.clicks, most);
    found.sort_by(|a, b| value(b).total_cmp(&value(a)));
    found.truncate(7);
    let liked: Vec<_> = profile.iter().take(2).map(|p| p.0.as_str()).collect();
    Ok(Some(Picks {
        found,
        reason: format!("Sana göre: {} dinliyorsun", liked.join(", ")),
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
        let pop = score(&Info::new("TR", "pop"), &profile, 1, 1000);
        let jazz = score(&Info::new("TR", "jazz"), &profile, 1000, 1000);
        assert!(pop > jazz);
    }
}
