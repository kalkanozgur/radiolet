//! What a station says it played. Asked only when its tab on the history page is opened.
//! The rules are those of web/app/logic.js and Played.kt.
use crate::{history::Heard, net};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::{
    Data::Json::{JsonArray, JsonObject},
    Win32::{
        Foundation::{E_FAIL, FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    },
    core::{HSTRING, Result, h},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Triton,
    Soma,
    Eksen,
}

/// A song and the second it began.
type Played = (i64, String);

const DAY: i64 = 86_400;

/// Where a station publishes its songs and the address to ask; nothing for most.
pub fn source(url: &str) -> Option<(Kind, String)> {
    let mut parts = url.splitn(4, '/');
    let host = parts.nth(2)?.split(':').next()?.to_ascii_lowercase();
    let path = parts.next().unwrap_or_default().split(['?', '#']).next()?;
    if host.ends_with(".streamtheworld.com") {
        let last = path.rsplit('/').next()?;
        let bare = match last.rsplit_once('.') {
            Some((name, end))
                if end.eq_ignore_ascii_case("mp3") || end.eq_ignore_ascii_case("aac") =>
            {
                name
            }
            _ => last,
        };
        let mount = bare.strip_suffix("_SC").unwrap_or(bare);
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"_-".contains(&b);
        return (!mount.is_empty() && mount.bytes().all(plain)).then(|| {
            let ask = format!(
                "https://np.tritondigital.com/public/nowplaying?mountName={mount}&numberToFetch=30&eventType=track"
            );
            (Kind::Triton, ask)
        });
    }
    if host.ends_with(".somafm.com") {
        let (channel, rest) = path.split_once('-')?;
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
        let good = !channel.is_empty()
            && channel.bytes().all(plain)
            && rest.starts_with(|c: char| c.is_ascii_digit());
        return good.then(|| {
            (
                Kind::Soma,
                format!("https://somafm.com/songs/{channel}.json"),
            )
        });
    }
    let eksen = host == "eksenwmp.radyotvonline.com"
        || host.ends_with(".radyotvonline.net") && path.starts_with("radyoeksen/");
    eksen.then(|| {
        let ask = "https://radioeksen.com/umbraco/api/EksenApi/GetLast10Songs";
        (Kind::Eksen, ask.into())
    })
}

fn song(at: Option<i64>, artist: &str, title: &str) -> Option<Played> {
    let tidy = |s: &str| s.replace(char::is_control, " ").trim().to_string();
    let (artist, title) = (tidy(artist), tidy(title));
    let at = at.filter(|at| *at > 0 && !title.is_empty())?;
    Some(if artist.is_empty() {
        (at, title)
    } else {
        (at, format!("{artist} - {title}"))
    })
}

/// Radyo Eksen gives only the hour, in Turkey, which is three hours ahead all year.
fn turkish_hour(hour: &str, now: i64) -> Option<i64> {
    let (h, m) = hour.split_once(':')?;
    let (h, m): (u8, u8) = (h.parse().ok()?, m.parse().ok()?);
    let midnight = (now + 10_800) / DAY * DAY - 10_800;
    let at = midnight + i64::from(h) * 3600 + i64::from(m) * 60;
    Some(if at > now + 600 { at - DAY } else { at })
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let found = text.split_once(start).and_then(|(_, t)| t.split_once(end));
    found.map_or("", |(found, _)| found)
}

/// The songs of an answer, the newest first.
fn songs(kind: Kind, text: &str, now: i64) -> Result<Vec<Played>> {
    let of = |it: &JsonObject, name: &HSTRING| {
        let text = it.GetNamedString(name).map(|s| s.to_string_lossy());
        text.unwrap_or_default()
    };
    let objects = |list: JsonArray| -> Result<Vec<JsonObject>> {
        Ok((0..list.Size()?)
            .filter_map(|i| list.GetObjectAt(i).ok())
            .collect())
    };
    Ok(match kind {
        Kind::Triton => text
            .split("<nowplaying-info ")
            .skip(1)
            .filter_map(|item| {
                let of = |name| between(item, &format!("name=\"{name}\"><![CDATA["), "]]>");
                let at = between(item, "timestamp=\"", "\"").parse().ok();
                song(at, of("track_artist_name"), of("cue_title"))
            })
            .collect(),
        Kind::Soma => {
            let list = JsonObject::Parse(&text.into())?.GetNamedArray(h!("songs"))?;
            let read = |it: &JsonObject| {
                let at = of(it, h!("date")).parse().ok();
                song(at, &of(it, h!("artist")), &of(it, h!("title")))
            };
            objects(list)?.iter().filter_map(read).collect()
        }
        Kind::Eksen => {
            let read = |it: &JsonObject| {
                let at = turkish_hour(&of(it, h!("SongTime")), now);
                song(at, "", &of(it, h!("SongName")))
            };
            let list = JsonArray::Parse(&text.into())?;
            objects(list)?.iter().filter_map(read).collect()
        }
    })
}

/// As the history writes it: "2026-12-25 15:04".
fn local(at: i64) -> Option<String> {
    let ticks = at.checked_add(11_644_473_600)?.checked_mul(10_000_000)?;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let (mut world, mut t) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: the pointers are to locals that outlive each call.
    unsafe {
        FileTimeToSystemTime(&file, &mut world).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &world, &mut t).ok()?;
    }
    Some(format!(
        "{}-{:02}-{:02} {:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute
    ))
}

/// Asks the station; blocks.
pub fn ask((kind, url): &(Kind, String), station: &str) -> Result<Vec<Heard>> {
    let answer = net::bytes(url, 1_000_000)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |t| t.as_secs() as i64);
    let heard = |(at, song)| {
        Some(Heard {
            when: local(at)?,
            station: station.into(),
            song,
            facts: String::new(),
        })
    };
    let all = songs(*kind, &String::from_utf8_lossy(&answer), now)?;
    let all: Vec<_> = all.into_iter().filter_map(heard).collect();
    // An empty answer says no more than none.
    if all.is_empty() {
        return Err(E_FAIL.into());
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same file tests the Android and the web app.
    #[test]
    fn what_a_station_played_as_the_shared_cases_say() {
        let kind = |name| match name {
            "triton" => Kind::Triton,
            "soma" => Kind::Soma,
            _ => Kind::Eksen,
        };
        let (mut sources, mut answers) = (0, Vec::new());
        for line in include_str!("../../testdata/station-songs.txt").lines() {
            let part: Vec<_> = line.splitn(4, '\t').collect();
            match part[0] {
                "source" => {
                    let wanted = (part[2] != "-").then(|| (kind(part[2]), part[3].to_string()));
                    assert_eq!(source(part[1]), wanted, "{}", part[1]);
                    sources += 1;
                }
                "answer" => {
                    let now = part[2].parse().unwrap();
                    answers.push((songs(kind(part[1]), part[3], now).unwrap(), Vec::new()));
                }
                "song" => {
                    let wanted = &mut answers.last_mut().unwrap().1;
                    wanted.push((part[1].parse().unwrap(), part[2].to_string()));
                }
                _ => {}
            }
        }
        for (found, wanted) in &answers {
            assert_eq!(found, wanted);
        }
        assert_eq!((sources, answers.len()), (10, 3));
    }

    #[test]
    #[ignore = "needs the network"]
    fn stations_answer() {
        for url in [
            "http://x.live.streamtheworld.com/METRO_FM_SC",
            "https://ice6.somafm.com/u80s-128-mp3",
            "https://dygedge.radyotvonline.net/radyoeksen/playlist.m3u8",
        ] {
            let all = ask(&source(url).unwrap(), "S").unwrap();
            assert!(all.len() >= 5, "{url}: {}", all.len());
            println!("{url}: {} songs, {:?}", all.len(), all[0]);
        }
    }
}
