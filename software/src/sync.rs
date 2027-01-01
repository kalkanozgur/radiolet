//! Joins what the devices of one account wrote, and what this one makes of its own lists. The
//! format and its rules: docs/data-format.md; the same as web/app/sync.js, with the same cases.
use crate::{
    history::{Heard, same_as},
    lists::List,
    loudness::Level,
};
use std::collections::{BTreeMap, HashMap};

const DAY: u64 = 86_400_000;
/// The newest that stay, of the kinds that would grow without end.
const KEPT: [(&str, usize); 2] = [("heard", 200), ("loud", 500)];
/// Bytes of a file; a longer one is neither read nor written.
pub const LIMIT: usize = 1_000_000;

/// The lists of this device; the history is none when it is not synced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Local {
    pub favorites: Vec<Heard>,
    pub lists: Vec<List>,
    pub history: Option<Vec<Heard>>,
    pub loudness: Vec<(String, Level)>,
}

/// Who writes, when, and how its lists write a time.
pub struct Writer<'a> {
    pub device: &'a str,
    pub now: u64,
    pub ms: fn(&str) -> Option<u64>,
}

/// In the order that says which of two is newer.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    time: u64,
    device: String,
    line: String,
    plus: bool,
    kind: String,
    key: String,
}

impl Entry {
    fn fields(&self) -> Vec<&str> {
        self.line.split('\t').skip(5).collect()
    }
}

fn number(text: &str, most: usize) -> Option<u64> {
    let good = (1..=most).contains(&text.len()) && text.bytes().all(|c| c.is_ascii_digit());
    text.parse().ok().filter(|_| good)
}

pub fn is_id(text: &str) -> bool {
    text.len() == 16 && text.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_lufs(text: &str) -> bool {
    let Some(text) = text.strip_prefix('-') else {
        return false;
    };
    let (whole, rest) = text.split_once('.').unwrap_or((text, "0"));
    number(whole, 2).is_some() && number(rest, 1).is_some()
}

fn is_address(text: &str) -> bool {
    let rest = text
        .strip_prefix("https://")
        .or(text.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty() && !r.starts_with(['/', '?', '#']))
        && !text.contains(char::is_whitespace)
}

/// The lines come from a file, so only what has the expected shape is kept.
fn parse_line(line: &str, now: u64) -> Option<Entry> {
    if line.chars().any(|c| c.is_control() && c != '\t') {
        return None;
    }
    let parts: Vec<_> = line.split('\t').collect();
    let [time, device, sign, kind, key, fields @ ..] = &parts[..] else {
        return None;
    };
    let time = number(time, 15).filter(|t| *t <= now + DAY)?;
    let plus = match *sign {
        "+" => true,
        "-" => false,
        _ => return None,
    };
    let saved = |song: &str| matches!(fields, [time, _, name, _] if number(time, 15).is_some() && same_as(name) == song);
    let (good_key, good_fields) = match *kind {
        "fav" => (!key.is_empty(), saved(key)),
        "list" => (
            is_id(key),
            matches!(fields, [name] if !name.trim().is_empty()),
        ),
        "in" => {
            let (list, song) = key.split_once(' ')?;
            (is_id(list) && !song.is_empty(), saved(song))
        }
        "heard" => (
            !key.is_empty(),
            matches!(fields, [_, name, _] if same_as(name) == *key),
        ),
        // A clearing cannot be taken back.
        "forget" => (*key == "heard" && plus, fields.is_empty()),
        "loud" => (
            is_address(key),
            matches!(fields, [lufs, seconds] if is_lufs(lufs) && number(seconds, 5).is_some()),
        ),
        _ => return None,
    };
    let good = is_id(device) && good_key && if plus { good_fields } else { fields.is_empty() };
    good.then(|| Entry {
        time,
        device: (*device).into(),
        line: line.into(),
        plus,
        kind: (*kind).into(),
        key: (*key).into(),
    })
}

fn id(kind: &str, key: &str) -> String {
    format!("{kind}\t{key}")
}

fn join(entries: impl Iterator<Item = Entry>) -> Vec<String> {
    let mut all: BTreeMap<String, Entry> = BTreeMap::new();
    for entry in entries {
        let id = id(&entry.kind, &entry.key);
        if all.get(&id).is_none_or(|known| entry > *known) {
            all.insert(id, entry);
        }
    }
    if let Some(time) = all.get("forget\theard").map(|e| e.time) {
        all.retain(|_, e| e.kind != "heard" || e.time > time);
    }
    for (kind, most) in KEPT {
        // What was taken out stays known, or an old copy would bring it back.
        let mut kept: Vec<_> = all.values().filter(|e| e.kind == kind && e.plus).collect();
        if kept.len() > most {
            kept.sort();
            let least = kept[kept.len() - most].clone();
            all.retain(|_, e| e.kind != kind || !e.plus || *e >= least);
        }
    }
    all.into_values().map(|e| e.line).collect()
}

/// The joined lines of all the files, in any order of them; `now` is the time of the server.
pub fn merge(files: &[String], now: u64) -> Vec<String> {
    let lines = files.iter().flat_map(|file| {
        let mut lines = file.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
        let head: Vec<_> = lines.next().unwrap_or_default().split('\t').collect();
        let ours = matches!(head[..], ["radiolet-sync", "1", device, _] if is_id(device));
        lines.filter(move |_| ours)
    });
    join(lines.filter_map(|line| parse_line(line, now)))
}

/// A whole file of this device.
pub fn file_of(device: &str, lines: &[String]) -> String {
    format!(
        "radiolet-sync\t1\t{device}\tWindows\n{}\n",
        lines.join("\n")
    )
}

fn plain(text: &str) -> String {
    text.replace(char::is_control, " ")
}

/// The songs by what makes them the same, in their order.
fn by_song(songs: &[Heard]) -> Vec<(String, &Heard)> {
    let mut all: Vec<(String, &Heard)> = Vec::new();
    let mut place = HashMap::new();
    for song in songs {
        let key = same_as(&plain(&song.song));
        if key.is_empty() {
            continue;
        }
        let at = *place.entry(key.clone()).or_insert(all.len());
        if at < all.len() {
            all[at].1 = song;
        } else {
            all.push((key, song));
        }
    }
    all
}

struct Book<'a> {
    known: HashMap<String, Entry>,
    by: &'a Writer<'a>,
}

impl Book<'_> {
    fn get(&self, kind: &str, key: &str) -> Option<&Entry> {
        self.known.get(&id(kind, key))
    }

    fn has(&self, kind: &str, key: &str) -> bool {
        self.get(kind, key).is_some_and(|e| e.plus)
    }

    fn put(&mut self, sign: &str, kind: &str, key: &str, fields: &[&str], time: u64) {
        let time = self.get(kind, key).map_or(time, |e| time.max(e.time + 1));
        let mut line = format!("{time}\t{}\t{sign}\t{kind}\t{key}", self.by.device);
        for field in fields {
            line += "\t";
            line += &plain(field);
        }
        if let Some(entry) = parse_line(&line, self.by.now) {
            self.known.insert(id(kind, key), entry);
        }
    }

    fn songs(&mut self, kind: &str, prefix: &str, mine: &[Heard], before: &[Heard]) {
        let (mine, before) = (by_song(mine), by_song(before));
        let now = self.by.now;
        for (key, song) in &mine {
            let full = format!("{prefix}{key}");
            if !before.iter().any(|b| b.0 == *key) && !self.has(kind, &full) {
                let when = (self.by.ms)(&song.when).unwrap_or(now).min(now).to_string();
                let fields = [&*when, &song.station, &song.song, &song.facts];
                self.put("+", kind, &full, &fields, now);
            }
        }
        for (key, _) in &before {
            let full = format!("{prefix}{key}");
            if !mine.iter().any(|m| m.0 == *key) && self.has(kind, &full) {
                self.put("-", kind, &full, &[], now);
            }
        }
    }
}

/// The lines with what changed between `seen` and `local`.
pub fn changes(lines: &[String], local: &Local, seen: &Local, by: &Writer) -> Vec<String> {
    let now = by.now;
    let known = lines.iter().filter_map(|l| parse_line(l, now));
    let known = known.map(|e| (id(&e.kind, &e.key), e)).collect();
    let mut book = Book { known, by };
    book.songs("fav", "", &local.favorites, &seen.favorites);

    for list in &local.lists {
        let old = seen.lists.iter().find(|l| l.id == list.id);
        if !book.has("list", &list.id) || old.is_some_and(|o| o.name != list.name) {
            book.put("+", "list", &list.id, &[&list.name], now);
        }
        let before = old.map_or(&[][..], |o| &o.songs);
        book.songs("in", &format!("{} ", list.id), &list.songs, before);
    }
    for list in &seen.lists {
        if !local.lists.iter().any(|l| l.id == list.id) && book.has("list", &list.id) {
            book.put("-", "list", &list.id, &[], now);
        }
    }

    if let Some(history) = &local.history {
        let old: HashMap<_, _> = by_song(seen.history.as_deref().unwrap_or_default())
            .into_iter()
            .collect();
        let mut least = book.get("forget", "heard").map_or(0, |e| e.time + 1);
        for (key, song) in by_song(history) {
            let line = book.get("heard", &key).map(|e| (e.time, e.plus));
            let fields = [&*song.station, &song.song, &song.facts];
            match (old.get(&key).filter(|was| was.when == song.when), line) {
                (None, _) => {
                    // The minute alone would put a song heard just now before a clearing of the
                    // same minute.
                    let at = (by.ms)(&song.when).unwrap_or(now);
                    let just_now = now < at + 120_000;
                    let time = if just_now { now } else { at }.max(least);
                    if line.is_none_or(|(known, plus)| !plus || known < time) {
                        book.put("+", "heard", &key, &fields, time);
                    }
                    least = time + 1;
                }
                (Some(was), Some((time, true))) if plain(&was.facts) != plain(&song.facts) => {
                    book.put("+", "heard", &key, &fields, time + 1);
                }
                _ => {}
            }
        }
    }

    // With as many as stay, one more would push out another, which its device would then bring again.
    let measured = book.known.values().filter(|e| e.kind == "loud" && e.plus);
    let mut room = KEPT[1].1.saturating_sub(measured.count());
    for (url, level) in local.loudness.iter().filter(|(_, l)| l.seconds > 0) {
        // Only a longer measurement: two devices would take turns with their own forever.
        let line = book.get("loud", url).filter(|e| e.plus);
        let known = line.and_then(|e| e.fields()[1].parse::<u32>().ok());
        if known.is_none() {
            if room == 0 {
                continue;
            }
            room -= 1;
        }
        if known.is_none_or(|known| level.seconds > known) {
            let (lufs, seconds) = (format!("{:.1}", level.lufs), level.seconds.to_string());
            book.put("+", "loud", url, &[&lufs, &seconds], now);
        }
    }
    join(book.known.into_values())
}

fn kind_of(line: &str) -> &str {
    line.split('\t').nth(3).unwrap_or_default()
}

/// The lines after the history was cleared here: nothing heard up to now comes back, whatever its
/// clock said.
pub fn cleared(lines: &[String], device: &str, now: u64) -> Vec<String> {
    let history = lines
        .iter()
        .filter(|l| matches!(kind_of(l), "heard" | "forget"));
    let times = history.filter_map(|l| l.split('\t').next()?.parse::<u64>().ok());
    let time = times.map(|t| t + 1).fold(now, u64::max);
    let forget = format!("{time}\t{device}\t+\tforget\theard");
    let all = lines.iter().chain([&forget]);
    join(all.filter_map(|l| parse_line(l, now)))
}

/// What another device must not get from one that does not sync its history.
pub fn without_history(lines: &mut Vec<String>) {
    lines.retain(|l| kind_of(l) != "heard");
}

/// The lists of this device after the lines; `text` writes a time as its lists keep it.
pub fn apply(lines: &[String], local: &Local, text: fn(u64) -> String) -> Local {
    let mut all: Vec<_> = lines
        .iter()
        .filter_map(|l| parse_line(l, u64::MAX - DAY))
        .filter(|e| e.plus)
        .collect();
    // Of the same kind only the time and the key count.
    all.sort_by(|a, b| (a.time, &a.key).cmp(&(b.time, &b.key)));
    let of = |kind: &'static str| all.iter().filter(move |e| e.kind == kind);
    let songs = |entries: &mut dyn Iterator<Item = &Entry>| -> Vec<Heard> {
        let mut songs: Vec<_> = entries
            .map(|e| {
                let f = e.fields();
                let time: u64 = f[0].parse().unwrap_or_default();
                (time, &e.key, heard(text(time), &f[1..]))
            })
            .collect();
        songs.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
        songs.into_iter().map(|s| s.2).collect()
    };
    let mut lists: Vec<_> = of("list")
        .map(|e| List {
            id: e.key.clone(),
            name: e.fields()[0].into(),
            songs: songs(&mut of("in").filter(|s| s.key.starts_with(&e.key))),
        })
        .collect();
    let place = |l: &List| local.lists.iter().position(|o| o.id == l.id);
    // The sort keeps the order of those that are new here.
    lists.sort_by_key(|l| place(l).unwrap_or(usize::MAX));
    let mut loudness = local.loudness.clone();
    for entry in of("loud") {
        let f = entry.fields();
        let (Ok(lufs), Ok(seconds)) = (f[0].parse(), f[1].parse()) else {
            continue;
        };
        let level = Level {
            lufs,
            seconds,
            trim: 0,
        };
        match loudness.iter_mut().find(|l| l.0 == entry.key) {
            Some((_, old)) if old.seconds >= seconds => {}
            Some((_, old)) => {
                *old = Level {
                    trim: old.trim,
                    ..level
                }
            }
            None => loudness.push((entry.key.clone(), level)),
        }
    }
    let history = of("heard").map(|e| heard(text(e.time), &e.fields()));
    Local {
        favorites: songs(&mut of("fav")),
        lists,
        history: local.history.is_some().then(|| history.collect()),
        loudness,
    }
}

fn heard(when: String, fields: &[&str]) -> Heard {
    Heard {
        when,
        station: fields[0].into(),
        song: fields[1].into(),
        facts: fields[2].into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::{from_ms, parse_when, shown, to_ms};

    const DEVICE: &str = "aaaaaaaaaaaaaaaa";

    fn cases(text: &str) -> Vec<String> {
        let text = format!("\n{}", text.replace("\r\n", "\n"));
        text.split("\n= ").skip(1).map(Into::into).collect()
    }

    fn part(case: &str, mark: &str) -> Vec<String> {
        let lines = case.split('\n').skip(1);
        lines
            .filter_map(|l| l.strip_prefix(mark).map(Into::into))
            .collect()
    }

    #[test]
    fn devices_join_as_the_shared_cases_say() {
        let all = cases(include_str!("../../testdata/sync-merge.txt"));
        for case in &all {
            let mut files: Vec<String> = Vec::new();
            for line in part(case, "< ") {
                if line.starts_with("radiolet-sync") || files.is_empty() {
                    files.push(line);
                } else {
                    let file = files.last_mut().unwrap();
                    *file += "\n";
                    *file += &line;
                }
            }
            let now = part(case, "! ")[0].parse().unwrap();
            let wanted = part(case, "> ");
            assert_eq!(merge(&files, now), wanted, "{case}");
            files.push(file_of(DEVICE, &merge(&files, now)));
            files.reverse();
            assert_eq!(merge(&files, now), wanted, "{case}");
        }
        assert_eq!(all.len(), 14);
    }

    #[test]
    fn the_last_200_songs_stay() {
        let line = |i: u64| format!("{i}\t{DEVICE}\t+\theard\ts{i}\tEksen\tS{i}\t");
        let gone = format!("1\t{DEVICE}\t-\theard\tx");
        let file = |lines: Vec<String>| file_of(DEVICE, &lines);
        let files = [
            file((150..300).map(line).chain([gone.clone()]).collect()),
            file((0..200).map(line).collect()),
        ];
        let all = merge(&files, 1000);
        assert_eq!(all.len(), 201);
        assert!(all.contains(&gone) && all.contains(&line(100)) && !all.contains(&line(99)));
    }

    /// The lists from the lines of a case.
    fn view(rows: &[String]) -> Local {
        let mut all = Local {
            history: Some(Vec::new()),
            ..Default::default()
        };
        for row in rows {
            let f: Vec<_> = row.split('\t').collect();
            let song = || heard(f[1].into(), &f[2..]);
            match f[0] {
                "fav" => all.favorites.push(song()),
                "list" => all.lists.push(List {
                    id: f[1].into(),
                    name: f[2].into(),
                    songs: Vec::new(),
                }),
                "in" => all.lists.last_mut().unwrap().songs.push(song()),
                "heard" => all.history.as_mut().unwrap().push(song()),
                "nohistory" => all.history = None,
                "loud" => all.loudness.push((
                    f[1].into(),
                    Level {
                        lufs: f[2].parse().unwrap(),
                        seconds: f[3].parse().unwrap(),
                        trim: 3,
                    },
                )),
                _ => {}
            }
        }
        all
    }

    #[test]
    fn one_device_changes_and_shows_what_the_shared_cases_say() {
        let all = cases(include_str!("../../testdata/sync-device.txt"));
        for case in &all {
            let now = part(case, "! ")[0].parse().unwrap();
            let (known, mine) = (part(case, "l "), part(case, "m "));
            let ms = |when: &str| to_ms(&parse_when(when)?);
            let by = Writer {
                device: DEVICE,
                now,
                ms,
            };
            let known = if mine.iter().any(|m| m == "clear") {
                cleared(&known, DEVICE, now)
            } else {
                known
            };
            let (local, seen) = (view(&mine), view(&part(case, "s ")));
            let lines = changes(&known, &local, &seen, &by);
            assert_eq!(lines, part(case, "> "), "{case}");
            let after = apply(&lines, &local, |ms| shown(&from_ms(ms)));
            assert_eq!(after, view(&part(case, "a ")), "{case}");
            // Seen as shown, it has nothing more to say.
            assert_eq!(changes(&lines, &after, &after, &by), lines, "{case}");
        }
        assert_eq!(all.len(), 15);
    }
}
