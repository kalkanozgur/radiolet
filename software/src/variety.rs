//! Which genres are asked for and which stations make the pages; the rules of web/app/suggest.js,
//! step by step, so that every platform shows the same.
use crate::{
    net::Found,
    stations::Station,
    suggest::{self, Heard},
    taste::{self, STYLES, Taste},
};
use std::collections::{HashMap, HashSet};

/// Genres near another one, as the directory spells them. The first whose name is part of the
/// genre counts.
const NEAR: &[(&str, &[&str])] = &[
    ("turkish pop", &["arabesk", "türkü", "dance"]),
    ("arabesk", &["türkü", "turkish pop", "folk"]),
    ("türkü", &["arabesk", "folk", "turkish pop"]),
    ("indie", &["alternative rock", "new wave", "folk"]),
    (
        "psychedelic",
        &["progressive rock", "indie rock", "ambient"],
    ),
    ("dream pop", &["indie rock", "ambient", "synthpop"]),
    ("alternative", &["indie rock", "grunge", "punk"]),
    ("metal", &["hard rock", "progressive rock", "punk"]),
    ("punk", &["ska", "grunge", "alternative rock"]),
    (
        "rock",
        &["blues", "indie rock", "progressive rock", "grunge"],
    ),
    ("jazz", &["soul", "swing", "funk", "blues"]),
    ("blues", &["soul", "jazz", "country"]),
    ("classical", &["opera", "ambient", "jazz"]),
    ("hip hop", &["rnb", "funk", "soul"]),
    ("rap", &["hip hop", "rnb", "funk"]),
    ("rnb", &["soul", "hip hop", "funk"]),
    ("soul", &["funk", "rnb", "jazz"]),
    ("funk", &["soul", "disco", "jazz"]),
    ("house", &["techno", "disco", "chillout"]),
    ("techno", &["house", "electronic", "ambient"]),
    ("dance", &["house", "disco", "electronic"]),
    ("electro", &["house", "ambient", "synthpop"]),
    ("ambient", &["chillout", "classical", "electronic"]),
    ("reggae", &["ska", "latin", "soul"]),
    ("latin", &["salsa", "reggae", "dance"]),
    ("folk", &["country", "blues", "indie rock"]),
    ("oldies", &["soul", "country", "classic rock"]),
    ("new wave", &["synthpop", "indie rock", "punk"]),
    ("pop", &["dance", "rnb", "synthpop", "disco"]),
];

/// They carry the streams of stations that have nothing to do with each other.
const HOSTS: &[&str] = &[
    "akamaized.net",
    "amazonaws.com",
    "asurahosting.com",
    "cdnstream.com",
    "cdnstream1.com",
    "citrus3.com",
    "cloudfront.net",
    "fastcast4u.com",
    "ihrhls.com",
    "infomaniak.ch",
    "laut.fm",
    "liderhost.com.tr",
    "live365.com",
    "mediacp.eu",
    "netradyom.com",
    "netyayin.net",
    "ozelip.com",
    "radio.co",
    "radioca.st",
    "radiojar.com",
    "radioking.com",
    "radyohizmeti.com",
    "radyotvonline.com",
    "radyotvonline.net",
    "rcast.net",
    "securenetsystems.net",
    "sharp-stream.com",
    "shoutca.st",
    "ssl-stream.com",
    "streamabc.net",
    "streamguys1.com",
    "streamtheworld.com",
    "torontocast.com",
    "yayin.com.tr",
    "yayindakiler.com",
    "yesstreaming.net",
    "zeno.fm",
];

/// Hardly any station has these.
const RARE: [&str; 2] = ["psychedelic pop", "dream pop"];
const AT_HOME_ONLY: [&str; 3] = ["turkish pop", "arabesk", "türkü"];

/// What to ask the directory for: `seeds`, the genres that decide, and when nothing was picked by
/// hand also one `near` them and one for a `surprise`, others every day. Empty when there is none.
#[derive(Default)]
pub struct Plan {
    pub seeds: Vec<String>,
    pub near: &'static str,
    pub surprise: &'static str,
}

impl Plan {
    pub fn asked(&self) -> Vec<&str> {
        let seeds = self.seeds.iter().map(String::as_str);
        let more = [self.near, self.surprise].into_iter();
        seeds.chain(more.filter(|tag| !tag.is_empty())).collect()
    }
}

fn of_day<T>(all: &[T], day: u64) -> Option<&T> {
    all.get((day % all.len().max(1) as u64) as usize)
}

pub fn plan(shares: &[(String, f64)], taste: &Taste, home: &str, day: u64) -> Plan {
    let chosen = taste.chosen();
    // What favorites add never pushes out a chosen one.
    let tags: Vec<&str> = shares.iter().map(|s| s.0.as_str()).collect();
    let mut seen = HashSet::new();
    let most = if chosen.is_empty() {
        3
    } else {
        taste::MOST_STYLES
    };
    let top: Vec<&str> = (chosen.iter().chain(&tags).copied())
        .filter(|tag| seen.insert(*tag))
        .take(most)
        .collect();
    let mut plan = Plan {
        seeds: top.iter().map(|t| (*t).into()).collect(),
        ..Plan::default()
    };
    let smart = chosen.is_empty() && ![taste::ARTIST, taste::STYLE].contains(&taste.priority);
    if !smart || top.is_empty() {
        return plan;
    }
    let fresh = |tag: &str| {
        !tags.contains(&tag)
            && !RARE.contains(&tag)
            && (home == "TR" || !AT_HOME_ONLY.contains(&tag))
    };
    let small = tags.iter().take(10).skip(3).copied();
    let small: Vec<_> = small.filter(|tag| !suggest::talk(tag)).collect();
    let mut around: Vec<&'static str> = Vec::new();
    for tag in &top {
        let near = NEAR.iter().find(|(name, _)| tag.contains(name));
        for one in near.map_or(&[][..], |n| n.1) {
            if !around.contains(one) {
                around.push(one);
            }
        }
    }
    let near: Vec<_> = around.iter().copied().filter(|t| fresh(t)).collect();
    let surprise: Vec<_> = STYLES
        .into_iter()
        .filter(|t| fresh(t) && !around.contains(t))
        .collect();
    plan.near = of_day(&near, day).copied().unwrap_or_default();
    plan.surprise = of_day(&surprise, day).copied().unwrap_or_default();
    plan.seeds
        .extend(of_day(&small, day).map(|t| (*t).to_owned()));
    plan
}

/// Who is behind a station: the domain, unless many share it, and what its name starts with.
pub fn owners(station: &Station) -> Vec<String> {
    let name = &station.name;
    let cut = [name.find(" - "), name.find([':', '|'])];
    let start = name[..cut.into_iter().flatten().min().unwrap_or(name.len())].trim();
    let title = suggest::same_as(if start.is_empty() { name } else { start });
    let host = station.url.split('/').nth(2).unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default().to_lowercase();
    let labels: Vec<_> = host.split('.').collect();
    let n = labels.len();
    let wide = n > 2 && labels[n - 1].len() == 2 && labels[n - 2].len() <= 3;
    let domain = labels[n.saturating_sub(if wide { 3 } else { 2 })..].join(".");
    let last = labels[n - 1];
    let number = !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit());
    if number || HOSTS.contains(&domain.as_str()) {
        vec![title]
    } else {
        vec![title, domain]
    }
}

/// How many suggestions show at a time, and how many pages there are to go on to.
pub const PAGE: usize = 7;
const PAGES: usize = 3;
const SLOTS: [&str; PAGE] = ["", "home", "near", "", "abroad", "home", "surprise"];

/// What was shown on earlier days moves back: further for every day, less the longer ago. Today's
/// page stays as it is.
pub fn shown_before(log: &[Heard], day: u64) -> HashMap<String, f64> {
    let mut back = HashMap::new();
    for h in log.iter().filter(|h| h.day < day) {
        let age = (day - h.day - 1) as f64;
        *back.entry(h.url.clone()).or_default() += 0.12 * 0.5_f64.powf(age / 3.0);
    }
    back
}

/// How many of their genres two stations share, from 0 to 1.
fn alike(a: &Found, b: &Found) -> f64 {
    let music = |f: &Found| {
        let tags = f.info.tags.iter();
        tags.filter(|t| suggest::says_something(t))
            .cloned()
            .collect::<Vec<_>>()
    };
    let (x, y) = (music(a), music(b));
    let both = x.iter().filter(|tag| y.contains(tag)).count();
    let all = x.len() + y.len() - both;
    if all == 0 {
        0.0
    } else {
        both as f64 / all as f64
    }
}

struct Candidate {
    f: Found,
    value: f64,
    owners: Vec<String>,
}

/// The best of the `wanted` ones, by rules that give way one after another when nothing else is
/// left: one station of an owner on a page, and not too many of one country.
fn pick(
    left: &[Candidate],
    page: &[Candidate],
    home: &str,
    by_hand: bool,
    wanted: impl Fn(&Candidate) -> bool,
) -> Option<usize> {
    let other_owner =
        |c: &Candidate| !(page.iter()).any(|o| o.owners.iter().any(|w| c.owners.contains(w)));
    let room = |c: &Candidate| {
        let country = &c.f.info.country;
        let most = match (by_hand, country == home) {
            (true, _) => PAGE,
            (false, true) => 4,
            (false, false) => 2,
        };
        page.iter().filter(|o| o.f.info.country == *country).count() < most
    };
    (0..=2).rev().find_map(|rules| {
        let mut top: Option<(usize, f64)> = None;
        for (i, c) in left.iter().enumerate() {
            if !wanted(c) || (rules > 0 && !other_owner(c)) || (rules > 1 && !room(c)) {
                continue;
            }
            let same = page.iter().map(|o| alike(&o.f, &c.f)).fold(0.0, f64::max);
            let value = 0.8 * c.value - 0.2 * same;
            if top.is_none_or(|t| value > t.1) {
                top = Some((i, value));
            }
        }
        top.map(|t| t.0)
    })
}

/// What the ranking goes by besides the taste.
pub struct Wanted<'a> {
    pub plan: &'a Plan,
    /// Just discovered.
    pub recent: &'a [String],
    /// From `shown_before`.
    pub shown: &'a HashMap<String, f64>,
    /// The styles picked by hand.
    pub chosen: &'a [&'a str],
}

/// Stations to show, page after page: good ones that are also unlike the others of their page.
/// `why` says what each is there for. None is `listed`; the recent and the shown ones move back.
/// Of the styles chosen by hand each shows its best station before any shows a second, and
/// countries do not matter.
pub fn best(
    mut found: Vec<Found>,
    shares: &[(String, f64)],
    listed: &[Station],
    home: &str,
    wanted: &Wanted,
) -> Vec<Found> {
    let Wanted {
        plan,
        recent,
        shown,
        chosen,
    } = *wanted;
    let asked = plan.asked();
    found.retain(|f| suggest::allowed(f, shares, home, &asked));
    let most = found.iter().map(|f| f.clicks).max().unwrap_or(0);
    let mut left: Vec<_> = found
        .into_iter()
        .map(|f| {
            let again = if recent.contains(&f.station.url) {
                0.5
            } else {
                0.0
            };
            let before = shown.get(&f.station.url).copied().unwrap_or(0.0);
            Candidate {
                value: suggest::score(&f, shares, home, most) - again - before,
                owners: owners(&f.station),
                f,
            }
        })
        .collect();
    // The address decides between equals, so that every platform shows the same.
    left.sort_by(|a, b| {
        let by_value = b.value.total_cmp(&a.value);
        by_value.then_with(|| a.f.station.url.cmp(&b.f.station.url))
    });
    let mut names: HashSet<_> = listed.iter().map(|s| suggest::same_as(&s.name)).collect();
    let mut urls: HashSet<_> = listed.iter().map(|s| s.url.clone()).collect();
    left.retain(|c| {
        let name = suggest::same_as(&c.f.station.name);
        if names.contains(&name) || urls.contains(&c.f.station.url) {
            return false;
        }
        names.insert(name);
        urls.insert(c.f.station.url.clone());
        true
    });
    let has = |c: &Candidate, tag: &str| suggest::is_tagged(&c.f, tag);
    let own = |c: &Candidate| {
        plan.seeds.iter().any(|tag| has(c, tag)) || !(has(c, plan.near) || has(c, plan.surprise))
    };
    let by_hand = !chosen.is_empty();
    let mut all = Vec::new();
    for p in 0..PAGES {
        let mut page: Vec<Candidate> = Vec::new();
        let mut take = |c: Candidate, why: &'static str, page: &mut Vec<Candidate>| {
            all.push(Found { why, ..c.f.clone() });
            page.push(c);
        };
        if p == 0 {
            for style in chosen {
                if let Some(i) = left.iter().position(|c| has(c, style))
                    && page.len() < PAGE
                {
                    take(left.remove(i), "", &mut page);
                }
            }
        }
        while page.len() < PAGE && !left.is_empty() {
            let why = if by_hand { "" } else { SLOTS[page.len()] };
            let fits = |c: &Candidate| match why {
                "home" => own(c) && !home.is_empty() && c.f.info.country == home,
                "near" => has(c, plan.near),
                "abroad" => {
                    own(c)
                        && !home.is_empty()
                        && !c.f.info.country.is_empty()
                        && c.f.info.country != home
                        && !page.iter().any(|o| o.f.info.country == c.f.info.country)
                }
                "surprise" => has(c, plan.surprise) && suggest::fits(&c.f.info, shares) == 0.0,
                _ => false,
            };
            let find = |test: &dyn Fn(&Candidate) -> bool| pick(&left, &page, home, by_hand, test);
            let (i, why) = match find(&fits) {
                Some(i) => (i, if why == "home" { "" } else { why }),
                None => match find(&own).or_else(|| find(&|_| true)) {
                    Some(i) => (i, ""),
                    None => break,
                },
            };
            take(left.remove(i), why, &mut page);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        stations::Info,
        suggest::{favourites, tests::found},
    };

    fn ranked(
        all: Vec<Found>,
        shares: &[(String, f64)],
        listed: &[Station],
        recent: &[&str],
        chosen: &[&str],
    ) -> String {
        let plan = Plan {
            seeds: chosen.iter().map(|c| (*c).into()).collect(),
            ..Plan::default()
        };
        let recent: Vec<_> = recent.iter().map(|r| r.to_string()).collect();
        let wanted = Wanted {
            plan: &plan,
            recent: &recent,
            shown: &HashMap::new(),
            chosen,
        };
        let best = best(all, shares, listed, "TR", &wanted);
        let names: Vec<_> = best.into_iter().map(|f| f.station.name).collect();
        names.join(" ")
    }

    #[test]
    fn a_station_just_heard_moves_back_and_a_long_day_counts_less() {
        let shares = vec![("rock".to_owned(), 1.0)];
        let names = |listed: &[Station], heard: &[&str]| {
            let mut loud = found("A", "rock", "", "TR");
            loud.clicks = 30;
            let all = vec![loud, found("B", "rock", "", "TR")];
            ranked(all, &shares, listed, heard, &[])
        };
        assert_eq!(names(&[], &[]), "A B");
        assert_eq!(names(&[], &["http://A"]), "B A");
        assert_eq!(names(&[found("A", "", "", "").station], &[]), "B");
        let log = [("a", 30), ("b", 120)].map(|(url, minutes)| Heard {
            day: 100,
            url: url.into(),
            minutes,
        });
        assert_eq!(favourites(&log, 100), [("b", 60.0), ("a", 30.0)]);
    }

    #[test]
    fn each_style_picked_by_hand_shows_its_best_station_first() {
        let shares = vec![("rock".to_owned(), 0.9), ("jazz".to_owned(), 0.1)];
        let all = [
            ("R1", "rock", 90),
            ("R2", "rock", 80),
            ("R3", "rock", 70),
            ("J", "jazz", 1),
        ];
        let all = all.map(|(name, tag, clicks)| Found {
            clicks,
            ..found(name, tag, "english", "DE")
        });
        let names = |chosen: &[&str]| ranked(all.to_vec(), &shares, &[], &[], chosen);
        assert_eq!(names(&[]), "R1 R2 R3");
        assert_eq!(names(&["rock", "jazz"]), "R1 J R2 R3");
    }

    /// The samples every app is held to.
    #[test]
    fn suggests_the_same_as_the_other_apps() {
        let text = include_str!("../../testdata/suggest.txt");
        let lines: Vec<Vec<&str>> = (text.lines())
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.split('\t').collect())
            .collect();
        let list = |words: &'static str, by: char| words.split(by).filter(|w| !w.is_empty());
        let mut stations = Vec::new();
        for l in lines.iter().filter(|l| l[0] == "station") {
            stations.push(Found {
                station: Station {
                    name: l[1].into(),
                    url: l[2].into(),
                },
                info: Info::new(l[3], l[4]),
                raw_tags: l[4].into(),
                language: l[5].into(),
                rate: l[6].parse().unwrap(),
                clicks: l[7].parse().unwrap(),
                detail: String::new(),
                why: "",
            });
        }
        for l in lines.iter().filter(|l| l[0] == "owners") {
            let station = Station {
                name: l[1].into(),
                url: l[2].into(),
            };
            assert_eq!(owners(&station).join(","), l[3], "{}", l[1]);
        }
        let mut cases = 0;
        let mut rest = lines.iter().skip_while(|l| l[0] != "case").peekable();
        while let Some(case) = rest.next() {
            let (name, home) = (case[1], case[2]);
            let day: u64 = case[3].parse().unwrap();
            let shares: Vec<_> = list(case[4], ',')
                .map(|s| {
                    let (tag, share) = s.split_once('=').unwrap();
                    (tag.to_owned(), share.parse::<f64>().unwrap())
                })
                .collect();
            let chosen: Vec<_> = list(case[5], ',').collect();
            let on = |tag: &&str| chosen.contains(tag) as usize;
            let bits = STYLES.iter().enumerate().map(|(i, tag)| on(tag) << i);
            let taste = Taste {
                priority: if chosen.is_empty() {
                    0
                } else {
                    taste::PREFERENCES
                },
                styles: bits.sum(),
                boost_favorites: true,
            };
            let plan = plan(&shares, &taste, home, day);
            let asked = rest.next().unwrap();
            let got = [&plan.seeds.join(",")[..], plan.near, plan.surprise];
            assert_eq!(got, asked[1..], "{name}");
            let recent: Vec<_> = list(case[6], ' ').map(String::from).collect();
            let log: Vec<_> = list(case[7], ' ')
                .map(|s| {
                    let (day, url) = s.split_once('@').unwrap();
                    Heard {
                        day: day.parse().unwrap(),
                        url: url.into(),
                        minutes: 1,
                    }
                })
                .collect();
            let wanted = Wanted {
                plan: &plan,
                recent: &recent,
                shown: &shown_before(&log, day),
                chosen: &chosen,
            };
            let found = best(stations.clone(), &shares, &[], home, &wanted);
            let got: Vec<_> = found.iter().map(|f| (f.why, &f.station.url[..])).collect();
            let mut picks = Vec::new();
            while let Some(l) = rest.next_if(|l| l[0] == "pick") {
                picks.push((l[1], l[2]));
            }
            assert_eq!(got, picks, "{name}");
            cases += 1;
        }
        assert_eq!(cases, 6);
    }
}
