import assert from 'node:assert/strict';
import test from 'node:test';
import { appLink, shareLink, sharedFavorites, sharedItem } from './logic.js';

test('share only the selected name and web preference, preserving the installation path', () => {
  const page = 'https://example.org/app/?tv=1&code=private#history';
  for (const kind of ['song', 'station']) {
    for (const web of [false, true]) {
      const text = 'Özgür + Şarkı & #1 / % = 🎶';
      const link = new URL(shareLink(page, kind, text, web));
      assert.deepEqual(sharedItem(link.hash), { kind, text });
      link.hash = '';
      assert.equal(link.href, 'https://example.org/app/' + (web ? '?web=1' : ''));
    }
  }
});

test('reject ambiguous, oversized and misleading links without touching normal navigation', () => {
  for (const hash of ['#history', '#search', '#song=', '#station=+', '#song=a&station=b',
    '#song=a&song=b', '#station=a%0Ab', '#song=%E2%80%AE', '#song=%FF', '#song=' + 'x'.repeat(513)]) {
    assert.equal(sharedItem(hash), null);
  }
  assert.equal(shareLink('http://example.org/', 'song', 'X'), '');
  assert.equal(shareLink('https://example.org/', 'url', 'X'), '');
  assert.equal(shareLink('http://127.0.0.1:18741/#search', 'station', 'FM'), 'http://127.0.0.1:18741/#station=FM');
});

test('take over the favorites of the other apps, and nothing misleading', () => {
  // As Android and as Windows write them.
  for (const hash of ['#favorites=A%26B+-+%C3%87%2B1%0AC+-+D', '#favorites=A%26B%20-%20%C3%87%2B1%0AC%20-%20D']) {
    assert.deepEqual(sharedFavorites(hash), ['A&B - Ç+1', 'C - D']);
  }
  for (const hash of ['#favorites=', '#favorites=a&song=b', '#favorites=a%0A%E2%80%AEb', '#favorites=' + 'x'.repeat(513), '#song=a']) {
    assert.deepEqual(sharedFavorites(hash), []);
  }
});

test('the app is asked for with the same words, only where the browser can', () => {
  assert.equal(appLink('Windows', 'song', 'A & B - #1'), 'radiolet:#song=A+%26+B+-+%231');
  const android = appLink('Android', 'station', 'Radyo A');
  assert.match(android, /^intent:\/\/kalkanozgur\.github\.io\/radiolet\/#station=Radyo\+A#Intent;scheme=https;package=[a-z.]+;S\.browser_fallback_url=/);
  assert.equal(decodeURIComponent(/fallback_url=([^;]+);end$/.exec(android)[1]), 'https://kalkanozgur.github.io/radiolet/?web=1#station=Radyo+A');
  assert.equal(appLink('macOS', 'song', 'A'), '');
  assert.equal(appLink(undefined, 'song', 'A'), '');
});
