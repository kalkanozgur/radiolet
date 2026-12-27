import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { EN, setLanguage, t } from './i18n.js';

const read = (name) => readFileSync(new URL(name, import.meta.url), 'utf8');

test('every text of the page and the script has its English', () => {
  const used = [
    ...read('spotify-ui.js').matchAll(/\bt\('([^']+)'/g),
    ...read('app.js').matchAll(/\bt\('([^']+)'/g),
    ...read('index.html').matchAll(/(?:aria-label|placeholder)="([^"]+)"/g),
    ...read('index.html').matchAll(/<(?:button|p|h1|h2|span|strong)\b[^>]*>([^<\n]+)<\//g),
  ].map((m) => m[1]);
  assert.ok(used.length > 60);
  assert.deepEqual(used.filter((text) => text !== 'RadioLet' && !(text in EN)), []);
});

test('the language follows the choice, else the browser', () => {
  assert.equal(setLanguage('', 'de-DE'), 'en');
  assert.equal(t('{} silinsin mi?', '$& FM'), 'Delete $& FM?');
  assert.equal(setLanguage('tr', 'en-US'), 'tr');
  assert.equal(t('Sil'), 'Sil');
});

test('About shows the version of the release', () => {
  const [, version] = read('../../software/Cargo.toml').match(/^version = "(.+)"$/m);
  assert.ok(read('index.html').includes(`<b id="version">${version}</b>`));
});
