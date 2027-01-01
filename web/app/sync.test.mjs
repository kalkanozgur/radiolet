import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { normalize } from './logic.js';
import { apply, changes, cleared, merge } from './sync.js';

// The files in testdata/ test the other platforms too.
const read = (name) => readFileSync(new URL(`../../testdata/${name}`, import.meta.url), 'utf8').replaceAll('\r\n', '\n');

test('the same song as the shared cases say', () => {
  const cases = read('same-song.txt').split('\n').filter((l) => l.includes('\t')).map((l) => l.split('\t'));
  for (const [song, same] of cases) assert.equal(normalize(song), same);
  assert.equal(cases.length, 10);
});

test('joins the devices as the shared cases say, in any order and any number of times', () => {
  const cases = read('sync-merge.txt').split(/^= /m).slice(1);
  for (const text of cases) {
    const part = (mark) => text.split('\n').slice(1).filter((l) => l.startsWith(mark)).map((l) => l.slice(2));
    const files = part('< ').join('\n').split(/^(?=radiolet-sync)/m);
    const now = Number(part('! ')[0]);
    const wanted = part('> ');
    const own = (lines) => [`radiolet-sync\t1\t${'d'.repeat(16)}\tD`, ...lines].join('\n');
    assert.deepEqual(merge(files, now), wanted, text);
    assert.deepEqual(merge([...files].reverse(), now), wanted, text);
    const stepwise = files.reduce((all, file) => own(merge([all, file], now)), own([]));
    assert.deepEqual(merge([stepwise, ...files], now), wanted, text);
  }
  assert.equal(cases.length, 14);
});

test('keeps the last 200 songs heard, whatever order they came in', () => {
  const line = (i) => `${i}\t${'a'.repeat(16)}\t+\theard\ts${i}\tEksen\tS${i}\t`;
  const file = (from, to) => [`radiolet-sync\t1\t${'a'.repeat(16)}\tA`, ...Array.from({ length: to - from }, (_, i) => line(from + i))].join('\n');
  const all = merge([file(150, 300), file(0, 200)], 1000);
  assert.equal(all.length, 200);
  assert.ok(all.includes(line(100)) && !all.includes(line(99)));
  const gone = `1\t${'a'.repeat(16)}\t-\theard\tx`;
  assert.ok(merge([`${file(150, 400)}\n${gone}`], 1000).includes(gone));
});

// --- one device and its own lists ---

const ms = (when) => { const t = Date.parse(when.replace(' ', 'T') + 'Z'); return Number.isNaN(t) ? null : t; };
const text = (t) => new Date(t).toISOString().slice(0, 16).replace('T', ' ');
const DEVICE = 'a'.repeat(16);
/** The lists from the lines of a case. */
function view(rows) {
  const all = { favorites: [], lists: [], history: [], loudness: {} };
  for (const [kind, ...f] of rows.map((r) => r.split('\t'))) {
    const song = () => ({ when: f[0], station: f[1], song: f[2], facts: f[3] });
    if (kind === 'fav') all.favorites.push(song());
    else if (kind === 'list') all.lists.push({ id: f[0], name: f[1], songs: [] });
    else if (kind === 'in') all.lists.at(-1).songs.push(song());
    else if (kind === 'heard') all.history.push(song());
    else if (kind === 'loud') all.loudness[f[0]] = { lufs: Number(f[1]), seconds: Number(f[2]) };
    else if (kind === 'nohistory') all.history = null;
  }
  return all;
}
function unview({ favorites, lists, history, loudness }) {
  const row = (kind) => (s) => [kind, s.when, s.station, s.song, s.facts].join('\t');
  return [...favorites.map(row('fav')), ...lists.flatMap((l) => [`list\t${l.id}\t${l.name}`, ...l.songs.map(row('in'))]),
    ...(history ? history.map(row('heard')) : ['nohistory']), ...Object.entries(loudness).map(([url, l]) => `loud\t${url}\t${l.lufs.toFixed(1)}\t${l.seconds}`)];
}
function run(l, s, m, now) {
  const at = { now, device: DEVICE, ms };
  const before = m.includes('clear') ? cleared(l, at) : l;
  const lines = changes(before, view(m), view(s), at);
  return { lines, after: unview(apply(lines, view(m), text)) };
}

test('what one device changes, and what it shows, as the shared cases say', () => {
  const cases = read('sync-device.txt').split(/^= /m).slice(1);
  for (const text of cases) {
    const part = (mark) => text.split('\n').slice(1).filter((l) => l.startsWith(mark)).map((l) => l.slice(2));
    const { lines, after } = run(part('l '), part('s '), part('m '), Number(part('! ')[0]));
    assert.deepEqual(lines, part('> '), text);
    assert.deepEqual(after, part('a '), text);
    // Seen as shown, it has nothing more to say.
    assert.deepEqual(run(lines, after, after, Number(part('! ')[0])).lines, lines, text);
  }
  assert.equal(cases.length, 15);
});
