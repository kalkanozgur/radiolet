import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { changed, factor, gain, loudness } from './loudness.js';

// testdata/loudness.txt tests the other platforms too.
const lines = readFileSync(new URL('../../testdata/loudness.txt', import.meta.url), 'utf8').split(/\r?\n/).map((l) => l.split('\t'));
const cases = (kind) => lines.filter((l) => l[0] === kind).map((l) => l.slice(1));

test('the meter agrees with ffmpeg', () => {
  assert.equal(cases('tone').length, 8);
  for (const [rate, channels, hertz, parts, wanted] of cases('tone')) {
    let at = 0;
    const samples = parts.split(',').flatMap((part) => {
      const [loud, seconds] = part.split(' ').map(Number);
      return Array.from({ length: rate * seconds }, () => Math.round(Math.sin((at++ * 2 * Math.PI * hertz) / rate) * loud * 32767) / 32768);
    });
    const lufs = loudness(Array(Number(channels)).fill(Float32Array.from(samples)), Number(rate));
    if (wanted === '-') assert.equal(lufs, null);
    else assert.ok(Math.abs(lufs - wanted) <= 0.1, `${hertz} ${parts}: ${lufs}`);
  }
});

test('only loud stations are turned down', () => {
  for (const [lufs, trim, wanted] of cases('gain')) {
    assert.equal(gain({ ...(lufs !== '-' && { lufs: Number(lufs), seconds: 45 }), trim: Number(trim) }), Number(wanted), `${lufs} ${trim}`);
  }
  assert.equal(gain(undefined), 0);
  assert.ok(Math.abs(factor(-6) - 0.501) < 0.001);
});

test('a change keeps the rest of a level, and the oldest go first', () => {
  const full = Object.fromEntries(Array.from({ length: 500 }, (_, i) => [`http://${i}`, { trim: 3 }]));
  const more = changed(changed(full, 'http://new', { trim: -3 }), 'http://new', { lufs: -9, seconds: 45 });
  assert.equal(Object.keys(more).length, 500);
  assert.deepEqual(more['http://new'], { trim: -3, lufs: -9, seconds: 45 });
  assert.ok(!('http://0' in more));
});
