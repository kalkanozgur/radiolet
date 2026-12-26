const accounts = 'https://accounts.spotify.com';
const scope = 'playlist-modify-private';
const base64url = (bytes) => btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
const random = () => base64url(crypto.getRandomValues(new Uint8Array(32)));

export async function authorization(clientId, redirect) {
  if (!/^[a-f0-9]{32}$/i.test(clientId)) throw new Error('client');
  const url = new URL(redirect);
  if (url.protocol !== 'https:' && !(url.protocol === 'http:' && ['127.0.0.1', '[::1]'].includes(url.hostname))) throw new Error('origin');
  const verifier = random();
  const state = random();
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier));
  const params = new URLSearchParams({
    response_type: 'code', client_id: clientId, redirect_uri: redirect, scope, state,
    code_challenge_method: 'S256', code_challenge: base64url(new Uint8Array(digest)),
  });
  return { url: accounts + '/authorize?' + params, state, verifier, clientId, redirect };
}

async function request(url, options, signal) {
  const response = await fetch(url, { ...options, redirect: 'error', cache: 'no-store', referrerPolicy: 'no-referrer',
    signal: AbortSignal.any([signal, AbortSignal.timeout(20000)]) });
  if (!response.ok) {
    const error = new Error(String(response.status));
    if (response.status === 429) error.wait = Math.max(1, Number(response.headers.get('Retry-After')) || 30);
    throw error;
  }
  return response.json();
}

export async function exchange(auth, reply, signal) {
  if (!reply.code || reply.state !== auth.state || reply.error) throw new Error('denied');
  const body = new URLSearchParams({ grant_type: 'authorization_code', client_id: auth.clientId,
    code: reply.code, redirect_uri: auth.redirect, code_verifier: auth.verifier });
  const data = await request(accounts + '/api/token', { method: 'POST', body }, signal);
  if (!data.access_token || !data.scope?.split(' ').includes(scope)) throw new Error('denied');
  return data.access_token;
}

const normalize = (s) => s.normalize('NFC').replaceAll('İ', 'i').toLowerCase().trim().replace(/\s+/g, ' ');
const validUri = (uri) => typeof uri === 'string' && /^spotify:track:[a-zA-Z0-9]{22}$/.test(uri);

export function match(song, items) {
  const at = song.indexOf(' - ');
  const artist = normalize(song.slice(0, at));
  const title = normalize(song.slice(at + 3));
  const tracks = items.filter((item) => validUri(item?.uri) && item.is_playable !== false &&
    typeof item.name === 'string' && Array.isArray(item.artists) && item.artists.length &&
    item.artists.every((a) => typeof a?.name === 'string'));
  const exact = tracks.filter((track) => at > 0 && normalize(track.name) === title &&
    track.artists.some((a) => normalize(a.name) === artist));
  return { tracks, selected: exact.length === 1 ? exact[0].uri : '' };
}

export function spotify(token, signal) {
  const call = (path, payload) => request('https://api.spotify.com/v1' + path, {
    method: payload ? 'POST' : 'GET',
    headers: { Authorization: 'Bearer ' + token, 'Content-Type': 'application/json' },
    body: payload ? JSON.stringify(payload) : undefined,
  }, signal);
  return {
    async search(song) {
      const terms = song.replace(' - ', ' ').trim().slice(0, 250);
      const data = await call('/search?' + new URLSearchParams({ q: terms, type: 'track', limit: '5' }));
      return match(song, data.tracks.items);
    },
    async create(name, selection, progress) {
      const uris = [...new Set(selection.filter(Boolean))];
      if (!name.trim() || !uris.length || !uris.every(validUri)) throw new Error('selection');
      const { id } = await call('/me/playlists', { name: name.trim(), public: false });
      if (!/^[a-zA-Z0-9]{22}$/.test(id)) throw new Error('playlist');
      progress(id, 0);
      for (let i = 0; i < uris.length; i += 100) {
        const batch = uris.slice(i, i + 100);
        await call('/playlists/' + id + '/items', { uris: batch });
        progress(id, i + batch.length);
      }
    },
  };
}
