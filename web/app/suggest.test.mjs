import assert from 'node:assert/strict';
import test from 'node:test';
import { balanced, best, info, liked, nextPick, profile, record, sameAs } from './suggest.js';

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

test('suggestions mix home and abroad', () => {
  const of = (country, n) => Array.from({ length: n }, () => ({ info: info(country) }));
  const countries = (all) => balanced(all, 'TR').map((f) => f.info.country).join(' ');
  assert.equal(countries([...of('TR', 6), ...of('US', 6)]), 'TR TR TR TR US US US');
  assert.equal(countries(of('TR', 6)), 'TR TR TR TR');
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
