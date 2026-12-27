import assert from 'node:assert/strict';
import test from 'node:test';
import { directory, discoverStations } from './net.js';

const station = (name, tags = '') => ({ name, url_resolved: 'https://example.org/' + name, tags });
const net = directory((name, url) => ({ name, url }));
const run = (q, history = [], signal = new AbortController().signal, ask = true) =>
  discoverStations(net, q, 'TR', history, signal, ask);

function services(t, { names = [], tags = {}, apple = [], brainz = [] }) {
  const requests = [];
  t.mock.method(globalThis, 'fetch', async (url) => {
    const { hostname, searchParams } = new URL(url);
    requests.push({ hostname, searchParams });
    if (hostname === 'itunes.apple.com') return Response.json({ results: apple });
    if (hostname === 'musicbrainz.org') return brainz === null ? new Response(null, { status: 503 }) : Response.json({ artists: brainz });
    const data = searchParams.has('name') ? names : tags[searchParams.get('tag')] ?? [];
    return data === null ? new Response(null, { status: 503 }) : Response.json(data);
  });
  return requests;
}

test('exact station and focused genre precede substring matches, country is preserved, URLs are unique', async (t) => {
  const exact = station('Jazz');
  const focused = station('Bop', 'jazz');
  const broad = station('Mix', 'a,b,c,d,e,f,g,h,i,j,jazz');
  const requests = services(t, { names: [station('Jazzville'), exact, focused], tags: { jazz: [broad, focused] } });
  const rows = await run('Jazz');
  assert.deepEqual(rows.map((r) => r.station.name), ['Jazz', 'Bop', 'Mix', 'Jazzville']);
  for (const r of requests.filter((r) => r.hostname === 'all.api.radio-browser.info')) {
    assert.equal(r.searchParams.get('countrycode'), 'TR');
  }
});

test('history resolves the exact artist locally and sends neither song nor year', async (t) => {
  const requests = services(t, { tags: { rock: [station('R')] } });
  const rows = await run('İZ', [
    { song: 'iz - Private title', facts: 'Rock · 2008' },
    { song: 'İzmir - Other', facts: 'Pop' },
  ]);
  assert.match(rows[0].detail, /İZ → rock/);
  assert.equal(requests.length, 3);
  assert.ok(requests.every((r) => r.hostname === 'all.api.radio-browser.info' && !r.searchParams.toString().includes('Private')));
});

test('same-name artists with conflicting genres do not generate arbitrary recommendations', async (t) => {
  services(t, { apple: ['Rock', 'Pop'].map((primaryGenreName) => ({ artistName: 'Can', primaryGenreName })),
    tags: { rock: [station('R')], pop: [station('P')] } });
  assert.deepEqual(await run('Can'), []);
});

test('an unrelated artist is ignored and a failed name query does not hide genre matches', async (t) => {
  services(t, { names: null, apple: [{ artistName: 'Canlı', primaryGenreName: 'Rock' }],
    tags: { can: [station('Direct')], rock: [station('R')] } });
  assert.deepEqual((await run('Can')).map((r) => r.station.name), ['Direct']);
});

test('MusicBrainz outage leaves exact iTunes results usable', async (t) => {
  const requests = services(t, { apple: [{ artistName: 'Example', primaryGenreName: 'Jazz' }],
    brainz: null, tags: { jazz: [station('Mix', 'a,b,c,d,e,f,g,h,i,j,jazz'), station('Blue', 'jazz')] } });
  t.mock.method(performance, 'now', () => 1000000);
  assert.equal((await run('Example'))[0].station.name, 'Blue');
  assert.ok(requests.some((r) => r.hostname === 'musicbrainz.org'));
});

test('a near genre of the other catalogue does not count as a disagreement', async (t) => {
  t.mock.method(performance, 'now', () => 1500000);
  services(t, { apple: [{ artistName: 'Example', primaryGenreName: 'Alternative' }],
    brainz: [{ name: 'Example', tags: [{ name: 'alternative rock', count: 4 }] }], tags: { alternative: [station('Alt', 'alternative')] } });
  assert.deepEqual((await run('Example')).map((r) => r.station.name), ['Alt']);
});

test('MusicBrainz uses positive tags and respects a directory cancellation', async (t) => {
  t.mock.method(performance, 'now', () => 2000000);
  services(t, { brainz: [{ name: 'Example', tags: [{ name: 'folk', count: 3 }, { name: 'pop', count: -1 }] }],
    tags: { folk: [station('F')], pop: [station('P')] } });
  assert.deepEqual((await run('Example')).map((r) => r.station.name), ['F']);
  await assert.rejects(run('Example', [], AbortSignal.abort()), { name: 'AbortError' });
});

test('with song facts switched off a search stays with the station directory', async (t) => {
  const requests = services(t, { apple: [{ artistName: 'Example', primaryGenreName: 'Jazz' }], tags: { jazz: [station('Blue', 'jazz')] } });
  assert.deepEqual(await run('Example', [], undefined, false), []);
  assert.ok(requests.every((r) => r.hostname === 'all.api.radio-browser.info'));
});
