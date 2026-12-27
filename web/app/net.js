// radio-browser.info, MusicBrainz and iTunes, as the Android app's Net.kt and Art.kt ask them.
import { normalize, searchWords } from './logic.js';
import { STYLES, info } from './suggest.js';

const DIRECTORY = 'https://all.api.radio-browser.info/json/stations/';
const SEARCH = `${DIRECTORY}search?hidebroken=true&order=clickcount&reverse=true&limit=`;
const e = encodeURIComponent;
const TAG_LIMIT = 40;

const AT_HOME = /^(10|127|192\.168|169\.254|172\.(1[6-9]|2\d|3[01]))\.|\.(local|lan|home|internal)$/;

/**
 * Whether the directory may be asked about a stream by its address: not when that has a password or
 * a key in it, nor when it leads into a home network. The same rule as in net.rs and Net.kt.
 * shortcut: a key inside the path looks like any other path, ask by name alone if that matters.
 */
export function mayAsk(url) {
  const host = (url.split('/')[2] ?? '').split(':')[0].toLowerCase();
  return host.includes('.') && !AT_HOME.test(host) && !/[?#@]/.test(url);
}

async function json(url, signal = AbortSignal.timeout(10_000)) {
  const answer = await fetch(url, { signal });
  if (!answer.ok) throw new Error(`HTTP ${answer.status}`);
  return answer.json();
}

/** `clean` gives the station the list would store for a name and address, or null. */
export function directory(clean) {
  async function found(url, signal) {
    const seen = new Set();
    return (await json(url, signal)).flatMap((item) => {
      const station = clean(item.name ?? '', item.url_resolved ?? '');
      if (!station || seen.has(station.url)) return [];
      seen.add(station.url);
      const tags = String(item.tags ?? '');
      const known = info(item.countrycode, tags);
      const rate = item.bitrate || 0;
      const detail = [known.country, known.tags.slice(0, 3).join(', '), rate ? `${rate} kbps` : ''].filter(Boolean).join(' · ');
      return [{ station, info: known, tags, rate, detail, language: String(item.language ?? ''), clicks: item.clickcount || 0 }];
    });
  }
  const within = (country) => (country ? `&countrycode=${e(country)}` : '');
  const byName = (station, limit) => `${SEARCH}${limit}&nameExact=true&name=${e(station.name)}`;

  return {
    /** By name, everywhere or in one country. */
    search: (query, country, signal) => found(`${SEARCH}100&name=${e(query)}${within(country)}`, signal),
    popular: (country, signal) => found(`${SEARCH}40${within(country)}`, signal),
    /** The most played stations of a genre, in a country or in English anywhere. */
    tagged: (tag, country, signal) =>
      found(`${SEARCH}${TAG_LIMIT}&tagExact=true&tag=${e(tag)}${country === null ? '&language=english' : within(country)}`, signal),
    async describe(station, country, signal) {
      const pick = (all) => (all.find((f) => f.info.tags.length) ?? all[0])?.info;
      const listed = mayAsk(station.url) ? pick(await found(`${DIRECTORY}byurl?url=${e(station.url)}`, signal)) : null;
      return listed ?? pick(await found(byName(station, 40) + within(country), signal)) ?? null;
    },
    /** The station's logo address, by its stream address or else its exact name; '' for none. */
    async logo(station) {
      const first = async (url) => (await json(url)).map((s) => s.favicon).find((f) => f?.startsWith('https://'));
      const listed = mayAsk(station.url) ? await first(`${DIRECTORY}byurl?url=${e(station.url)}`) : null;
      return listed ?? (await first(byName(station, 10))) ?? '';
    },
  };
}

// Do not merge unrelated artists with the same name. Only shared tags survive ambiguity.
function sharedGenres(rows, wanted, nameOf, tagsOf) {
  const matches = rows.filter((r) => typeof nameOf(r) === 'string' && normalize(nameOf(r)) === wanted);
  const groups = matches.map((row) => tagsOf(row).filter((v) => typeof v === 'string')
    .map(normalize).filter((v) => /\p{L}/u.test(v) && v.length <= 48 && !/[\p{Cc},]/u.test(v)));
  return (groups[0] ?? []).filter((tag) => groups.every((group) => group.includes(tag)));
}

/** When MusicBrainz may be asked next: it takes one question a second from an address. */
let turn = 0;

/** When the service is full it refuses most questions, so it is asked up to `tries` times, as long as the answer is `wanted`. */
async function askBrainz(path, { tries = 1, wanted = () => true, signal } = {}) {
  for (let i = 0; i < tries; i++) {
    const at = Math.max(performance.now(), turn);
    turn = at + 1100;
    await new Promise((done) => setTimeout(done, Math.max(0, at - performance.now())));
    signal?.throwIfAborted();
    if (!wanted()) break;
    const answer = await fetch(`https://musicbrainz.org/ws/2/${path}&fmt=json`, { signal: signal ?? AbortSignal.timeout(10_000) });
    if (answer.ok) return answer.json();
    if (answer.status !== 503) break;
  }
  throw new Error('No answer from MusicBrainz');
}

async function artistGenres(query, history, signal, ask) {
  const wanted = normalize(query);
  const local = history.filter((r) => typeof r?.song === 'string' && r.song.includes(' - ') && typeof r.facts === 'string');
  const known = sharedGenres(local, wanted, (r) => r.song.split(' - ')[0], (r) => [r.facts.split(' · ')[0]]);
  if (known.length || !ask) return known;
  const short = AbortSignal.any([signal, AbortSignal.timeout(4000)]);
  const apple = json(`https://itunes.apple.com/search?media=music&entity=musicArtist&limit=20&term=${e(query)}`, short)
    .then(({ results }) => sharedGenres(results, wanted, (r) => r?.artistName, (r) => [r.primaryGenreName]));
  const phrase = query.replace(/["\\]/g, '\\$&');
  const [itunes, brainz] = await Promise.allSettled([
    apple,
    askBrainz(`artist?limit=10&query=${e(`artist:"${phrase}"`)}`, { tries: 4, signal: short })
      .then(({ artists }) => sharedGenres(artists, wanted, (r) => r?.name, (r) =>
        (r.tags ?? []).filter((tag) => tag?.count > 0).sort((a, b) => b.count - a.count).map((tag) => tag.name))),
  ]);
  signal.throwIfAborted();
  const primary = itunes.value ?? [];
  const tags = brainz.value ?? [];
  if (!primary.length) return tags.slice(0, 2);
  // "Alternative" and "alternative rock" agree.
  return tags.length && !tags.some((tag) => tag.includes(primary[0]) || primary[0].includes(tag)) ? [] : primary;
}

// Preserve directory popularity within each group. Long tag lists give weak evidence.
function focused(rows, tag) {
  const rank = (row) => row.tags.split(',').length > 10 ? 2 : row.info.tags.includes(tag) ? 0 : 1;
  return rows.sort((a, b) => rank(a) - rank(b));
}

/** Explicit search only; `ask` lets the words go to iTunes and MusicBrainz. Show name hits and exact tags before artist-related stations. */
export async function discoverStations(net, query, country, history, signal, ask) {
  const wanted = normalize(query);
  if (!wanted || wanted.length > 120) return [];
  signal.throwIfAborted();
  const [names, direct] = await Promise.allSettled([
    net.search(query, country, signal), net.tagged(wanted, country, signal),
  ]);
  signal.throwIfAborted();
  if (names.status === 'rejected' && direct.status === 'rejected') throw names.reason;
  const byName = names.value ?? [];
  const byTag = focused(direct.value ?? [], wanted);
  const found = [...byName.filter((f) => normalize(f.station.name) === wanted), ...byTag];
  if (!/[:@]/.test(wanted) && byTag.length < TAG_LIMIT) {
    const genres = (await artistGenres(query, history, signal, ask)).filter((tag) => tag !== wanted);
    const related = await Promise.allSettled(genres.map((tag) => net.tagged(tag, country, signal)));
    signal.throwIfAborted();
    for (const [i, result] of related.entries()) {
      for (const row of focused(result.value ?? [], genres[i])) {
        found.push({ ...row, detail: `${query} → ${genres[i]} · ${row.detail}` });
      }
    }
    if (!byName.length && !found.length && related.length && related.every((r) => r.status === 'rejected')) throw related[0].reason;
  }
  const seen = new Set();
  return [...found, ...byName].filter(({ station }) => !seen.has(station.url) && seen.add(station.url));
}

// --- the song on air: the rules of Art.kt ---

export const COVERS = 'https://coverartarchive.org/';

/** Enough while the service refuses four questions of five, as it did when it was measured. */
const TRIES = 12;

const wordsOf = (text) => new Set(
  text.toLowerCase().normalize('NFD').replace(/\p{Mn}/gu, '').replaceAll('ı', 'i').split(/[^\p{L}\p{N}]+/u).filter(Boolean));
const holds = (all, some) => [...some].every((word) => all.has(word));

/** Without guests and what stands in brackets, which only some write. */
const bare = (text) => searchWords(text).replace(/\s(feat|ft)\b.*/i, '');

/** The two names in "Artist - Title"; null when there are none. What follows a second dash is a remark. */
function namesIn(song) {
  const names = song.split(' - ').slice(0, 2).map(bare);
  return names.length > 1 && names.every((name) => wordsOf(name).size) ? names : null;
}

/** The lower, the likelier it has the cover people know: an official album of the artist's own. */
function rank({ status, 'release-group': group, 'artist-credit': by }) {
  const kinds = group['secondary-types'] ?? [];
  const mixed = kinds.includes('Compilation') || by?.some((artist) => artist.name === 'Various Artists');
  return (status === 'Official' ? 0 : 12) + (mixed ? 6 : 0) + (kinds.length ? 3 : 0) + ({ Album: 0, Single: 1, EP: 1 }[group['primary-type']] ?? 2);
}

/**
 * The song among MusicBrainz' recordings, or null: a catalogue this large always finds something. The whole
 * title has to be the same, and one artist's words all among the other's. Some stations write the title first.
 */
export function match(song, recordings) {
  const names = namesIn(song)?.map(wordsOf);
  if (!names) return null;
  const same = ([artist, title]) => recordings.filter((found) => {
    const credit = wordsOf(found['artist-credit'].map((by) => by.name).join(' '));
    const words = wordsOf(bare(found.title));
    return words.size === title.size && holds(words, title) && credit.size && (holds(credit, artist) || holds(artist, credit));
  });
  let found = same(names);
  if (!found.length) found = same(names.reverse());
  if (!found.length) return null;
  const releases = found.flatMap((one) => one.releases ?? []).map((one) => ({ id: one['release-group'].id, rank: rank(one), date: one.date || '9999' }))
    .sort((a, b) => a.rank - b.rank || (a.date < b.date ? -1 : a.date > b.date ? 1 : 0));
  return {
    artist: found[0]['artist-credit'][0].artist.id,
    year: found.map((one) => one['first-release-date']).filter(Boolean).sort()[0]?.slice(0, 4) ?? '',
    albums: [...new Set(releases.map((one) => one.id))],
  };
}

/** The genre most people give an artist, rather one the station directory has too. */
export const likeliest = (genres) =>
  [...genres].sort((a, b) => b.count - a.count || STYLES.includes(b.name) - STYLES.includes(a.name))[0]?.name ?? '';

/** The first of the albums that has a cover in the archive; '' when none has. */
async function coverOf(albums) {
  for (const id of albums.slice(0, 3)) {
    const cover = `${COVERS}release-group/${id}/front-250`;
    const answer = await fetch(cover, { method: 'HEAD', signal: AbortSignal.timeout(10_000) }).catch(() => null);
    if (answer?.ok) return cover;
  }
  return '';
}

/** Gives `show` the cover and year of a song, and its genre once that is known too; it can take a while. */
export async function findFacts(song, wanted, show) {
  const names = namesIn(song)?.map((name) => normalize(name.replace(/[-+&|!(){}[\]^"~*?:\\/]/g, ' ')));
  if (!names) return;
  const question = ([artist, title]) => `(recording:"${title}" AND artist:(${artist}))`;
  // Famous songs have hundreds of recordings, and the one people know may be anywhere among the first hundred.
  const query = e(`${question(names)} OR ${question(names.toReversed())}`);
  const track = match(song, (await askBrainz(`recording?limit=100&query=${query}`, { tries: TRIES, wanted })).recordings);
  if (!track) return;
  const cover = await coverOf(track.albums);
  show({ cover, facts: track.year });
  const genre = likeliest((await askBrainz(`artist/${track.artist}?inc=genres`, { tries: TRIES, wanted })).genres);
  if (genre) show({ cover, facts: [genre[0].toUpperCase() + genre.slice(1), track.year].filter(Boolean).join(' · ') });
}
