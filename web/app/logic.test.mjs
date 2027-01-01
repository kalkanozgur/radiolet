// node --test web/app/ (core.test.mjs needs web/build first)
import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { heard, playable, playlist, searchWords, playedSongs, songSource, streamTitle, toggled, tritonMount } from './logic.js';

test('http becomes https, port 80 dropped, other ports kept', () => {
  assert.equal(playable('http://a.example/x'), 'https://a.example/x');
  assert.equal(playable('http://a.example:80/x'), 'https://a.example/x');
  assert.equal(playable('http://a.example:8000/x'), 'https://a.example:8000/x');
  assert.equal(playable('http://a.example:8080'), 'https://a.example:8080');
  assert.equal(playable('https://a.example/x'), 'https://a.example/x');
});

test('triton mount', () => {
  const host = 'https://22193.live.streamtheworld.com/';
  assert.equal(tritonMount(host + 'METRO_FMAAC_SC'), 'METRO_FMAAC');
  assert.equal(tritonMount(host + 'VIRGIN_RADIO_SC'), 'VIRGIN_RADIO');
  assert.equal(tritonMount('https://example.com/METRO_FM'), null);
});

test('what a station played, as the shared cases say', () => {
  const lines = readFileSync(new URL('../../testdata/station-songs.txt', import.meta.url), 'utf8').split(/\r?\n/).map((l) => l.split('\t'));
  const answers = [];
  let sources = 0;
  for (const [what, a, b, ...rest] of lines) {
    if (what === 'source') {
      assert.deepEqual(songSource(a), b === '-' ? null : { kind: b, ask: rest[0] }, a);
      sources += 1;
    }
    if (what === 'answer') answers.push({ found: playedSongs(a, rest.join('\t'), Number(b)), wanted: [] });
    if (what === 'song') answers.at(-1).wanted.push({ at: Number(a), song: b });
  }
  for (const { found, wanted } of answers) assert.deepEqual(found, wanted);
  assert.deepEqual([sources, answers.length], [10, 3]);
});

test('icy title', () => {
  const block = (s) => new TextEncoder().encode(s + '\0\0');
  assert.equal(streamTitle(block("StreamTitle='Guns N' Roses - Don't Cry';StreamUrl='';")), "Guns N' Roses - Don't Cry");
  assert.equal(streamTitle(block("StreamTitle=' - ';")), '');
  assert.equal(streamTitle(new Uint8Array([...block("StreamTitle='"), ...[0xfe], ...block("';")].filter(Boolean))), 'ş');
});

test('playlist', () => {
  const base = 'https://a.example/x/list.m3u8';
  assert.equal(playlist('#EXTM3U\r\n#EXT-X-STREAM-INF:BANDWIDTH=1\r\nv.m3u8\r\n', base).variant, 'https://a.example/x/v.m3u8');
  assert.deepEqual(playlist('#EXT-X-MEDIA-SEQUENCE:7\n#EXTINF:8,\na.aac\n', base).segments, [{ url: 'https://a.example/x/a.aac', number: 7 }]);
});

test('search words, history and favorites', () => {
  assert.equal(searchWords('A - B (Radio Edit) [x]'), 'A B');
  const a = { song: 'x', station: 's' };
  assert.deepEqual(heard([a], { ...a }), [a]);
  const full = Array.from({ length: 200 }, (_, i) => ({ song: `${i}`, station: 's' }));
  assert.deepEqual(heard(full, { song: 'y', station: 's' }).map((h) => h.song).slice(198), ['199', 'y']);
  // Another station played in between: only the new copy stays, with what was known.
  const b = { song: 'y', station: 's' };
  assert.deepEqual(heard([{ ...a, facts: 'Pop' }, b], { song: 'X ', station: 't' }), [b, { song: 'X ', station: 't', facts: 'Pop' }]);
  assert.deepEqual(toggled([a], a), []);
  assert.deepEqual(toggled([], a), [a]);
});
