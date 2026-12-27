import assert from 'node:assert/strict';
import test from 'node:test';
import { directory, discoverStations, findFacts, likeliest, match, mayAsk } from './net.js';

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

test('a private address is not sent, not even to ask for its genre or logo', async (t) => {
  for (const url of [
    'https://radio.example.com/live',
    'http://46.20.3.204:80/',
    'http://172.40.1.1/a',
    'https://home.example.com/x',
  ]) assert.ok(mayAsk(url), url);
  const asked = [];
  t.mock.method(globalThis, 'fetch', async (url) => (asked.push(String(url)), new Response('[]')));
  const net = directory(() => null);
  for (const url of [
    'https://radio.example.com/live?token=abc',
    'https://user:pass@radio.example.com/live',
    'https://radio.example.com/live#key',
    'http://192.168.1.20:8000/radio',
    'http://10.0.0.5/a',
    'http://127.0.0.1/a',
    'http://172.16.0.9/a',
    'http://172.31.0.9/a',
    'http://nas:8000/radio',
    'http://nas.LOCAL/radio',
    'http://[fe80::1]:8000/a',
    'not an address',
  ]) {
    assert.ok(!mayAsk(url), url);
    await net.describe({ name: 'Mine', url }, 'TR');
    await net.logo({ name: 'Mine', url });
  }
  assert.ok(asked.length && asked.every((url) => url.includes('name=Mine') && !url.includes('byurl')), asked.join('\n'));
  asked.length = 0;
  await net.logo({ name: 'Open', url: 'https://radio.example.com/live' });
  assert.ok(asked[0].includes('byurl'));
});

const recording = (artist, title, date = '2001-07-05', releases = []) =>
  ({ title, 'first-release-date': date, 'artist-credit': [{ name: artist, artist: { id: 'artist' } }], releases });
const release = (id, date = '', kinds = [], type = 'Album') =>
  ({ status: 'Official', date, 'release-group': { id, 'primary-type': type, 'secondary-types': kinds } });

test('the cover is of the song asked for', () => {
  for (const [song, artist, title] of [
    ['Alessi - London (Radio Edit)', 'Alessi Brothers', 'London'],
    ['ISIN KARACA - Yetinmeyi Bilir Misin', 'Işın Karaca', 'Yetinmeyi Bilir misin?'],
    ['Duman feat. Someone - Halo ft. Other - Live', 'Duman', 'Halo'],
    ['Kuzu Kuzu - Tarkan', 'Tarkan', 'Kuzu Kuzu'],
  ]) assert.ok(match(song, [recording(artist, title)]), song);
  for (const [song, artist, title] of [
    ['Athena - Ben Böyleyim', 'Athena Ensemble', 'Ben'],
    ['Işın Karaca - Yetinmeyi Bilir Misin', 'Kâni Karaca', 'Yetinmeyi Bilir Misin'],
    ['Winston Wright - Any Day Now', 'Elvis Presley', 'Any Day Now'],
    ['Haberler', 'Haberler', 'Haberler'],
  ]) assert.equal(match(song, [recording(artist, title)]), null, song);
});

test('the artist\'s own first album gives the cover', () => {
  const live = recording('A', 'B', '1999', [release('live', '1998', ['Live']), release('best', '1997', ['Compilation'])]);
  const first = recording('A', 'B', '1984-02', [release('again', '2009'), release('undated'), release('first', '1984'), release('single', '1983', [], 'Single')]);
  assert.deepEqual(match('A - B', [live, first, live]), { artist: 'artist', year: '1984', albums: ['first', 'again', 'undated', 'single', 'live', 'best'] });
  assert.equal(likeliest([{ name: 'grunge', count: 2 }, { name: 'electronic', count: 2 }]), 'electronic');
  assert.equal(likeliest([]), '');
});

test('a full service is asked again, and no longer once another song plays', async (t) => {
  let now = 3_000_000;
  t.mock.method(performance, 'now', () => (now += 2000));
  const asked = [];
  let refusals = 2;
  t.mock.method(globalThis, 'fetch', async (address, { method } = {}) => {
    const url = new URL(address);
    asked.push(url.hostname + url.pathname);
    if (method === 'HEAD') return new Response(null, { status: url.pathname.includes('second') ? 200 : 404 });
    if (refusals-- > 0) return new Response(null, { status: 503 });
    return Response.json(url.pathname.endsWith('/recording')
      ? { recordings: [recording('A', 'B', '1984', [release('first', '1984'), release('second', '1985')])] }
      : { genres: [{ name: 'new wave', count: 3 }] });
  });
  const shown = [];
  await findFacts('A - B', () => true, (more) => shown.push(more));
  const cover = 'https://coverartarchive.org/release-group/second/front-250';
  assert.deepEqual(shown, [{ cover, facts: '1984' }, { cover, facts: 'New wave · 1984' }]);
  assert.equal(asked.filter((one) => one.endsWith('/recording')).length, 3);
  asked.length = 0;
  await assert.rejects(findFacts('A - B', () => false, () => {}));
  assert.equal(asked.length, 0);
});
