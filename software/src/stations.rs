//! Station list and settings, kept as plain text in %APPDATA%\radiolet.
use std::{collections::HashMap, fs, io, io::Write, path::Path, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Station {
    pub name: String,
    pub url: String,
}

pub const DEFAULTS: &str = "\
# Her satır: İsim | yayın adresi
Radio Paradise Rock | https://stream.radioparadise.com/rock-192
ROCK FM | https://rockfm.rockfm.com.tr:9450/stream
Rock Antenne Classic | https://stream.rockantenne.de/classic-perlen/stream/mp3
SomaFM Left Coast 70s | https://ice2.somafm.com/seventies-128-mp3
SomaFM Underground 80s | https://ice6.somafm.com/u80s-128-mp3
Radyo Eksen | https://dygedge.radyotvonline.net/radyoeksen/playlist.m3u8
Türk Rock FM | https://yayin5.radyohizmeti.com/8090/stream;
Radyo Sputnik | https://icecast-rian.cdnvideo.ru/voicestm
CGTN Türk Radyo | https://criturk.radyotvonline.net/
";

pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("radiolet")
}

/// Written beside it first, so a crash cannot leave half a file.
pub fn replace(path: &Path, text: &str) -> io::Result<()> {
    let temp = path.with_extension("tmp");
    fs::write(&temp, text)?;
    fs::rename(temp, path)
}

pub fn list_path() -> PathBuf {
    dir().join("stations.txt")
}

pub fn is_stream_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// The stations as they are shown: the main list, then group after group.
pub fn parse(text: &str) -> Vec<Station> {
    let groups = grouped(text).into_iter();
    groups.flat_map(|group| group.stations).collect()
}

/// A part of the list under a line like `# @group: Night`; the main list has no name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub name: String,
    pub stations: Vec<Station>,
}

/// The main list first, then the groups in the order of the file; those of one name are one.
/// The same rules as on Android; docs/data-format.md.
pub fn grouped(text: &str) -> Vec<Group> {
    let mut groups = vec![Group::default()];
    let mut now = 0;
    for line in text.trim_start_matches('\u{feff}').lines() {
        if let Some(name) = group_line(line) {
            let known = groups.iter().position(|g| key(&g.name) == key(&name));
            now = known.unwrap_or(groups.len());
            if known.is_none() {
                let stations = Vec::new();
                groups.push(Group { name, stations });
            }
        } else if let Some(station) = parse_line(line) {
            groups[now].stations.push(station);
        }
    }
    groups
}

/// The name on a group's line; without a name it is a comment like any other.
fn group_line(line: &str) -> Option<String> {
    let mark = line.trim_start().strip_prefix('#')?.trim_start();
    group_name(mark.strip_prefix("@group:")?)
}

/// A name as the file will store it; none when nothing is left of it.
pub fn group_name(typed: &str) -> Option<String> {
    let clean = typed.replace(char::is_control, " ");
    let short: String = clean.trim().chars().take(40).collect();
    Some(short.trim_end().to_owned()).filter(|name| !name.is_empty())
}

/// Names that differ in capitals or spaces only are the same group.
pub fn key(name: &str) -> String {
    let name = name.replace('İ', "i");
    let words: Vec<_> = name.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

fn parse_line(line: &str) -> Option<Station> {
    if line.trim_start().starts_with('#') {
        return None;
    }
    let (name, url) = line.split_once('|')?;
    let (name, url) = (name.trim(), url.trim());
    (!name.is_empty() && is_stream_url(url)).then(|| Station {
        name: name.into(),
        url: url.into(),
    })
}

impl Station {
    /// Typed text, cleaned the way the file will store it; none when it would not load again.
    pub fn from_input(name: &str, url: &str) -> Option<Self> {
        let (name, url) = (name.into(), url.trim().into());
        let typed = Self { name, url };
        let one_word = !typed
            .url
            .contains(|c: char| c.is_whitespace() || c.is_control());
        parse_line(&to_line(&typed)).filter(|_| one_word)
    }
}

/// One line of the file; the name comes from the web, so it must not break the format.
pub fn to_line(s: &Station) -> String {
    let clean = s.name.replace(|c: char| c.is_control() || c == '|', " ");
    format!(
        "{} | {}\n",
        clean.trim().trim_start_matches('#').trim(),
        s.url
    )
}

pub fn load() -> io::Result<Vec<Station>> {
    Ok(load_groups()?
        .into_iter()
        .flat_map(|g| g.stations)
        .collect())
}

pub fn load_groups() -> io::Result<Vec<Group>> {
    match fs::read(list_path()) {
        Ok(b) => Ok(grouped(&String::from_utf8_lossy(&b))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(dir())?;
            fs::write(list_path(), DEFAULTS)?;
            Ok(grouped(DEFAULTS))
        }
        Err(e) => Err(e),
    }
}

/// What the search knew about a station. It lives in a file of its own, so the list file keeps
/// its format for hand editing and for the other platforms.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// Two capital letters, or empty.
    pub country: String,
    /// Lower case, at most five of them.
    pub tags: Vec<String>,
}

impl Info {
    /// Both come from the network, so only what has the expected shape is kept.
    pub fn new(country: &str, tags: &str) -> Self {
        let code = country.len() == 2 && country.bytes().all(|b| b.is_ascii_alphabetic());
        let tags = tags
            .split(',')
            .map(|t| t.replace(char::is_control, " ").trim().to_lowercase())
            .filter(|t| !t.is_empty() && t.chars().count() <= 32)
            .take(5)
            .collect();
        Self {
            country: if code {
                country.to_ascii_uppercase()
            } else {
                String::new()
            },
            tags,
        }
    }
}

/// One station a line: address, country and tags, with tabs between.
fn parse_info(text: &str) -> HashMap<String, Info> {
    let line = |line: &str| {
        let mut parts = line.split('\t');
        let url = parts.next().filter(|u| is_stream_url(u))?;
        let info = Info::new(parts.next()?, parts.next().unwrap_or_default());
        Some((url.to_owned(), info))
    };
    text.lines().filter_map(line).collect()
}

/// Country and genres of the stations in `DEFAULTS`, in the same order; the directory knows other
/// addresses.
const DEFAULT_INFO: [(&str, &str); 9] = [
    ("US", "rock,classic rock"),
    ("TR", "rock,classic rock"),
    ("DE", "classic rock,rock"),
    ("US", "classic rock,70s"),
    ("US", "new wave,80s"),
    ("TR", "alternative,rock"),
    ("TR", "turkish rock,rock"),
    // News: no genre, so talk does not enter the suggestions.
    ("TR", ""),
    ("TR", ""),
];

pub fn load_info() -> HashMap<String, Info> {
    let mut known: HashMap<_, _> = parse(DEFAULTS)
        .into_iter()
        .zip(DEFAULT_INFO)
        .map(|(s, (country, tags))| (s.url, Info::new(country, tags)))
        .collect();
    let text = fs::read_to_string(dir().join("info.txt")).unwrap_or_default();
    known.extend(parse_info(&text));
    known
}

pub fn save_info(info: &HashMap<String, Info>) {
    let text: String = info
        .iter()
        .map(|(url, i)| format!("{url}\t{}\t{}\n", i.country, i.tags.join(",")))
        .collect();
    // Without it a station only shows its first letter, so a failed write is ignored.
    let _ = fs::write(dir().join("info.txt"), text);
}

fn unwanted_path() -> PathBuf {
    dir().join("unwanted.txt")
}

/// The stations never to be suggested again, written as in the list.
pub fn load_unwanted() -> Vec<Station> {
    parse(&fs::read_to_string(unwanted_path()).unwrap_or_default())
}

pub fn save_unwanted(all: &[Station]) {
    // Without it one of them may be suggested again, so a failed write is ignored.
    let _ = fs::write(unwanted_path(), all.iter().map(to_line).collect::<String>());
}

/// What to append to the list's text for a new station; none when its address is there already.
pub fn appended(text: &str, s: &Station) -> Option<String> {
    if parse(text).iter().any(|x| x.url == s.url) {
        return None;
    }
    let line = to_line(s);
    Some(if text.is_empty() || text.ends_with('\n') {
        line
    } else {
        format!("\n{line}")
    })
}

/// All parts of a group go before the first part of the one above it; one down is the next one
/// up. The main list stays first.
#[allow(dead_code)] // For the web page; the Windows app has no such item.
pub fn moved_group(text: &str, group: &str, up: bool) -> Option<String> {
    let (mark, lines) = split(text);
    let owners = keys(&lines);
    let mut order = vec![String::new()];
    for owner in &owners {
        if !order.contains(owner) {
            order.push(owner.clone());
        }
    }
    let index = order.iter().position(|name| *name == key(group))?;
    let later = if up { index } else { index + 1 };
    if index == 0 || later < 2 {
        return None;
    }
    let moving = order.get(later)?;
    let anchor = &order[later - 1];
    let mut result = mark.to_owned();
    let mut inserted = false;
    for (line, owner) in lines.iter().zip(&owners) {
        if !inserted && owner == anchor {
            for (part, name) in lines.iter().zip(&owners) {
                if name == moving {
                    result.push_str(part);
                }
            }
            inserted = true;
        }
        if owner != moving {
            result.push_str(line);
        }
    }
    Some(result)
}

/// Puts a station at the end of a group, a new one if need be; the main list has no name.
pub fn add(s: &Station, group: &str) -> io::Result<()> {
    load()?;
    let text = fs::read(list_path())?;
    let text = String::from_utf8_lossy(&text);
    let Some(more) = appended(&text, s) else {
        return Ok(());
    };
    if !group.is_empty() || grouped(&text).len() > 1 {
        return change(|text| added(text, s, group));
    }
    // Appends only, so even a file in another encoding survives.
    fs::OpenOptions::new()
        .append(true)
        .open(list_path())?
        .write_all(more.as_bytes())
}

#[derive(Clone, Copy)]
pub enum Change<'a> {
    Replace(&'a Station),
    Remove,
    /// Inside its group.
    Up,
    Down,
    /// To the end of another group, a new one if need be; the main list has no name.
    Move(&'a str),
}

/// The lines of the list, each with its end, and the mark of the encoding before them.
fn split(text: &str) -> (&str, Vec<String>) {
    let body = text.trim_start_matches('\u{feff}');
    let mut lines: Vec<String> = body.split_inclusive('\n').map(Into::into).collect();
    let end = if body.contains("\r\n") { "\r\n" } else { "\n" };
    if let Some(last) = lines.last_mut().filter(|l| !l.ends_with('\n')) {
        last.push_str(end);
    }
    (&text[..text.len() - body.len()], lines)
}

/// The group each line belongs to, as `key` has it.
fn keys(lines: &[String]) -> Vec<String> {
    let mut now = String::new();
    let line = |line: &String| {
        if let Some(name) = group_line(line) {
            now = key(&name);
        }
        now.clone()
    };
    lines.iter().map(line).collect()
}

/// Puts a station's line after the last one of a group.
fn insert(lines: &mut Vec<String>, line: String, group: &str) {
    let group = group_name(group).unwrap_or_default();
    let wanted = key(&group);
    let keys = keys(lines);
    let inside = |i: &usize| keys[*i] == wanted;
    let all = 0..lines.len();
    let last = all
        .clone()
        .rev()
        .filter(inside)
        .find(|i| parse_line(&lines[*i]).is_some());
    let named = |i: &usize| group_line(&lines[*i]).is_some();
    let grouped = all.clone().any(|i| named(&i));
    let at = if wanted.is_empty() && !grouped {
        lines.len()
    } else if let Some(last) = last {
        last + 1
    } else if wanted.is_empty() {
        all.clone().find(named).unwrap_or(lines.len())
    } else if let Some(name) = all.clone().filter(inside).find(named) {
        name + 1
    } else {
        let end = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
        lines.push(format!("# @group: {group}{end}"));
        lines.len()
    };
    lines.insert(at, line);
}

/// The list with a new station at the end of a group; none when its address is there already.
pub fn added(text: &str, s: &Station, group: &str) -> Option<String> {
    if parse(text).iter().any(|x| x.url == s.url) {
        return None;
    }
    let (mark, mut lines) = split(text);
    let line = to_line(s);
    let windows = lines.first().is_some_and(|l| l.ends_with("\r\n"));
    let line = if windows {
        line.replace('\n', "\r\n")
    } else {
        line
    };
    insert(&mut lines, line, group);
    Some(mark.to_owned() + &lines.concat())
}

/// Gives a group another name; one that is there already takes its stations in.
pub fn renamed_group(text: &str, old: &str, new: &str) -> Option<String> {
    let new = group_name(new)?;
    let (mark, mut lines) = split(text);
    for line in &mut lines {
        if group_line(line).is_some_and(|name| key(&name) == key(old)) {
            let end = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
            *line = format!("# @group: {new}{end}");
        }
    }
    Some(mark.to_owned() + &lines.concat())
}

/// Takes a group away; its stations go to the end of the main list, or they would end up in the
/// group above.
pub fn without_group(text: &str, group: &str) -> String {
    let (mark, lines) = split(text);
    let group = key(group);
    let (mut left, mut homeless) = (Vec::new(), Vec::new());
    for (line, key) in lines.iter().zip(keys(&lines)) {
        if key != group || group.is_empty() {
            left.push(line.clone());
        } else if parse_line(line).is_some() {
            homeless.push(line.clone());
        } else if group_line(line).is_none() {
            left.push(line.clone());
        }
    }
    for line in homeless {
        insert(&mut left, line, "");
    }
    mark.to_owned() + &left.concat()
}

/// Touches only the lines involved, so comments and hand-made edits survive.
pub fn edit_text(text: &str, station: &Station, change: Change) -> Option<String> {
    let (mark, mut lines) = split(text);
    let at = lines
        .iter()
        .position(|l| parse_line(l).as_ref() == Some(station))?;
    let keys = keys(&lines);
    let beside = |i: &usize| keys[*i] == keys[at] && parse_line(&lines[*i]).is_some();
    let other = match change {
        Change::Replace(new) => {
            let end = if lines[at].ends_with("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            lines[at] = to_line(new).replace('\n', end);
            None
        }
        Change::Remove => {
            lines.remove(at);
            None
        }
        Change::Up => (0..at).rev().find(beside),
        Change::Down => (at + 1..lines.len()).find(beside),
        Change::Move(group) => {
            let line = lines.remove(at);
            insert(&mut lines, line, group);
            None
        }
    };
    if let Some(other) = other {
        lines.swap(at, other);
    }
    Some(mark.to_owned() + &lines.concat())
}

pub fn edit(station: &Station, what: Change) -> io::Result<()> {
    change(|text| edit_text(text, station, what))
}

/// Writes the list anew as `make` has it.
pub fn change(make: impl FnOnce(&str) -> Option<String>) -> io::Result<()> {
    // Rewriting a file in another encoding would garble the names in it.
    let text = String::from_utf8(fs::read(list_path())?)
        .map_err(|_| io::Error::other("dosya UTF-8 değil"))?;
    let new = make(&text).ok_or_else(|| io::Error::other("liste dışarıda değişmiş"))?;
    // Written beside the list first, so a crash cannot leave half a file.
    let temp = dir().join("stations.tmp");
    fs::write(&temp, new)?;
    fs::rename(temp, list_path())
}

/// Last station URL, volume (0-100) and the volume of every station by URL.
pub fn load_state() -> (String, u32, HashMap<String, u32>) {
    let text = fs::read_to_string(dir().join("state.txt")).unwrap_or_default();
    let mut lines = text.lines();
    let volume = lines
        .next()
        .and_then(|v| v.parse().ok())
        .unwrap_or(50)
        .min(100);
    let last = lines.next().unwrap_or_default().into();
    let own = |line: &str| {
        let (volume, url) = line.split_once(' ')?;
        Some((url.to_owned(), volume.parse::<u32>().ok()?.min(100)))
    };
    (last, volume, lines.filter_map(own).collect())
}

pub fn save_state(url: &str, volume: u32, volumes: &HashMap<String, u32>) {
    let mut text = format!("{volume}\n{url}\n");
    for (url, volume) in volumes {
        text += &format!("{volume} {url}\n");
    }
    // Losing the last station or volume is harmless, so a failed write is ignored.
    let _ = fs::write(dir().join("state.txt"), text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_valid_lines() {
        let got = parse(
            "\u{feff}# not | http://x\r\nA | http://a/;\r\nboş\nB | file:///c:/x\n | http://c\n",
        );
        assert_eq!(
            got,
            [Station {
                name: "A".into(),
                url: "http://a/;".into()
            }]
        );
        assert_eq!(parse(DEFAULTS).len(), 9);
    }

    #[test]
    fn edits_only_the_lines_involved() {
        let s = |name: &str, url: &str| Station::from_input(name, url).unwrap();
        let (a, b) = (s("A", "http://a"), s("B", "http://b"));
        let text = "\u{feff}# baş\r\nA | http://a\r\n# orta\r\nB | http://b";
        let edit = |station, change| edit_text(text, station, change).unwrap();
        let swapped = "\u{feff}# baş\r\nB | http://b\r\n# orta\r\nA | http://a\r\n";
        assert_eq!(edit(&b, Change::Up), swapped);
        assert_eq!(edit(&a, Change::Down), swapped);
        assert_eq!(edit(&a, Change::Up), format!("{text}\r\n"));
        assert_eq!(
            edit(&a, Change::Remove),
            "\u{feff}# baş\r\n# orta\r\nB | http://b\r\n"
        );
        assert_eq!(
            edit(&a, Change::Replace(&s("C", "https://c"))),
            "\u{feff}# baş\r\nC | https://c\r\n# orta\r\nB | http://b\r\n"
        );
        assert_eq!(edit_text(text, &s("X", "http://x"), Change::Remove), None);
        assert_eq!(Station::from_input("A", "file:///c:/x"), None);
        assert_eq!(Station::from_input("A", "http://a b"), None);
        assert_eq!(Station::from_input(" # ", "http://a"), None);
    }

    /// The same file tests the Android app.
    #[test]
    fn edits_as_the_shared_cases_say() {
        let cases = include_str!("../../testdata/stations-edit.txt").replace("\r\n", "\n");
        let cases: Vec<_> = cases.split("= ").skip(1).collect();
        for case in &cases {
            let part = |mark| -> String {
                let lines = case.split_inclusive('\n').skip(1);
                lines.filter_map(|l| l.strip_prefix(mark)).collect()
            };
            let (text, wanted, order) = (part("< "), part("> "), part("! "));
            let mut words = order.trim_end().splitn(3, ' ');
            let (verb, url) = (words.next().unwrap(), words.next().unwrap_or_default());
            let new = Station {
                name: words.next().unwrap_or_default().into(),
                url: url.into(),
            };
            let old = parse(&text).into_iter().find(|s| s.url == url);
            let edit = |change| edit_text(&text, old.as_ref().unwrap(), change).unwrap();
            let got = match verb {
                "add" => added(&text, &new, "").unwrap(),
                "put" => {
                    let name = "Yeni".into();
                    let station = Station {
                        name,
                        ..new.clone()
                    };
                    added(&text, &station, &new.name).unwrap_or(text.clone())
                }
                "move" => edit(Change::Move(&new.name)),
                "move-group" => moved_group(&text, &new.name, url == "up").unwrap_or(text.clone()),
                "rename-group" => renamed_group(&text, url, &new.name).unwrap(),
                "delete-group" => without_group(&text, url),
                "groups" => {
                    let names = |g: &Group| {
                        let all: Vec<_> = g.stations.iter().map(|s| s.name.as_str()).collect();
                        format!("{}: {}\n", g.name, all.join(", "))
                    };
                    grouped(&text).iter().map(names).collect()
                }
                "remove" => edit(Change::Remove),
                "rename" => edit(Change::Replace(&new)),
                "up" => edit(Change::Up),
                "down" => edit(Change::Down),
                other => panic!("{other}"),
            };
            assert_eq!(got, wanted, "{case}");
        }
        assert_eq!(cases.len(), 24);
    }

    #[test]
    fn info_keeps_only_what_has_the_right_shape() {
        let got = Info::new("tr", " Pop ,, a\tb ,x,y,z,w");
        assert_eq!(got.country, "TR");
        assert_eq!(got.tags, ["pop", "a b", "x", "y", "z"]);
        assert_eq!(Info::new("T1", "").country, "");
        assert_eq!(Info::new("TUR", "").country, "");
        let read = parse_info("http://a\tTR\tpop,rock\nfile:x\tTR\t\nhttp://b\n");
        assert_eq!(read.len(), 1);
        assert_eq!(read["http://a"], Info::new("TR", "pop,rock"));
    }

    #[test]
    fn a_new_group_ends_its_lines_as_the_file_does() {
        let text = "A | http://a\r\nB | http://b";
        let b = parse(text).remove(1);
        assert_eq!(
            edit_text(text, &b, Change::Move("X")).unwrap(),
            "A | http://a\r\n# @group: X\r\nB | http://b\r\n"
        );
    }

    #[test]
    fn hostile_name_stays_one_line() {
        let s = Station {
            name: "#a|b\nc".into(),
            url: "http://x".into(),
        };
        assert_eq!(
            parse(&to_line(&s)),
            [Station {
                name: "a b c".into(),
                url: "http://x".into()
            }]
        );
    }
}

/// Whether a title only repeats the station's name: no dash, and every word of it is in the name.
pub fn is_name(title: &str, station: &str) -> bool {
    fn words(text: &str) -> Vec<String> {
        let plain: String = text
            .to_lowercase()
            .chars()
            .filter(|&c| c != '\u{307}')
            .map(|c| match c {
                'ç' => 'c',
                'ğ' => 'g',
                'ı' => 'i',
                'ö' => 'o',
                'ş' => 's',
                'ü' => 'u',
                other => other,
            })
            .collect();
        let parts = plain.split(|c: char| !c.is_alphanumeric());
        parts.filter(|w| !w.is_empty()).map(String::from).collect()
    }
    let (title_words, name) = (words(title), words(station));
    !title.contains(" - ")
        && !title_words.is_empty()
        && title_words.iter().all(|w| name.contains(w))
}

#[cfg(test)]
mod name_tests {
    #[test]
    fn a_station_naming_itself_is_not_a_song() {
        use super::is_name;
        assert!(is_name("CGTN TURK", "CGTN Türk Radyo"));
        assert!(is_name("SÜPER FM", "Süper FM"));
        assert!(!is_name("Sanatçı - CGTN Türk", "CGTN Türk Radyo"));
        assert!(!is_name("Nostalgia", "CGTN Türk Radyo"));
        assert!(!is_name("", "CGTN Türk Radyo"));
    }
}
