// Pure parts of the web app, tested by logic.test.mjs.

/** An HTTPS page cannot play http://; the same server is tried over https. The list is untouched. */
export const playable = (url) => url.replace(/^http:\/\/([^/]+?)(:80)?(?=\/|$)/, 'https://$1');

/** Triton's mount name for a StreamTheWorld address, or null. */
export function tritonMount(url) {
  const u = new URL(url);
  if (!u.hostname.endsWith('.streamtheworld.com')) return null;
  const mount = u.pathname.split('/').pop().replace(/\.(mp3|aac)$/i, '').replace(/_SC$/, '');
  return /^[\w-]+$/.test(mount) ? mount : null;
}

/** Where a station publishes what it played: its kind and the address to ask; null for most. */
export function songSource(url) {
  const { hostname, pathname } = new URL(url);
  const mount = tritonMount(url);
  if (mount) return { kind: 'triton', ask: `https://np.tritondigital.com/public/nowplaying?mountName=${mount}&numberToFetch=30&eventType=track` };
  const channel = hostname.endsWith('.somafm.com') && pathname.match(/^\/([a-z0-9]+)-\d/)?.[1];
  if (channel) return { kind: 'soma', ask: `https://somafm.com/songs/${channel}.json` };
  if (hostname === 'eksenwmp.radyotvonline.com' || (hostname.endsWith('.radyotvonline.net') && pathname.startsWith('/radyoeksen/'))) {
    return { kind: 'eksen', ask: 'https://radioeksen.com/umbraco/api/EksenApi/GetLast10Songs' };
  }
  return null;
}

/** The songs of such an answer, the newest first, with the second each began. `now` is in seconds too. */
export function playedSongs(kind, text, now) {
  let all;
  if (kind === 'triton') {
    const of = (item, name) => item.match(new RegExp(`name="${name}"><!\\[CDATA\\[(.*?)\\]\\]>`, 's'))?.[1];
    all = text.split('<nowplaying-info ').slice(1)
      .map((item) => [item.match(/timestamp="(\d+)"/)?.[1], of(item, 'track_artist_name'), of(item, 'cue_title')]);
  } else if (kind === 'soma') {
    all = JSON.parse(text).songs.map((s) => [s.date, s.artist, s.title]);
  } else {
    // Only the hour, in Turkey, which is three hours ahead all year.
    const midnight = Math.floor((now + 10_800) / 86_400) * 86_400 - 10_800;
    all = JSON.parse(text).map((s) => {
      const [, h, m] = /^(\d\d):(\d\d)$/.exec(s.SongTime) ?? [];
      const at = midnight + h * 3600 + m * 60;
      return [at > now + 600 ? at - 86_400 : at, '', s.SongName];
    });
  }
  const tidy = (words) => String(words ?? '').replace(/\p{Cc}/gu, ' ').trim();
  return all.map(([at, artist, title]) => ({ at: Number(at), artist: tidy(artist), title: tidy(title) }))
    .filter((s) => s.at > 0 && s.title)
    .map((s) => ({ at: s.at, song: s.artist ? `${s.artist} - ${s.title}` : s.title }));
}

/** The title inside an ICY metadata block; empty when there is none. */
export function streamTitle(bytes) {
  let text;
  try {
    text = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    text = new TextDecoder('windows-1254').decode(bytes);
  }
  const found = text.replace(/\0+$/, '').match(/StreamTitle='(.*?)(';|'?$)/s);
  const title = (found?.[1] ?? '').replaceAll('\t', ' - ').replace(/\p{Cc}/gu, ' ').trim();
  return title === '-' ? '' : title;
}

/** A playlist's first variant, or its numbered segments. */
export function playlist(text, base) {
  const first = Number(text.match(/#EXT-X-MEDIA-SEQUENCE:(\d+)/)?.[1] ?? 0);
  const urls = text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line && !line.startsWith('#'))
    .map((line) => new URL(line, base).href);
  return {
    variant: text.includes('#EXT-X-STREAM-INF') ? urls[0] : null,
    segments: urls.map((url, i) => ({ url, number: first + i })),
  };
}

/** "Artist - Title" as a search wants it: without bracketed extras and the dash. */
export const searchWords = (song) =>
  song.replace(/\([^)]*\)|\[[^\]]*\]/g, ' ').replaceAll(' - ', ' ').replace(/\s+/g, ' ').trim() || song;

/** What makes two titles the same song: stations differ in capitals and spaces. */
export const normalize = (text) => text.normalize('NFC').replaceAll('İ', 'i').toLowerCase().replace(/\p{White_Space}+/gu, ' ').replace(/^ | $/g, '');

/** The history with a song added: oldest first, a song heard again only once, the last 200. */
export function heard(all, entry) {
  const last = all.at(-1);
  if (last?.song === entry.song && last.station === entry.station) return all;
  // Copies written by older versions go too.
  const seen = new Set();
  const known = all.findLast((h) => normalize(h.song) === normalize(entry.song));
  return [...all, { ...known, ...entry }].reverse().filter((h) => !seen.has(normalize(h.song)) && seen.add(normalize(h.song))).reverse().slice(-200);
}

/** The favorites with the song added, or taken out; a song is in them once. */
export function toggled(all, entry) {
  const rest = all.filter((f) => f.song !== entry.song);
  return rest.length < all.length ? rest : [...all, entry];
}

// A fragment keeps the title out of HTTP requests and the service worker cache.
function validTitle(text) {
  return text && text.length <= 512 && text.trim() && !/[\p{Cc}\u202a-\u202e\u2066-\u2069\ufffd]/u.test(text);
}

export function shareLink(page, kind, text, webOnly) {
  const url = new URL(page);
  if (!validTitle(text) || !['song', 'station'].includes(kind)) return '';
  if (url.protocol !== 'https:' && !(url.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname))) return '';
  url.username = url.password = '';
  url.search = webOnly ? '?web=1' : '';
  url.hash = new URLSearchParams([[kind, text.trim()]]).toString();
  return url.href;
}

/** The words that go with a card: the song, where it was heard, and the link itself. */
export function caption(kind, text, station, link) {
  const heard = kind === 'song' && validTitle(station) && `📻 ${station.trim()}`;
  return [`${kind === 'song' ? '🎵' : '📻'} ${text.trim()}`, heard, link].filter(Boolean).join('\n');
}

export function sharedItem(hash) {
  if (!/^#(station|song)=/.test(hash)) return null;
  const params = new URLSearchParams(hash.slice(1));
  const [kind, text] = params.entries().next().value;
  return params.size === 1 && validTitle(text) ? { kind, text: text.trim() } : null;
}

/**
 * What opens the item in the installed app, "" where a browser has no way to ask (ADR-0012). On
 * Android the system does it before the page is seen; this is for the browsers that keep the link.
 */
export function appLink(platform, kind, text) {
  const hash = `#${new URLSearchParams([[kind, text]])}`;
  const page = 'kalkanozgur.github.io/radiolet/';
  if (platform === 'Windows') return `radiolet:${hash}`;
  // Without the app the browser comes back here and stays.
  const back = encodeURIComponent(`https://${page}?web=1${hash}`);
  return platform === 'Android' ? `intent://${page}${hash}#Intent;scheme=https;package=io.github.kalkanozgur.radiolet;S.browser_fallback_url=${back};end` : '';
}

/** The songs the Windows or Android app hands over for the playlist, one a line. */
export function sharedFavorites(hash) {
  const params = new URLSearchParams(hash.slice(1));
  const songs = (params.get('favorites') ?? '').split('\n').filter(Boolean);
  return params.size === 1 && songs.every(validTitle) ? songs : [];
}
