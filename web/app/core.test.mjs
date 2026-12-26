import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { load } from './core.js';

test('the Windows list code answers through WebAssembly', async () => {
  const core = await load(readFile(new URL('core.wasm', import.meta.url)));
  assert.equal(core.parse(core.defaults()).length, 9);
  const text = core.add('# baş\r\n', 'Ağ FM', 'https://a.example/x');
  assert.deepEqual(core.parse(text), [{ name: 'Ağ FM', url: 'https://a.example/x' }]);
  assert.equal(core.add(text, 'B', 'https://a.example/x'), null);
  assert.equal(core.add(text, 'B', 'file:///x'), null);
  assert.equal(core.remove(text, core.parse(text)[0]), '# baş\r\n');
  assert.equal(core.isName('SÜPER FM', 'Süper FM'), true);
});
