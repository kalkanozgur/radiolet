import assert from 'node:assert/strict';
import test from 'node:test';
import { wrapped } from './card.js';
import { caption } from './logic.js';

test('words wrap, and what is too much ends in dots', () => {
  const fits = (words) => words.length <= 10;
  assert.deepEqual(wrapped('one two three four', 3, fits), ['one two', 'three four']);
  assert.deepEqual(wrapped('one two three four five', 2, fits), ['one two', 'three fou…']);
  assert.deepEqual(wrapped('Donaudampfschiff', 3, fits), ['Donaudamp…']);
  assert.deepEqual(wrapped('  one  ', 1, fits), ['one']);
});

test('the words with a card name the song, the station and the link', () => {
  assert.equal(caption('song', 'A - B', 'Radyo', 'https://x/#song=A'), '🎵 A - B\n📻 Radyo\nhttps://x/#song=A');
  assert.equal(caption('song', 'A - B', '', 'https://x/'), '🎵 A - B\nhttps://x/');
  assert.equal(caption('station', 'Radyo', 'Radyo', 'https://x/'), '📻 Radyo\nhttps://x/');
});
