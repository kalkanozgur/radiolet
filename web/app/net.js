// radio-browser.info and iTunes, as the Android app's Net.kt and Art.kt ask them.
import { normalize, searchWords } from './logic.js';
import { info } from './suggest.js';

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

let lastBrainz = -Infinity;
async function artistGenres(query, history, signal, ask) {
  const wanted = normalize(query);
  const local = history.filter((r) => typeof r?.song === 'string' && r.song.includes(' - ') && typeof r.facts === 'string');
  const known = sharedGenres(local, wanted, (r) => r.song.split(' - ')[0], (r) => [r.facts.split(' · ')[0]]);
  if (known.length || !ask) return known;
  const short = AbortSignal.any([signal, AbortSignal.timeout(4000)]);
  const apple = json(`https://itunes.apple.com/search?media=music&entity=musicArtist&limit=20&term=${e(query)}`, short)
    .then(({ results }) => sharedGenres(results, wanted, (r) => r?.artistName, (r) => [r.primaryGenreName]));
  const requests = [apple];
  if (performance.now() - lastBrainz >= 1000) {
    lastBrainz = performance.now();
    const phrase = query.replace(/["\\]/g, '\\$&');
    requests.push(json(`https://musicbrainz.org/ws/2/artist/?fmt=json&limit=10&query=${e(`artist:"${phrase}"`)}`, short)
      .then(({ artists }) => sharedGenres(artists, wanted, (r) => r?.name, (r) =>
        (r.tags ?? []).filter((tag) => tag?.count > 0).sort((a, b) => b.count - a.count).map((tag) => tag.name))));
  }
  const [itunes, brainz] = await Promise.allSettled(requests);
  signal.throwIfAborted();
  const primary = itunes.value ?? [];
  const tags = brainz?.value ?? [];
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

/** Cover, genre and year of a song, from iTunes: Deezer does not let pages ask. */
export async function facts(song) {
  const [found] = (await json(`https://itunes.apple.com/search?media=music&entity=song&limit=1&term=${e(searchWords(song))}`, AbortSignal.timeout(4000))).results;
  if (!found) return {};
  return {
    cover: found.artworkUrl100?.replace('100x100', '300x300'),
    facts: [found.primaryGenreName, found.releaseDate?.slice(0, 4)].filter(Boolean).join(' · '),
  };
}
