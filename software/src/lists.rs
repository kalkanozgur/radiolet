//! Lists of songs beside the favorites, in `lists.txt`; docs/data-format.md, §2.
use crate::{
    ask, error_box,
    history::{self, Heard, same_as},
    lang, settings, stations,
};
use std::{collections::HashSet, fs, io, path::PathBuf};
use windows::{
    Win32::Foundation::{HWND, POINT},
    core::GUID,
};

/// How many can be made; more that came from elsewhere are kept and shown.
const MOST: usize = 12;
/// A menu marks its entries in the bits of a number.
const SHOWN: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct List {
    pub id: String,
    pub name: String,
    /// The newest at the end.
    pub songs: Vec<Heard>,
}

/// Lists without a proper id or name are left out with their songs.
fn parse(text: &str) -> Vec<List> {
    let mut all: Vec<List> = Vec::new();
    let mut now = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let mut parts = line.split('\t');
        if parts.next() == Some("@list") {
            let id = parts.next().unwrap_or_default();
            let name = stations::group_name(parts.next().unwrap_or_default());
            let hex = |c: u8| matches!(c, b'0'..=b'9' | b'a'..=b'f');
            now = name
                .filter(|_| id.len() == 16 && id.bytes().all(hex))
                .map(|name| {
                    all.iter().position(|l| l.id == id).unwrap_or_else(|| {
                        all.push(List {
                            id: id.into(),
                            name,
                            songs: Vec::new(),
                        });
                        all.len() - 1
                    })
                });
        } else if let Some(now) = now {
            for song in history::parse(line) {
                put(&mut all[now], song);
            }
        }
    }
    all
}

fn written(all: &[List]) -> String {
    let list = |l: &List| {
        let songs = history::written(&l.songs);
        format!("@list\t{}\t{}\n{songs}", l.id, l.name)
    };
    all.iter().map(list).collect()
}

fn put(list: &mut List, song: Heard) {
    if !holds(list, &song.song) {
        list.songs.push(song);
    }
}

fn holds(list: &List, song: &str) -> bool {
    let key = same_as(song);
    list.songs.iter().any(|h| same_as(&h.song) == key)
}

fn take(list: &mut List, song: &str) {
    let key = same_as(song);
    list.songs.retain(|h| same_as(&h.song) != key);
}

fn add(all: &mut Vec<List>, id: &str, name: &str) {
    if let Some(name) = stations::group_name(name).filter(|_| all.len() < MOST) {
        all.push(List {
            id: id.into(),
            name,
            songs: Vec::new(),
        });
    }
}

fn rename(list: &mut List, name: &str) {
    list.name = stations::group_name(name).unwrap_or(std::mem::take(&mut list.name));
}

fn path() -> PathBuf {
    stations::dir().join("lists.txt")
}

fn read() -> io::Result<Vec<List>> {
    match fs::read_to_string(path()) {
        Ok(text) => Ok(parse(&text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

pub fn load() -> Vec<List> {
    read().unwrap_or_default()
}

/// Writes the lists anew and says whether that worked; a file that cannot be read is left alone.
fn change(what: impl FnOnce(&mut Vec<List>)) -> bool {
    let write = || -> io::Result<()> {
        let mut all = read()?;
        what(&mut all);
        // Written beside it first, so a crash cannot leave half a file.
        let temp = stations::dir().join("lists.tmp");
        fs::write(&temp, written(&all))?;
        fs::rename(temp, path())
    };
    let done = write();
    if let Err(e) = &done {
        error_box(&lang::with(lang::FAILED, &e.to_string()));
    }
    done.is_ok()
}

fn change_one(id: &str, what: impl FnOnce(&mut List)) {
    change(|all| {
        if let Some(list) = all.iter_mut().find(|l| l.id == id) {
            what(list);
        }
    });
}

/// Asks for a name and makes a list of it, with the song in it if there is one.
fn open_new(back: fn(), song: Option<Heard>, then: impl FnOnce(&str) + 'static) {
    ask::open(lang::LIST_NAME, "", back, move |name| {
        let Ok(id) = GUID::new().map(|g| g.to_u128()) else {
            return;
        };
        let id = format!("{:016x}", (id >> 64) as u64 ^ id as u64);
        let done = change(|all| {
            add(all, &id, name);
            if let Some((list, song)) = all.iter_mut().find(|l| l.id == id).zip(song) {
                put(list, song);
            }
        });
        if done {
            then(&id);
        }
    });
}

/// The entry that makes a new list, or why there can be none.
fn new_entry(all: &[List]) -> &'static str {
    lang::t(if all.len() < MOST {
        lang::NEW_LIST
    } else {
        lang::MOST_LISTS
    })
}

/// The lists, those with the song marked: picking one adds it, or takes it out.
pub fn offer(hwnd: HWND, at: POINT, back: fn(), song: Heard) {
    let all = load();
    let shown = &all[..all.len().min(SHOWN)];
    let mut names: Vec<_> = shown.iter().map(|l| l.name.as_str()).collect();
    names.push(new_entry(&all));
    let bit = |(i, l)| (holds(l, &song.song) as usize) << i;
    let marks = shown.iter().enumerate().map(bit).sum();
    match settings::menu(hwnd, at, &names, settings::Marks::Any(marks, usize::MAX)) {
        Some(i) if i < shown.len() => change_one(&shown[i].id, |list| {
            if holds(list, &song.song) {
                take(list, &song.song);
            } else {
                put(list, song);
            }
        }),
        Some(_) if all.len() < MOST => open_new(back, Some(song), |_| {}),
        _ => {}
    }
}

/// The favorites and the lists to pick from, and what can be done with the one shown; `show` gets
/// the id, which is empty for the favorites.
pub fn pick(hwnd: HWND, at: POINT, now: &str, back: fn(), show: fn(&str)) {
    let all = load();
    let shown = &all[..all.len().min(SHOWN)];
    let mut names = vec![lang::t(lang::FAVORITES)];
    names.extend(shown.iter().map(|l| l.name.as_str()));
    names.push(new_entry(&all));
    let current = shown.iter().position(|l| l.id == now);
    if current.is_some() {
        names.extend([lang::RENAME_LIST, lang::DELETE_LIST].map(lang::t));
    }
    let marks = settings::Marks::One(current.map_or(0, |i| i + 1));
    let Some(picked) = settings::menu(hwnd, at, &names, marks) else {
        return;
    };
    let count = shown.len();
    if picked == 0 {
        show("");
    } else if picked <= count {
        show(&shown[picked - 1].id);
    } else if picked == count + 1 {
        if all.len() < MOST {
            open_new(back, None, show);
        }
    } else if let Some(list) = current.map(|i| &shown[i]) {
        let id = list.id.clone();
        if picked == count + 2 {
            ask::open(lang::LIST_NAME, &list.name, back, move |name| {
                change_one(&id, |list| rename(list, name));
            });
            return;
        }
        // Its songs may be nowhere else.
        let sure = lang::with(lang::SURE_DELETE, &list.name);
        let none = settings::Marks::None;
        if (list.songs.is_empty() || settings::menu(hwnd, at, &[&sure], none).is_some())
            && change(|all| all.retain(|l| l.id != id))
        {
            show("");
        }
    }
}

/// The songs of all lists.
pub fn songs() -> io::Result<HashSet<String>> {
    let all = read()?.into_iter().flat_map(|l| l.songs);
    Ok(all.map(|h| h.song).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same file tests the Android and the web app.
    #[test]
    fn lists_change_as_the_shared_cases_say() {
        let cases = include_str!("../../testdata/song-lists.txt").replace("\r\n", "\n");
        let cases: Vec<_> = cases.split("\n= ").skip(1).collect();
        for case in &cases {
            let part = |mark| -> String {
                let lines = case.lines().skip(1).filter_map(|l| l.strip_prefix(mark));
                lines.map(|l| format!("{l}\n")).collect()
            };
            let (text, wanted, order) = (part("< "), part("> "), part("! "));
            let order: Vec<_> = order.trim_end_matches('\n').splitn(3, '\t').collect();
            let rest = order.get(2).copied().unwrap_or_default();
            let mut all = parse(&text);
            let at = all
                .iter()
                .position(|l| Some(&l.id.as_str()) == order.get(1));
            match order[0] {
                "read" => {}
                "new" => add(&mut all, order[1], rest),
                "rename" => rename(&mut all[at.unwrap()], rest),
                "delete" => drop(all.remove(at.unwrap())),
                "put" => put(&mut all[at.unwrap()], history::parse(rest).remove(0)),
                "take" => take(&mut all[at.unwrap()], rest),
                other => panic!("{other}"),
            }
            assert_eq!(written(&all), wanted, "{case}");
        }
        assert_eq!(cases.len(), 14);
    }
}
