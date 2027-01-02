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

test('station groups follow the shared examples', async () => {
  const core = await load(readFile(new URL('core.wasm', import.meta.url)));
  const source = '\uFEFF# @group: A\r\n# @group: B';
  assert.equal(core.moveGroup(source, 'B', true), '\uFEFF# @group: B\r\n# @group: A\r\n');
  assert.equal(core.moveGroup(source, '', false), null);
  const cases = (await readFile(new URL('../../testdata/stations-edit.txt', import.meta.url), 'utf8')).replaceAll('\r', '').split(/^= /m).slice(1);
  assert.equal(cases.length, 24);
  for (const one of cases) {
    const [name, ...lines] = one.split('\n');
    const marked = (mark) => lines.filter((l) => l.startsWith(mark)).map((l) => l.slice(2));
    // A bare "<" or ">" is an empty line.
    const text = (mark) => lines.filter((l) => l === mark || l.startsWith(`${mark} `)).map((l) => `${l.slice(2)}\n`).join('');
    const before = text('<');
    const [op, ...rest] = marked('! ')[0].split(' ');
    if (op === 'groups') {
      const shown = core.groups(before).map((g) => `${g.name}: ${g.stations.map((s) => s.name).join(', ')}`);
      assert.deepEqual(shown.map((s) => s.trim()), marked('> ').map((s) => s.trim()), name);
      continue;
    }
    const station = core.parse(before).find((s) => s.url === rest[0]);
    const after = {
      remove: () => core.remove(before, station),
      rename: () => core.replace(before, station, rest.slice(1).join(' '), station.url),
      up: () => core.up(before, station),
      down: () => core.down(before, station),
      add: () => core.add(before, rest[1], rest[0]),
      put: () => core.add(before, 'Yeni', rest[0], rest[1]),
      move: () => core.move(before, station, rest.slice(1).join(' ')),
      'move-group': () => core.moveGroup(before, rest.slice(1).join(' '), rest[0] === 'up'),
      'rename-group': () => core.renameGroup(before, rest[0], rest.slice(1).join(' ')),
      'delete-group': () => core.withoutGroup(before, rest.join(' ')),
    }[op]();
    assert.equal(after ?? before, text('>'), name);
  }
});
