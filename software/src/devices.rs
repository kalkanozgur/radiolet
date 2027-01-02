//! Account devices and the controls for one of them.
use crate::{
    account, app, control,
    lang::{self, t},
    panel::{self, px, send, set_text},
    remote::{self, Peer, Playing, Reply},
    settings,
};
use std::{cell::RefCell, collections::VecDeque, net::SocketAddr};
use windows::{
    Win32::{
        Foundation::*,
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};

const BACK: usize = 2;
const LIST: usize = 80;
pub const PLAY: usize = 81;
const AGAIN: usize = 82;
const NAME: usize = 83;
const SONG: usize = 84;
pub const STATE: usize = 85;
use panel::{ID_PERCENT as PERCENT, ID_VOLUME as BAR, SS_NOPREFIX, SS_RIGHT, TBM_GETPOS};
const POLL: usize = 1;
const SEND: usize = 2;

#[derive(Default)]
struct Queue {
    seq: u64,
    poll: Option<u64>,
    sending: Option<&'static str>,
    pending: VecDeque<(&'static str, String)>,
    misses: u32,
}

impl Queue {
    fn push(&mut self, what: &'static str, value: String) {
        if what == "volume" {
            self.pending.retain(|c| c.0 != "volume");
        }
        self.pending.push_back((what, value));
    }
    fn busy(&self, what: &str) -> bool {
        self.sending == Some(what) || self.pending.iter().any(|c| c.0 == what)
    }
    fn next(&mut self, poll: bool) -> Option<(u64, &'static str, String)> {
        if self.sending.is_some() {
            return None;
        }
        let (what, value) = if let Some(c) = self.pending.pop_front() {
            self.sending = Some(c.0);
            // What it would say is old by now, and the next one need not wait for it.
            self.poll = None;
            c
        } else if poll && self.poll.is_none() {
            self.poll = Some(self.seq + 1);
            ("status", String::new())
        } else {
            return None;
        };
        self.seq += 1;
        Some((self.seq, what, value))
    }
    // None for a superseded poll; true only for a command failure.
    fn finish(&mut self, seq: u64, ok: bool) -> Option<bool> {
        let poll = self.poll == Some(seq);
        if poll {
            self.poll = None
        }
        if seq != self.seq || (!poll && self.sending.take().is_none()) {
            return None;
        }
        if ok {
            self.misses = 0
        } else if poll {
            self.misses += 1
        }
        Some(!ok && !poll)
    }
}

fn label(peers: &[Peer], i: usize) -> String {
    let p = &peers[i];
    if peers
        .iter()
        .any(|other| other.id != p.id && other.name == p.name)
    {
        format!("{} · {}", p.name, p.id.get(..4).unwrap_or(&p.id))
    } else {
        p.name.clone()
    }
}

#[derive(Default)]
struct Page {
    peers: Vec<Peer>,
    found: Vec<Option<(SocketAddr, Playing)>>,
    selected: Option<usize>,
    from_settings: bool,
    search: Option<u32>,
    generation: u32,
    queue: Queue,
    editing: bool,
    dragging: bool,
}

thread_local! {static PAGE: RefCell<Page> = RefCell::default();}

impl Page {
    fn now(&self) -> Option<&Playing> {
        self.found.get(self.selected?)?.as_ref().map(|v| &v.1)
    }
    fn enabled(&self) -> bool {
        self.now().is_some() && self.queue.misses < 2
    }
    fn dispatch(&mut self, poll: bool) {
        if let Some(i) = self.selected
            && let Some((at, _)) = &self.found[i]
            && let Some((seq, what, value)) = self.queue.next(poll)
        {
            remote::request(
                self.generation,
                seq,
                *at,
                self.peers[i].clone(),
                what,
                value,
            );
        }
    }
    fn reset(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.queue = Queue::default();
        self.editing = false;
        self.dragging = false;
    }
    fn find(&mut self) {
        self.search = Some(remote::find(self.selected.map(|i| self.peers[i].clone())));
    }
    fn stop_search(&mut self) {
        if self.search.take().is_some() {
            remote::cancel();
        }
    }
    fn receive(&mut self, value: Reply) -> Option<(bool, bool)> {
        let mut error = false;
        let mut rebuild = false;
        match value {
            Reply::Found(id, result) if self.search == Some(id) => {
                let done = result.is_none();
                if let Some((at, peer, now)) = result {
                    let i = self.peers.iter().position(|p| *p == peer)?;
                    if self.selected == Some(i) {
                        if self.enabled() {
                            return None;
                        }
                        rebuild = self.now().is_none_or(|old| old.items != now.items);
                        self.reset();
                        self.stop_search();
                    } else if self.found[i].is_some() {
                        return None;
                    }
                    self.found[i] = Some((at, now));
                }
                if done || self.found.iter().all(Option::is_some) {
                    self.stop_search();
                }
            }
            Reply::Answer(page, seq, now) if page == self.generation => {
                let i = self.selected?;
                error = self.queue.finish(seq, now.is_some())?;
                if let Some(now) = now {
                    if self.search.is_some() && self.found.iter().all(Option::is_some) {
                        self.stop_search();
                    }
                    let old = &mut self.found[i].as_mut()?.1;
                    rebuild = old.items != now.items;
                    *old = now;
                } else if self.queue.misses == 2 {
                    self.editing = false;
                    self.dragging = false;
                    self.find();
                }
                self.dispatch(false);
            }
            _ => return None,
        }
        Some((rebuild, error))
    }
}

fn peers() -> Option<Vec<Peer>> {
    let me = account::device_id()?;
    let mut all = account::peers();
    all.retain(|p| p.id != me);
    all.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    all.dedup_by(|a, b| a.id == b.id);
    all.sort_unstable_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    Some(all)
}

fn visible(hwnd: HWND, on: bool) {
    // SAFETY: only our own child controls.
    unsafe {
        let _ = ShowWindow(hwnd, if on { SW_SHOWNA } else { SW_HIDE });
    }
}

pub fn account_changed() {
    let all = peers().unwrap_or_default();
    let (panel, hwnd) = app(|a| (a.panel, a.devices));
    visible(control(panel, crate::CMD_DEVICES), !all.is_empty());
    // The devices came or went while the page is open.
    // SAFETY: plain query.
    let open = unsafe { IsWindowVisible(hwnd) }.as_bool();
    if open && PAGE.with_borrow(|p| p.peers != all) {
        if all.is_empty() {
            panel::hide(hwnd);
        } else {
            let (from_settings, on) = PAGE.with_borrow(|p| {
                let on = p.selected.map(|i| p.peers[i].id.clone());
                (p.from_settings, on)
            });
            show(from_settings, on.as_deref());
        }
    }
}

fn timers_off(hwnd: HWND) {
    // SAFETY: both timers belong to this flyout.
    unsafe {
        let _ = KillTimer(Some(hwnd), POLL);
        let _ = KillTimer(Some(hwnd), SEND);
    }
}

fn timer(hwnd: HWND, id: usize, ms: u32) {
    // SAFETY: no callback, delivered to our window procedure.
    unsafe {
        SetTimer(Some(hwnd), id, ms, None);
    }
}

pub fn open(from_settings: bool) {
    show(from_settings, None);
}

/// The list, or the page of the device `on` and of an only one.
fn show(from_settings: bool, on: Option<&str>) {
    let Some(all) = peers() else { return };
    let (owner, hwnd, prev) = app(|a| {
        (
            a.hwnd,
            a.devices,
            if from_settings { a.options } else { a.panel },
        )
    });
    // A device that came since the last exchange brings its key with the next one.
    account::sync();
    let selected = on.and_then(|id| all.iter().position(|p| p.id == id));
    let selected = selected.or((all.len() == 1).then_some(0));
    timers_off(hwnd);
    PAGE.with_borrow_mut(|p| {
        p.stop_search();
        p.reset();
        p.from_settings = from_settings;
        p.selected = selected;
        p.found = vec![None; all.len()];
        p.peers = all;
    });
    render(hwnd, true);
    let list = control(hwnd, LIST);
    panel::show(
        owner,
        hwnd,
        list,
        if selected.is_some() {
            control(hwnd, BACK)
        } else {
            list
        },
    );
    panel::hide(prev);
    PAGE.with_borrow_mut(|p| {
        if !p.peers.is_empty() {
            p.find()
        }
    });
    render(hwnd, false);
    if selected.is_some() {
        timer(hwnd, POLL, 5000)
    }
}

fn back(hwnd: HWND) {
    timers_off(hwnd);
    let (row, settings) = PAGE.with_borrow_mut(|p| {
        if p.queue.misses >= 2
            && let Some(i) = p.selected
        {
            p.stop_search();
            p.found[i] = None;
        }
        p.reset();
        let row = p.selected.take().filter(|_| p.peers.len() > 1);
        (row, p.from_settings)
    });
    if let Some(i) = row {
        render(hwnd, true);
        let list = control(hwnd, LIST);
        send(list, LB_SETCURSEL, i, 0);
        // SAFETY: this window owns the list.
        unsafe {
            let _ = SetFocus(Some(list));
        }
    } else if settings {
        let (owner, options) = app(|a| (a.hwnd, a.options));
        let list = control(options, settings::ID_LIST);
        panel::show(owner, options, list, list);
        panel::hide(hwnd)
    } else {
        panel::open()
    }
}

fn retry(hwnd: HWND) {
    account::sync();
    PAGE.with_borrow_mut(|p| {
        if p.selected.is_none() {
            p.found.fill(None);
        }
        if !p.peers.is_empty() {
            p.find()
        }
    });
    render(hwnd, false);
}

pub fn answered(value: Reply) {
    let hwnd = app(|a| a.devices);
    if let Some((rebuild, error)) = PAGE.with_borrow_mut(|p| p.receive(value)) {
        render(hwnd, rebuild);
        if error {
            let name = PAGE.with_borrow(|p| label(&p.peers, p.selected.unwrap_or_default()));
            set_text(
                control(hwnd, STATE),
                &lang::with(lang::DEVICE_SILENT, &name),
            );
        }
    }
}

fn command(hwnd: HWND, what: &'static str, value: String) {
    PAGE.with_borrow_mut(|p| {
        if p.enabled()
            && !(matches!(what, "play" | "stop")
                && ["play", "stop", "station"].iter().any(|w| p.queue.busy(w)))
        {
            p.queue.push(what, value);
            p.dispatch(false);
        }
    });
    render(hwnd, false);
}

fn clicked(hwnd: HWND) {
    let i = send(control(hwnd, LIST), LB_GETCURSEL, 0, 0) as usize;
    if let Some(hash) = PAGE.with_borrow(|p| p.now()?.items.get(i).map(|s| s.0.clone())) {
        command(hwnd, "station", hash);
    } else if PAGE.with_borrow_mut(|p| {
        if p.selected.is_some() || !matches!(p.found.get(i), Some(Some(_))) {
            return false;
        }
        p.reset();
        p.selected = Some(i);
        p.dispatch(true);
        true
    }) {
        render(hwnd, true);
        timer(hwnd, POLL, 5000);
    }
}

fn status(now: &Playing) -> &'static str {
    t(if now.on { lang::PLAYING } else { lang::STOPPED })
}

fn render(hwnd: HWND, rebuild: bool) {
    PAGE.with_borrow(|p| {
        let now = p.now();
        let detail = p.selected.is_some();
        let list = control(hwnd, LIST);
        let enabled = p.enabled();
        let failed = p.queue.misses >= 2;
        let note = if detail {
            failed || (now.is_none() && p.search.is_none())
        } else {
            p.search.is_none() && (p.peers.is_empty() || p.found.iter().any(Option::is_none))
        };
        let volume = now.and_then(|n| n.volume);
        let bar = control(hwnd, BAR);
        let button = control(hwnd, PLAY);
        let retry = p.search.is_none() && (!detail || note);
        // A control that is hidden or switched off would keep the keyboard to itself.
        // SAFETY: plain query of this thread's focus; the button is a child of this flyout.
        unsafe {
            let focus = GetFocus();
            let lost = (focus == control(hwnd, AGAIN) && !retry)
                || (detail && !enabled && [list, bar, button].contains(&focus))
                || (focus == bar && volume.is_none());
            if lost {
                let _ = SetFocus(Some(control(hwnd, BACK)));
            }
        }
        visible(control(hwnd, AGAIN), retry);
        for id in [HINT, NAME, SONG, STATE, PLAY] {
            visible(control(hwnd, id), detail)
        }
        for id in [BAR, PERCENT] {
            visible(control(hwnd, id), volume.is_some())
        }
        visible(list, !detail || now.is_some());
        let on = now.is_some_and(|n| n.on);
        if let Some(i) = p.selected {
            let title = label(&p.peers, i);
            set_text(hwnd, &title);
            let state = if failed && p.search.is_none() {
                lang::with(lang::SILENT, &title)
            } else if let Some(n) = now.filter(|_| !failed) {
                status(n).into()
            } else {
                t(if p.search.is_some() {
                    lang::FINDING
                } else {
                    lang::UNREACHABLE
                })
                .into()
            };
            set_text(control(hwnd, STATE), &state);
            set_text(control(hwnd, NAME), now.map_or("", |n| &n.name));
            set_text(control(hwnd, SONG), now.map_or("", |n| &n.song));
            set_text(button, t(if on { lang::STOP } else { lang::PLAY }));
            if let Some(v) = volume
                && !p.editing
                && !p.queue.busy("volume")
                // SAFETY: the trackbar may hold capture before its first scroll.
                && unsafe { GetCapture() } != bar
            {
                send(bar, TBM_SETPOS, 1, v as isize);
                percent(hwnd, v);
            }
        } else {
            set_text(hwnd, t(lang::DEVICES));
        }
        // SAFETY: the controls are children of this flyout.
        unsafe {
            let _ = EnableWindow(list, !detail || enabled);
            let _ = EnableWindow(bar, enabled);
            // While one press is on its way `command` takes no other; the keyboard stays here.
            let _ = EnableWindow(button, enabled);
            for id in [NAME, SONG] {
                let _ = EnableWindow(control(hwnd, id), !failed);
            }
        }
        let top = if !detail {
            52
        } else if volume.is_some() {
            204
        } else {
            166
        };
        let bottom = if note {
            358
        } else if retry {
            422
        } else {
            470
        };
        panel::move_to(list, [12, top, 308, bottom]);
        if rebuild {
            let names: Vec<_> = if detail {
                now.into_iter()
                    .flat_map(|n| &n.items)
                    .map(|item| HSTRING::from(&item.1))
                    .collect()
            } else {
                (0..p.peers.len())
                    .map(|i| HSTRING::from(label(&p.peers, i)))
                    .collect()
            };
            send(
                list,
                LB_SETITEMHEIGHT,
                0,
                px(if detail { 40 } else { 52 }) as isize,
            );
            panel::set_rows(list, &names);
        }
        visible(control(hwnd, NOTE), note);
        panel::repaint(hwnd, None);
        panel::repaint(list, None);
        panel::repaint(button, None);
    })
}

fn row(p: &Page, i: usize) -> Option<panel::Row> {
    let (name, current, result, faded) = if p.selected.is_some() {
        let n = p.now()?;
        let (id, name) = n.items.get(i)?;
        (name.clone(), n.on && *id == n.station, None, false)
    } else {
        let found = p.found.get(i)?;
        let detail = match found {
            Some((_, n)) if n.on => format!("{} · {}", status(n), n.name),
            Some((_, n)) => status(n).into(),
            None => t(if p.search.is_some() {
                lang::FINDING
            } else {
                lang::UNREACHABLE
            })
            .into(),
        };
        (
            label(&p.peers, i),
            false,
            Some((detail, panel::Mark::Device)),
            found.is_none() && p.search.is_none(),
        )
    };
    Some(panel::Row {
        badge: name.chars().take(1).collect(),
        name,
        current,
        result,
        faded,
        sings: false,
        cover: None,
    })
}

fn draw(item: &DRAWITEMSTRUCT) {
    match item.CtlID as usize {
        LIST => {
            let row = PAGE.with_borrow(|p| row(p, item.itemID as usize));
            let marked = row.as_ref().is_some_and(|r| r.current);
            panel::draw_row(item, row, marked);
        }
        PLAY => {
            let on = PAGE.with_borrow(|p| p.now().is_some_and(|n| n.on));
            panel::draw_button(
                item,
                if on { "\u{E71A}" } else { "\u{E768}" },
                false,
                panel::Look::Circle { main: true },
            );
        }
        AGAIN => panel::draw_button(item, "", true, panel::Look::Choice(false)),
        _ => panel::draw_button(item, "\u{E72B}", false, panel::Look::Plain),
    }
}

fn percent(hwnd: HWND, v: u32) {
    set_text(control(hwnd, PERCENT), &format!("%{v}"));
}

fn volume(hwnd: HWND) {
    // SAFETY: stops only the debounce timer on our window.
    unsafe {
        let _ = KillTimer(Some(hwnd), SEND);
    }
    if PAGE.with_borrow_mut(|p| !p.dragging && std::mem::take(&mut p.editing)) {
        command(
            hwnd,
            "volume",
            send(control(hwnd, BAR), TBM_GETPOS, 0, 0).to_string(),
        );
    }
}

fn scroll(hwnd: HWND, code: u32) {
    let bar = control(hwnd, BAR);
    if code == TB_ENDTRACK {
        if PAGE.with_borrow_mut(|p| std::mem::take(&mut p.dragging)) {
            volume(hwnd)
        }
        return;
    }
    percent(hwnd, send(bar, TBM_GETPOS, 0, 0) as u32);
    // SAFETY: query the mouse capture of this UI thread.
    let dragging = code == TB_THUMBTRACK || unsafe { GetCapture() } == bar;
    PAGE.with_borrow_mut(|p| {
        p.editing = true;
        p.dragging |= dragging;
    });
    if !dragging {
        timer(hwnd, SEND, 250)
    }
}

extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_SHOWWINDOW if wp.0 == 0 => {
            timers_off(hwnd);
            PAGE.with_borrow_mut(|p| {
                p.stop_search();
                p.reset();
                p.selected = None;
                p.peers.clear();
                p.found.clear();
            });
        }
        WM_TIMER if wp.0 == POLL => PAGE.with_borrow_mut(|p| p.dispatch(true)),
        WM_TIMER if wp.0 == SEND => volume(hwnd),
        WM_HSCROLL if PAGE.with_borrow(Page::enabled) => scroll(hwnd, (wp.0 & 0xffff) as u32),
        WM_COMMAND => {
            let (id, code) = (wp.0 & 0xffff, (wp.0 >> 16) as u32);
            // SAFETY: plain query of this thread's focus.
            let focus = unsafe { GetFocus() };
            match id {
                BACK => back(hwnd),
                1 if focus == control(hwnd, LIST) => clicked(hwnd),
                1 => {
                    send(focus, BM_CLICK, 0, 0);
                }
                LIST if code == LBN_SELCHANGE && crate::last_message() == WM_LBUTTONUP => {
                    clicked(hwnd)
                }
                AGAIN if code == BN_CLICKED => retry(hwnd),
                PLAY if code == BN_CLICKED => {
                    let on = PAGE.with_borrow(|p| p.now().is_some_and(|n| n.on));
                    command(hwnd, if on { "stop" } else { "play" }, String::new());
                }
                _ => {}
            }
        }
        // SAFETY: a trackbar custom draw notification extends NMHDR for this call.
        WM_NOTIFY => unsafe {
            let h = &*(lp.0 as *const NMHDR);
            if h.idFrom == BAR && h.code == NM_CUSTOMDRAW {
                return LRESULT(panel::draw_slider(&*(lp.0 as *const NMCUSTOMDRAW)) as isize);
            }
        },
        // SAFETY: Windows provides the item for the duration of this message.
        WM_DRAWITEM => draw(unsafe { &*(lp.0 as *const DRAWITEMSTRUCT) }),
        WM_PAINT => panel::paint(hwnd, |dc| {
            panel::draw_title(dc, &panel::window_text(hwnd), [52, 8, 310, 44]);
            if PAGE.with_borrow(|p| p.selected.is_some()) {
                panel::draw_card(dc, [12, 68, 308, 158]);
            }
        }),
        _ => return panel::flyout_proc(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

pub fn relabel(hwnd: HWND) {
    for (id, text) in [
        (BACK, lang::BACK),
        (AGAIN, lang::AGAIN),
        (BAR, lang::VOLUME),
        (NOTE, lang::DEVICE_NOTE),
        (HINT, lang::CONTROLLED),
    ] {
        set_text(control(hwnd, id), t(text));
    }
}

pub const NOTE: usize = 86;
pub const HINT: usize = 87;

pub fn create(instance: HINSTANCE) -> Result<HWND> {
    let b = w!("BUTTON");
    let s = w!("STATIC");
    let empty = w!("");
    let hwnd = panel::create_flyout(
        instance,
        w!("RadioletDevices"),
        w!("Radiolet"),
        proc,
        &[
            (b, empty, BACK, panel::BUTTON, [12, 8, 44, 44]),
            (s, empty, HINT, panel::LABEL, [52, 42, 308, 62]),
            (s, empty, NAME, panel::LABEL, [22, 74, 242, 100]),
            (s, empty, SONG, panel::LABEL, [22, 100, 242, 124]),
            (s, empty, STATE, panel::LABEL, [22, 126, 298, 152]),
            (b, empty, PLAY, panel::BUTTON, [250, 77, 296, 123]),
            (
                w!("msctls_trackbar32"),
                empty,
                BAR,
                WS_TABSTOP.0 | TBS_NOTICKS | TBS_FIXEDLENGTH | TBS_DOWNISLEFT,
                [14, 168, 254, 192],
            ),
            (
                s,
                empty,
                PERCENT,
                panel::LABEL | SS_RIGHT,
                [256, 166, 306, 194],
            ),
            (w!("LISTBOX"), empty, LIST, panel::LIST, [12, 52, 308, 358]),
            (s, empty, NOTE, SS_NOPREFIX, [16, 362, 304, 426]),
            (b, empty, AGAIN, panel::BUTTON, [12, 430, 308, 468]),
        ],
    )?;
    panel::setup_slider(control(hwnd, BAR));
    panel::set_bold(control(hwnd, NAME));
    Ok(hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn poll_cannot_undo_a_command() {
        let mut q = Queue::default();
        let (poll, ..) = q.next(true).expect("poll");
        q.push("play", String::new());
        let (play, ..) = q.next(false).expect("play");
        assert!(q.next(true).is_none());
        assert_eq!(q.finish(poll, true), None);
        assert!(q.busy("play"));
        assert_eq!(q.finish(play, true), Some(false));
    }

    #[test]
    fn latest_volume_keeps_its_turn() {
        let mut q = Queue::default();
        q.push("volume", "1".into());
        let (first, ..) = q.next(false).expect("first");
        q.push("volume", "2".into());
        q.push("station", "abc".into());
        q.push("volume", "3".into());
        assert!(q.next(false).is_none());
        assert_eq!(q.finish(first, false), Some(true));
        assert_eq!(q.misses, 0);
        assert_eq!(q.next(false), Some((2, "station", "abc".into())));
        q.finish(2, true);
        assert_eq!(q.next(false), Some((3, "volume", "3".into())));
    }

    #[test]
    fn two_misses_until_recovery() {
        let mut q = Queue::default();
        for (ok, count) in [(false, 1), (false, 2), (true, 0)] {
            let (poll, ..) = q.next(true).expect("poll");
            assert_eq!(q.finish(poll, ok), Some(false));
            assert_eq!(q.misses, count);
        }
    }

    #[test]
    fn stale_after_back_or_reopen() {
        let mut p = Page {
            selected: Some(0),
            found: vec![None],
            ..Default::default()
        };
        let (seq, ..) = p.queue.next(true).expect("poll");
        p.reset();
        assert!(p.receive(Reply::Answer(0, seq, None)).is_none());
        assert_eq!(p.queue.misses, 0);
    }

    #[test]
    fn status_only_replaces_rows_when_stations_change() {
        let mut p = Page {
            selected: Some(0),
            found: vec![Some((
                std::net::SocketAddr::from(([127, 0, 0, 1], 1)),
                Playing::default(),
            ))],
            ..Default::default()
        };
        let mut now = Playing {
            on: true,
            ..Default::default()
        };
        let (seq, ..) = p.queue.next(true).expect("poll");
        assert_eq!(
            p.receive(Reply::Answer(0, seq, Some(now.clone()))),
            Some((false, false))
        );
        now.items.push(("id".into(), "News".into()));
        let (seq, ..) = p.queue.next(true).expect("poll");
        assert_eq!(
            p.receive(Reply::Answer(0, seq, Some(now))),
            Some((true, false))
        );
    }

    #[test]
    fn duplicate_names() {
        let peers = ["3fa901", "aba012"].map(|id| Peer {
            id: id.into(),
            name: "TV".into(),
            key: vec![],
        });
        assert_eq!(label(&peers, 0), "TV · 3fa9");
        assert_eq!(label(&peers[..1], 0), "TV");
    }
}
