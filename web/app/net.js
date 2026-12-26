// radio-browser.info and iTunes, as the Android app's Net.kt and Art.kt ask them.
import { searchWords } from './logic.js';
import { info } from './suggest.js';

const DIRECTORY = 'https://all.api.radio-browser.info/json/stations/';
const SEARCH = `${DIRECTORY}search?hidebroken=true&order=clickcount&reverse=true&limit=`;
const e = encodeURIComponent;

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
      const tags = item.tags ?? '';
      const known = info(item.countrycode, tags);
      const rate = item.bitrate || 0;
      const detail = [known.country, known.tags.slice(0, 3).join(', '), rate ? `${rate} kbps` : ''].filter(Boolean).join(' · ');
      return [{ station, info: known, tags, rate, detail, language: item.language ?? '', clicks: item.clickcount || 0 }];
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
      found(`${SEARCH}40&tagExact=true&tag=${e(tag)}${country === null ? '&language=english' : within(country)}`, signal),
    async describe(station, country, signal) {
      const pick = (all) => (all.find((f) => f.info.tags.length) ?? all[0])?.info;
      return pick(await found(`${DIRECTORY}byurl?url=${e(station.url)}`, signal)) ?? pick(await found(byName(station, 40) + within(country), signal)) ?? null;
    },
    /** The station's logo address, by its stream address or else its exact name; '' for none. */
    async logo(station) {
      const first = async (url) => (await json(url)).map((s) => s.favicon).find((f) => f?.startsWith('https://'));
      return (await first(`${DIRECTORY}byurl?url=${e(station.url)}`)) ?? (await first(byName(station, 10))) ?? '';
    },
  };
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
