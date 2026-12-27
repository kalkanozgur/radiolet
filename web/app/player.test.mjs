import assert from 'node:assert/strict';
import test from 'node:test';
import { createPlayer } from './player.js';

test('only uninterrupted playback counts as a quick skip and minutes stay with their station', (t) => {
  let now = 0;
  t.mock.method(Date, 'now', () => now);
  t.mock.method(performance, 'now', () => now);
  t.mock.method(globalThis, 'setInterval', () => {});
  globalThis.document = new EventTarget();
  globalThis.addEventListener = () => {};
  t.after(() => {
    delete globalThis.document;
    delete globalThis.addEventListener;
  });
  const audio = Object.assign(new EventTarget(), { play: async () => {}, pause() {} });
  const minutes = [];
  const player = createPlayer(audio, { changed() {}, cancelDiscovery() {}, minute: (url) => minutes.push(url) });
  const fire = (type) => audio.dispatchEvent(new Event(type));
  const advance = (seconds) => {
    for (let i = 0; i < seconds; i++) {
      now += 1000;
      fire('timeupdate');
    }
  };
  player.play({ url: 'https://example.org/a.m3u8' });
  advance(5);
  assert.equal(player.quickSkip(), false);
  fire('playing');
  advance(3);
  assert.equal(player.quickSkip(), true);
  fire('waiting');
  fire('playing');
  advance(47);
  player.play({ url: 'https://example.org/b.m3u8' });
  fire('playing');
  advance(10);
  assert.deepEqual(minutes, []);
  advance(10);
  assert.equal(player.quickSkip(), false);
  advance(40);
  assert.deepEqual(minutes, ['https://example.org/b.m3u8']);
  assert.equal(player.quickSkip(), false);
  player.play({ url: 'https://example.org/c.m3u8' });
  fire('playing');
  advance(4);
  fire('waiting');
  fire('playing');
  advance(4);
  assert.equal(player.quickSkip(), false);
  player.stop();
});
