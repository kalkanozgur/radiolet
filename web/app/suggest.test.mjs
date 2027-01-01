import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { MOST_STYLES, PAGE, artistProfile, best, blend, favoriteVotes, genre, info, liked, nextPick, owners, personalProfile, plan, priorityProfile, profile, record, sameAs, shownBefore, STYLES, today } from './suggest.js';

test('info keeps only what has the right shape', () => {
  assert.deepEqual(info('tr', ' Pop ,, a\tb ,x,y,z,w'), { country: 'TR', tags: ['pop', 'a b', 'x', 'y', 'z'] });
  assert.equal(info('T1').country, '');
});

test('minutes are counted per day and address, old days dropped', () => {
  let log = [{ day: 1, url: 'old', minutes: 5 }];
  log = record(record(log, 'a', 100), 'a', 100);
  assert.deepEqual(log, [{ day: 100, url: 'a', minutes: 2 }]);
});

test('recent listening weighs more; shares add up to one', () => {
  const heard = liked([{ day: 70, url: 'a', minutes: 10 }, { day: 100, url: 'b', minutes: 8 }], 100);
  assert.deepEqual(heard, [['b', 8], ['a', 5]]);
  const shares = profile(heard, { a: info('TR', 'pop'), b: info('TR', 'rock,radio') });
  assert.equal(shares[0][0], 'rock');
  assert.equal(shares.reduce((sum, [, s]) => sum + s, 0), 1);
});

const text = readFileSync(new URL('../../testdata/suggest.txt', import.meta.url), 'utf8');
const lines = text.split('\n').filter((l) => l && !l.startsWith('#')).map((l) => l.split('\t'));
const stations = lines.filter(([kind]) => kind === 'station').map(([, name, url, country, tags, language, rate, clicks]) =>
  ({ station: { name, url }, info: info(country, tags), tags, language, rate: Number(rate), clicks: Number(clicks) }));
const cases = [];
for (const [kind, ...rest] of lines) {
  if (kind === 'case') cases.push({ of: rest, picks: [] });
  if (kind === 'plan') cases.at(-1).plan = rest;
  if (kind === 'pick') cases.at(-1).picks.push(rest);
}
const split = (words, by = ',') => words.split(by).filter(Boolean);

test('every app suggests the same from the same stations', () => {
  assert.equal(cases.length, 6);
  for (const { of: [name, home, on, mix, hand, recent, before], plan: asked, picks } of cases) {
    const shares = split(mix).map((s) => s.split('=')).map(([tag, share]) => [tag, Number(share)]);
    const chosen = split(hand);
    const wanted = plan(shares, { priority: chosen.length ? 'preferences' : 'smart', styles: chosen }, home, Number(on));
    assert.deepEqual([wanted.seeds.join(','), wanted.near, wanted.surprise], asked, name);
    const log = split(before, ' ').map((s) => ({ day: Number(s.slice(0, 5)), url: s.slice(6), minutes: 1 }));
    const found = best(stations, shares, [], home, { ...wanted, recent: split(recent, ' '), shown: shownBefore(log, Number(on)), chosen });
    assert.deepEqual(found.map((f) => [f.why, f.station.url]), picks, name);
  }
  for (const [kind, name, url, who] of lines) if (kind === 'owners') assert.equal(owners({ name, url }).join(','), who);
});

test('a page is varied, other days differ and discovery keeps finding new ones', () => {
  const settings = { priority: 'smart', styles: [] };
  const shares = [['rock', 0.5], ['classic rock', 0.25], ['alternative', 0.1], ['turkish rock', 0.08], ['new wave', 0.07]];
  const ask = (day, more) => {
    const wanted = plan(shares, settings, 'TR', day);
    return best(stations, shares, [], 'TR', { ...wanted, ...more });
  };
  let log = [];
  let yesterday = [];
  for (let day = 20800; day < 20807; day++) {
    const page = ask(day, { shown: shownBefore(log, day) }).slice(0, PAGE);
    const urls = page.map((f) => f.station.url);
    assert.equal(new Set(page.flatMap((f) => owners(f.station)[0])).size, PAGE);
    assert.ok(new Set(page.map((f) => f.info.country)).size >= 3);
    assert.deepEqual(page.map((f) => f.why).filter(Boolean).sort(), ['abroad', 'near', 'surprise']);
    assert.ok(urls.filter((url) => yesterday.includes(url)).length <= 0.4 * PAGE);
    yesterday = urls;
    for (const url of urls) log = record(log, url, day);
  }
  const recent = [];
  let url;
  for (let i = 1; i <= 20; i++) {
    const next = nextPick(ask(20800, { recent: recent.slice(0, 3).map((r) => r.url) }), url, recent, i % 5 === 0);
    url = next.station.url;
    recent.unshift({ url, tags: next.info.tags });
  }
  assert.ok(new Set(recent.map((r) => r.url)).size >= 15);
});

test('artists of the history count once that is switched on, in the words of the directory', () => {
  assert.deepEqual(['Rap/Hip Hop', 'Alternative/Indie', 'Jazz'].map(genre), ['hip hop', 'alternative', 'jazz']);
  const history = [{ song: 'A - One', facts: 'Hard rock · 1980', when: '2026-12-26 12:00' }, { song: 'B - Two', facts: '', when: '2026-12-26 12:00' }];
  const artists = artistProfile(history, [], today(Date.parse('2026-12-26T12:00')));
  assert.deepEqual(artists, [['rock', 1]]);
  assert.deepEqual(blend(artists, [['pop', 1]]), [['rock', 0.6], ['pop', 0.4]]);
  assert.deepEqual(blend([], [['pop', 1]]), [['pop', 1]]);
});

test('picks drop talk, weak streams, listed and second copies', () => {
  const found = (name, url, more = {}) => ({
    station: { name, url },
    info: info('TR', 'rock'),
    tags: 'rock',
    language: 'turkish',
    rate: 128,
    clicks: 1,
    ...more,
  });
  const all = [
    found('Rock FM', 'u1', { clicks: 9 }),
    found('Rock Radio HD', 'u2'),
    found('Haber Rock', 'u3'),
    found('Weak', 'u4', { rate: 32 }),
    found('Mine', 'u5'),
  ];
  const picks = best(all, [['rock', 1]], [{ name: 'mine', url: 'x' }], 'TR');
  assert.deepEqual(picks.map((f) => f.station.url), ['u1']);
  assert.equal(sameAs('Rock FM (128k)'), 'rock');
});

test('discovery starts at the top, wraps and never replays the only pick', () => {
  const picks = ['a', 'b', 'c'].map((url) => ({ station: { url } }));
  assert.equal(nextPick(picks, 'listed'), picks[0]);
  assert.equal(nextPick(picks, 'a'), picks[1]);
  assert.equal(nextPick(picks, 'c'), picks[0]);
  assert.equal(nextPick([picks[0]], 'a'), undefined);
  assert.equal(nextPick([], 'a'), undefined);
});

test('long listening adds weight with diminishing returns and expires after 90 days', () => {
  const log = [30, 120].map((minutes) => ({ day: 100, url: String(minutes), minutes }));
  assert.deepEqual(liked(log, 100), [['120', 60], ['30', 30]]);
  assert.deepEqual(liked(log, 190), []);
});

test('favorite songs on one station count once and missing stations do not vote', () => {
  const favorites = ['A', 'A', 'B'].map((station) => ({ station }));
  assert.deepEqual(favoriteVotes(favorites, [{ name: 'A', url: 'a' }], 7), [{ day: 7, url: 'a', minutes: 30 }]);
});

test('discovery relaxes repetition before skips and never gets stuck on short lists', () => {
  const picks = ['a', 'b', 'c', 'd'].map((url) => ({ station: { url } }));
  const recent = [{ url: 'a' }, { url: 'b', skipped: true }, { url: 'c' }];
  assert.equal(nextPick(picks, 'a', recent), picks[3]);
  assert.equal(nextPick(picks.slice(0, 3), 'a', recent), picks[2]);
  assert.equal(nextPick(picks.slice(0, 2), 'a', recent), picks[1]);
  assert.equal(nextPick(picks, 'a', []), picks[1]);
});

test('exploration prefers a new genre over generic tags within eligible picks', () => {
  const picks = ['rock', 'rock,fm', 'rock,jazz'].map((tags) => ({ station: { url: tags }, info: info('TR', tags) }));
  const recent = [{ url: 'rock', tags: ['rock'] }];
  assert.equal(nextPick(picks, 'rock', recent), picks[1]);
  assert.equal(nextPick(picks, 'rock', recent, true), picks[2]);
});

test('genre detours and quick skips do not starve lower ranked stations', () => {
  for (let size = 2; size <= 7; size++) {
    const pool = Array.from({ length: size }, (_, i) => ({
      station: { url: String(i) }, info: info('TR', i === size - 1 ? 'jazz' : 'rock'),
    }));
    const recent = [];
    const chosen = new Set();
    let current;
    for (let i = 1; i <= 50; i++) {
      const pick = nextPick(pool, current, recent, i % 5 === 0);
      assert.notEqual(pick.station.url, current);
      current = pick.station.url;
      chosen.add(current);
      recent.unshift({ url: current, tags: pick.info.tags, skipped: current === '0' });
      if (recent.length > 8) recent.pop();
    }
    assert.equal(chosen.size, size);
  }
});

const base = [['rock', 1]];
const day = today(Date.parse('2026-12-26T12:00'));
const track = (song, facts = 'Jazz · 1980', when = '2026-12-26 12:00') => ({ song, facts, when });

test('personalization needs distinct titles or a favorite and never counts duplicates twice', () => {
  const a = track('İz - One');
  const copy = track('iz - ONE');
  const b = track('iz - Two');
  assert.deepEqual(personalProfile(base, [a, copy], [], day), base);
  assert.deepEqual(personalProfile(base, [a, track('Other - Two')], [], day), base);
  const expected = [['rock', 0.65], ['jazz', 0.35]];
  assert.deepEqual(personalProfile(base, [a, b], [], day), expected);
  assert.deepEqual(personalProfile(base, [a], [a], day), expected);
  assert.deepEqual(personalProfile(base, [a], [], day), base);
});

test('old history fades, expires, and invalid genres never become queries', () => {
  const songs = [track('Band - One'), track('Band - Two')];
  assert.equal(personalProfile(base, songs, [], day + 30)[1][1], 0.175);
  assert.deepEqual(personalProfile(base, songs, [], day + 90), base);
  const bad = [null, {}, track('Radio'), track('X - Y', '1990'), track('X - Z', 'rock&url=bad')];
  assert.deepEqual(personalProfile(base, [], bad, day), base);
});

test('one artist cannot dominate favorites and cold start works without station tags', () => {
  const favorites = [track('A - One'), track('A - Two'), track('B - Three', 'Folk')];
  assert.deepEqual(personalProfile([], [], favorites, day), [['folk', 0.5], ['jazz', 0.5]]);
  const picks = personalProfile(base, [], favorites, day);
  assert.deepEqual(picks, personalProfile(base, [], [...favorites].reverse(), day));
  assert.ok(Math.abs(picks.reduce((sum, [, share]) => sum + share, 0) - 1) < 1e-12);
});

test('a favorite opens a new eligible genre without changing the saved list', () => {
  const found = [{ station: { name: 'Blue', url: 'b' }, tags: 'jazz', info: info('TR', 'jazz'), clicks: 2, rate: 128 }];
  assert.deepEqual(best(found, base, [], 'TR'), []);
  const shares = personalProfile(base, [], [track('A - One')], day);
  assert.deepEqual(best(found, shares, [], 'TR'), [{ ...found[0], why: '' }]);
  assert.deepEqual(best(found, shares, [found[0].station], 'TR'), []);
});

test('Next priorities select current artist, station style or manual preferences with a smart fallback', () => {
  const song = track('Artist - New');
  const select = (priority, boostFavorites = true) => priorityProfile(base, [song], [track('B - Song', 'Folk')], day,
    { priority, styles: ['dream pop', 'not a style'], boostFavorites }, song.song, ['radio', 'metal']);
  assert.equal(select('smart')[0][0], 'rock');
  assert.equal(select('artist')[0][0], 'jazz');
  assert.deepEqual(select('style'), [['metal', 1]]);
  assert.deepEqual(select('preferences'), [['dream pop', 0.8], ['folk', 0.2]]);
  assert.deepEqual(select('preferences', false), [['dream pop', 1]]);
  for (const priority of ['artist', 'style', 'preferences']) {
    assert.deepEqual(priorityProfile(base, [], [], day, { priority, styles: [] }, '', []), base);
  }
});

test('a recent station loses priority but is retained if it is the only candidate', () => {
  const rows = ['A', 'B'].map((name) => ({ station: { name, url: name }, info: info('TR', 'rock'),
    tags: 'rock', clicks: name === 'A' ? 30 : 1, rate: 128 }));
  const names = (all, recent) => best(all, base, [], 'TR', { recent }).map((f) => f.station.name).join(' ');
  assert.equal(names(rows), 'A B');
  assert.equal(names(rows, ['A']), 'B A');
  assert.equal(names(rows.slice(0, 1), ['A']), 'A');
});

test('artist priority matches capitals in Turkish and leaves favorites out when they are switched off', () => {
  const select = (boostFavorites) => priorityProfile(base, [], [track('İz - Track', 'Jazz')], day,
    { priority: 'artist', styles: [], boostFavorites }, 'iz - track', []);
  assert.equal(select(true)[0][0], 'jazz');
  assert.deepEqual(select(false), base);
});

test('a genre from favorites never pushes a chosen one out of the questions', () => {
  const styles = STYLES.slice(0, MOST_STYLES);
  const shares = priorityProfile(base, [], [track('A - B', 'Jazz')], day, { priority: 'preferences', styles, boostFavorites: true }, '', []);
  assert.equal(shares[0][0], 'jazz');
  assert.deepEqual(plan(shares, { priority: 'preferences', styles }, 'TR', day).seeds, styles);
  assert.deepEqual(plan([['a', 1], ['b', 1], ['c', 1], ['d', 1]], { priority: 'style', styles: STYLES }, 'TR', day).seeds, ['a', 'b', 'c']);
});

test('each style picked by hand shows its best station before any shows a second', () => {
  const row = (name, tags, clicks) => ({ station: { name, url: name }, info: info('DE', tags), tags, language: 'english', clicks, rate: 128 });
  const found = [row('R1', 'rock', 90), row('R2', 'rock', 80), row('R3', 'rock', 70), row('J', 'jazz', 1)];
  const shares = [['rock', 0.9], ['jazz', 0.1]];
  assert.deepEqual(best(found, shares, [], 'TR').map((f) => f.station.name), ['R1', 'R2', 'R3']);
  assert.deepEqual(best(found, shares, [], 'TR', { seeds: ['rock', 'jazz'], chosen: ['rock', 'jazz'] }).map((f) => f.station.name), ['R1', 'J', 'R2', 'R3']);
});

test('the styles are those of the other apps, in their order', () => {
  const read = (name) => readFileSync(new URL(name, import.meta.url), 'utf8');
  const kotlin = read('../../android/app/src/main/java/io/github/kalkanozgur/radiolet/Taste.kt').match(/val STYLES = listOf\(([^)]*)\)/)[1];
  const rust = read('../../software/src/taste.rs').match(/pub const STYLES: \[&str; \d+\] = \[([^\]]*)\]/)[1];
  for (const other of [kotlin, rust]) assert.deepEqual([...other.matchAll(/"([^"]+)"/g)].map((m) => m[1]), STYLES);
});

test('the lists the suggestions go by are the same in every app', () => {
  const quoted = (name, start) => {
    const source = readFileSync(new URL(name, import.meta.url), 'utf8');
    const at = source.indexOf(start);
    assert.ok(at >= 0, `${name}: ${start}`);
    return [...source.slice(at, source.indexOf('\n\n', at)).split(';')[0].matchAll(/["']([^"'\n]+)["']/g)].map((m) => m[1]);
  };
  const kotlin = '../../android/app/src/main/java/io/github/kalkanozgur/radiolet/';
  for (const list of ['NEAR', 'HOSTS']) {
    const web = quoted('suggest.js', `const ${list} =`);
    assert.ok(web.length > 30);
    assert.deepEqual(quoted(`${kotlin}Variety.kt`, `val ${list} =`), web);
    assert.deepEqual(quoted('../../software/src/variety.rs', `const ${list}:`), web);
  }
});
