import assert from 'node:assert/strict';
import test from 'node:test';
import { shareLink, sharedItem } from './logic.js';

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
