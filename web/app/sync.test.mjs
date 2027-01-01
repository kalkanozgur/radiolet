import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { normalize } from './logic.js';
import { merge } from './sync.js';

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
