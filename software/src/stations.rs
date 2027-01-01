//! Station list and settings, kept as plain text in %APPDATA%\radiolet.
use std::{collections::HashMap, fs, io, io::Write, path::PathBuf};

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

pub fn list_path() -> PathBuf {
    dir().join("stations.txt")
}

pub fn is_stream_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

pub fn parse(text: &str) -> Vec<Station> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(parse_line)
        .collect()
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
    match fs::read(list_path()) {
        Ok(b) => Ok(parse(&String::from_utf8_lossy(&b))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(dir())?;
            fs::write(list_path(), DEFAULTS)?;
            Ok(parse(DEFAULTS))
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

/// Appends only, so hand-made edits and comments in the file survive.
pub fn add(s: &Station) -> io::Result<()> {
    load()?;
    let text = fs::read(list_path())?;
    let Some(more) = appended(&String::from_utf8_lossy(&text), s) else {
        return Ok(());
    };
    fs::OpenOptions::new()
        .append(true)
        .open(list_path())?
        .write_all(more.as_bytes())
}

#[derive(Clone, Copy)]
pub enum Change<'a> {
    Replace(&'a Station),
    Remove,
    Up,
    Down,
}

/// Touches only the lines involved, so comments and hand-made edits survive.
pub fn edit_text(text: &str, station: &Station, change: Change) -> Option<String> {
    let body = text.trim_start_matches('\u{feff}');
    let mut lines: Vec<String> = body.split_inclusive('\n').map(Into::into).collect();
    if let Some(last) = lines.last_mut().filter(|l| !l.ends_with('\n')) {
        last.push('\n');
    }
    let at = lines
        .iter()
        .position(|l| parse_line(l).as_ref() == Some(station))?;
    let is_station = |l: &String| parse_line(l).is_some();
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
        Change::Up => lines[..at].iter().rposition(is_station),
        Change::Down => lines[at + 1..]
            .iter()
            .position(is_station)
            .map(|i| at + 1 + i),
    };
    if let Some(other) = other {
        lines.swap(at, other);
    }
    Some(text[..text.len() - body.len()].to_owned() + &lines.concat())
}

pub fn edit(station: &Station, change: Change) -> io::Result<()> {
    // Rewriting a file in another encoding would garble the names in it.
    let text = String::from_utf8(fs::read(list_path())?)
        .map_err(|_| io::Error::other("dosya UTF-8 değil"))?;
    let new = edit_text(&text, station, change)
        .ok_or_else(|| io::Error::other("liste dışarıda değişmiş"))?;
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
        let swapped = "\u{feff}# baş\r\nB | http://b\n# orta\r\nA | http://a\r\n";
        assert_eq!(edit(&b, Change::Up), swapped);
        assert_eq!(edit(&a, Change::Down), swapped);
        assert_eq!(edit(&a, Change::Up), format!("{text}\n"));
        assert_eq!(
            edit(&a, Change::Remove),
            "\u{feff}# baş\r\n# orta\r\nB | http://b\n"
        );
        assert_eq!(
            edit(&a, Change::Replace(&s("C", "https://c"))),
            "\u{feff}# baş\r\nC | https://c\r\n# orta\r\nB | http://b\n"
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
            let (verb, url) = (words.next().unwrap(), words.next().unwrap());
            let new = Station {
                name: words.next().unwrap_or_default().into(),
                url: url.into(),
            };
            let old = parse(&text).into_iter().find(|s| s.url == url);
            let edit = |change| edit_text(&text, old.as_ref().unwrap(), change).unwrap();
            let got = match verb {
                "add" => text.clone() + &appended(&text, &new).unwrap(),
                "remove" => edit(Change::Remove),
                "rename" => edit(Change::Replace(&new)),
                "up" => edit(Change::Up),
                "down" => edit(Change::Down),
                other => panic!("{other}"),
            };
            assert_eq!(got, wanted, "{case}");
        }
        assert_eq!(cases.len(), 7);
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
