import assert from 'node:assert/strict';
import { test } from 'node:test';
import { formFor } from './feedback.js';

const answers = (hash) => [...new URL(formFor(hash)).searchParams].filter(([name]) => name.startsWith('entry.')).map(([, value]) => value);

test('the form knows where the message comes from', () => {
  assert.deepEqual(answers('#tv/0.3.1/MiTV-AYFR0'), ['Android TV', '0.3.1 · MiTV-AYFR0']);
  assert.deepEqual(answers('#windows/0.3.0'), ['Windows', '0.3.0']);
});

test('an address made by somebody else only changes the two answers', () => {
  assert.deepEqual(answers(''), []);
  assert.deepEqual(answers('#constructor/a&entry.1=b'), ['a&entry.1=b']);
  assert.equal(new URL(formFor('#//evil.example/')).host, new URL(formFor('')).host);
});
