import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { candidates, create, format, newId, parse, put, rename, take } from './lists.js';

test('the song lists follow the shared examples', () => {
  const cases = readFileSync(new URL('../../testdata/song-lists.txt', import.meta.url), 'utf8').replaceAll('\r', '').split(/^= /m).slice(1);
  assert.equal(cases.length, 14);
  for (const one of cases) {
    const [name, ...lines] = one.split('\n');
    const marked = (mark) => lines.filter((l) => l.startsWith(mark)).map((l) => l.slice(2));
    let all = parse(marked('< ').join('\n'));
    const [op, id, ...fields] = marked('! ')[0].split('\t');
    const list = all.find((l) => l.id === id);
    if (op === 'new') create(all, id, fields[0]);
    else if (op === 'rename') rename(list, fields[0]);
    else if (op === 'delete') all = all.filter((l) => l !== list);
    else if (op === 'put') put(list, { when: fields[0], station: fields[1], song: fields[2], facts: fields[3] });
    else if (op === 'take') take(list, fields[0]);
    else assert.equal(op, 'read');
    assert.equal(format(all), marked('> ').map((l) => `${l}\n`).join(''), name);
  }
  assert.match(newId(), /^[0-9a-f]{16}$/);
});

test('the picker excludes members and merges repeated songs newest first', () => {
  const history = [{ song: 'A', when: '1', cover: 'image' }, { song: 'B', when: '2' }, { song: 'C', when: '3' }];
  assert.deepEqual(candidates({ songs: [history[1]] }, history, [{ song: 'a', when: '4' }]),
    [{ song: 'a', when: '4', cover: 'image' }, history[2]]);
});
