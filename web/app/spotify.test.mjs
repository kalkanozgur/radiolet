import assert from 'node:assert/strict';
import test from 'node:test';
import { authorization, exchange, match, spotify } from './spotify.js';

const client = 'a'.repeat(32);
const redirect = 'http://127.0.0.1:18741/spotify-callback.html';
const signal = new AbortController().signal;
const id = 'b'.repeat(22);
const uri = (n) => 'spotify:track:' + String(n).padStart(22, '0');
const track = { uri: uri(1), name: 'İz', artists: [{ name: 'Çağrı' }] };

test('PKCE binds the reply to one browser attempt and requires private playlist permission', async (t) => {
  await assert.rejects(authorization(client, 'http://localhost/'), /origin/);
  const auth = await authorization(client, redirect);
  const params = new URL(auth.url).searchParams;
  assert.equal(params.get('scope'), 'playlist-modify-private');
  assert.equal(params.get('redirect_uri'), redirect);
  const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(auth.verifier));
  assert.equal(params.get('code_challenge'), Buffer.from(hash).toString('base64url'));
  assert.equal(params.get('state'), auth.state);
  assert.equal(auth.state.length, 43);
  const request = t.mock.method(globalThis, 'fetch', async (url, { body }) => {
    assert.equal(url, 'https://accounts.spotify.com/api/token');
    assert.equal(body.get('code_verifier'), auth.verifier);
    assert.equal(body.has('client_secret'), false);
    return Response.json({ access_token: 'test', scope: params.get('scope') });
  });
  const reply = { state: auth.state, code: 'code' };
  await assert.rejects(exchange(auth, { ...reply, state: 'wrong' }, signal), /denied/);
  assert.equal(request.mock.callCount(), 0);
  assert.equal(await exchange(auth, reply, signal), 'test');
  params.set('scope', '');
  await assert.rejects(exchange(auth, reply, signal), /denied/);
});

test('search only preselects a unique artist and title match', async (t) => {
  const song = 'Çağrı - iz';
  t.mock.method(globalThis, 'fetch', async (url, options) => {
    assert.equal(options.method, 'GET');
    assert.equal(new URL(url).searchParams.get('q'), 'Çağrı iz');
    return Response.json({ tracks: { items: [null, track, { ...track, artists: [null] }] } });
  });
  assert.deepEqual(await spotify('test', signal).search(song), { tracks: [track], selected: track.uri });
  assert.equal(match(song, [track, { ...track, uri: uri(2) }]).selected, '');
  assert.equal(match(song, [{ ...track, name: 'İz (Live)' }]).selected, '');
  assert.equal(match(song, [{ ...track, is_playable: false }]).selected, '');
  assert.equal(match('iz', [track]).selected, '');
});

test('private playlist uses unique batches and reports partial writes without retrying', async (t) => {
  const calls = [];
  t.mock.method(globalThis, 'fetch', async (url, options) => {
    assert.equal(options.method, 'POST');
    calls.push([new URL(url).pathname, JSON.parse(options.body)]);
    if (calls.length === 3) return new Response(null, { status: 429, headers: { 'Retry-After': '12' } });
    return Response.json({ id });
  });
  const api = spotify('test', signal);
  await assert.rejects(api.create('name', ['']), /selection/);
  await assert.rejects(api.create('name', ['spotify:track:bad']), /selection/);
  const all = Array.from({ length: 101 }, (_, i) => uri(i));
  const progress = [];
  await assert.rejects(api.create(' name ', [...all, all[0], ''], (...args) => progress.push(args)), { wait: 12 });
  const path = '/v1/playlists/' + id + '/items';
  assert.deepEqual(calls, [['/v1/me/playlists', { name: 'name', public: false }],
    [path, { uris: all.slice(0, 100) }], [path, { uris: all.slice(100) }]]);
  assert.deepEqual(progress, [[id, 0], [id, 100]]);
});
