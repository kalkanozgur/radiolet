//! Plays a station that is not in the list but fits what is liked: the compass on the panel, and
//! with Smart Next every way to the next station.
use crate::{
    App, app, lang,
    lang::Text,
    lock, play, post, settings,
    suggest::{self, Picks, Question},
    taste::{self, Recent},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer},
    core::Result,
};

const GIVE_UP_MS: u32 = 15_000;
/// How long the card says that nothing was found.
const TOLD_MS: u32 = 4_000;
/// Every fifth discovery looks for another genre.
const DETOUR: u32 = 5;
const REMEMBERED: usize = 20;

struct Asked {
    id: u32,
    /// Without a suggestion, the next station of the list.
    or_next: bool,
    url: String,
    /// The station playing was left after a few seconds: not what was wanted.
    skipped: bool,
}

#[derive(Default)]
struct State {
    asked: Option<Asked>,
    last_id: u32,
    /// The stations discovered in this run, the latest first.
    recent: VecDeque<Recent>,
    count: u32,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

static ANSWER: Mutex<Option<(u32, Result<Picks>)>> = Mutex::new(None);

fn timer(ms: u32) {
    let hwnd = app(|a| a.hwnd);
    // SAFETY: a timer on our own window; setting it again restarts it.
    unsafe {
        SetTimer(Some(hwnd), crate::TIMER_DISCOVER, ms, None);
    }
}

/// Says something in the card's last line, or nothing any more.
fn note(text: Option<Text>) {
    app(|a| a.note = text);
    crate::refresh();
}

/// Says something on the card for a moment, unless a suggestion is being looked for.
pub fn tell(text: Text) {
    if STATE.with_borrow(|s| s.asked.is_none()) {
        timer(TOLD_MS);
        note(Some(text));
    }
}

/// The addresses not to put first again.
pub fn heard() -> Vec<String> {
    if !app(|a| a.settings.reduce_repeats) {
        return Vec::new();
    }
    STATE.with_borrow(|s| s.recent.iter().take(3).map(|r| r.url.clone()).collect())
}

pub fn forget() {
    STATE.with_borrow_mut(|s| {
        s.recent.clear();
        s.count = 0;
    });
}

pub fn start(or_next: bool) {
    if STATE.with_borrow(|s| s.asked.is_some()) {
        return;
    }
    let question = Question::now();
    let (hwnd, since) = app(|a| (a.hwnd.0 as isize, a.since));
    let brief = Duration::from_secs(3)..Duration::from_secs(20);
    let id = STATE.with_borrow_mut(|s| {
        s.last_id += 1;
        s.asked = Some(Asked {
            id: s.last_id,
            or_next,
            url: question.url.clone(),
            skipped: since.is_some_and(|t: Instant| brief.contains(&t.elapsed())),
        });
        s.last_id
    });
    timer(GIVE_UP_MS);
    note(Some(lang::SEARCHING));
    thread::spawn(move || {
        let artists = question.settings.artists;
        *lock(&ANSWER) = Some((id, suggest::picks(question)));
        post(hwnd, crate::WM_DISCOVERED, id);
        // Asked after the answer, one a second; the next suggestions use it.
        if artists {
            suggest::learn_artists();
        }
    });
}

/// Another choice was made meanwhile. Called with the app state in use, so it touches only its own.
pub fn cancel(app: &mut App) {
    STATE.with_borrow_mut(|s| s.asked = None);
    app.note = None;
}

/// The answer is here.
pub fn answered(id: u32) {
    let answer = lock(&ANSWER).take_if(|(of, _)| *of == id);
    let waiting = STATE.with_borrow(|s| s.asked.as_ref().is_some_and(|a| a.id == id));
    if let Some((_, answer)) = answer.filter(|_| waiting) {
        finish(answer.ok());
    }
}

/// No answer in time, or what the card said was there long enough.
pub fn timed_out() {
    // SAFETY: stops our own timer.
    unsafe {
        let _ = KillTimer(Some(app(|a| a.hwnd)), crate::TIMER_DISCOVER);
    }
    if STATE.with_borrow(|s| s.asked.is_some()) {
        finish(None);
    } else {
        note(None);
    }
}

fn finish(picks: Option<Picks>) {
    let Some(asked) = STATE.with_borrow_mut(|s| s.asked.take()) else {
        return;
    };
    let failure = match &picks {
        None => lang::NO_CONNECTION,
        Some(p) if p.found.is_empty() => lang::NOTHING_YET,
        Some(_) => lang::NO_OTHER,
    };
    if let Some(picks) = picks {
        let reduce = app(|a| {
            a.info.extend(picks.learned);
            a.settings.reduce_repeats
        });
        let next = STATE.with_borrow_mut(|s| {
            let known: Vec<_> = s.recent.iter().filter(|r| reduce || r.skipped).collect();
            let explore = (s.count + 1).is_multiple_of(DETOUR);
            let next = taste::next(&picks.found, &asked.url, &known, explore)?.clone();
            if let Some(last) = s.recent.front_mut().filter(|r| r.url == asked.url) {
                last.skipped |= asked.skipped;
            }
            s.recent.push_front(Recent {
                url: next.station.url.clone(),
                tags: next.info.tags.clone(),
                skipped: false,
            });
            s.recent.truncate(REMEMBERED);
            s.count += 1;
            Some(next)
        });
        if let Some(next) = next {
            suggest::record_shown(std::slice::from_ref(&next));
            // Its country and genres, for the badge and for the next choice.
            app(|a| a.info.insert(next.station.url.clone(), next.info));
            return play(next.station);
        }
    }
    if asked.or_next && !app(|a| a.stations.is_empty()) {
        return crate::step(settings::CMD_NEXT);
    }
    tell(failure);
}
