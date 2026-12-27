// Base scores follow Android (Suggest.kt). Web discovery also uses recent choices in this tab.
import { normalize } from './logic.js';

export const KEPT_DAYS = 90;
const HALF_LIFE = 30;
/** Less than this says too little about anyone's taste; a favorite says this much. */
export const ENOUGH_MINUTES = 30;
const EMPTY_TAGS = new Set(['radio', 'radyo', 'fm', 'music', 'müzik', 'turkey', 'türkiye', 'turkiye', 'live', 'online']);
const TALK = new Set(['news', 'talk', 'haber', 'haberler', 'sport', 'sports', 'spor', 'politics', 'podcast', 'religious', 'religion', 'quran', 'kuran', 'christian', 'gospel']);
const NOISE = new Set(['radio', 'radyo', 'fm', 'hd', 'hq', 'mp3', 'aac', 'kbps', 'live', '64', '128', '192', '320']);
/** Genres of the default stations, in the order of the Windows app's list. */
export const DEFAULT_INFO = [
  ['US', 'rock,classic rock'],
  ['TR', 'rock,classic rock'],
  ['DE', 'classic rock,rock'],
  ['US', 'classic rock,70s'],
  ['US', 'new wave,80s'],
  ['TR', 'alternative,rock'],
  ['TR', 'turkish rock,rock'],
  // News: no genre, so talk does not enter the suggestions.
  ['TR', ''],
  ['TR', ''],
];

export const today = (now = Date.now()) => Math.floor(now / 86_400_000);

/** What the directory knows of a station; both come from the network, so only the expected shape is kept. */
export function info(country = '', tags = '') {
  return {
    country: /^[a-z]{2}$/i.test(country) ? country.toUpperCase() : '',
    tags: tags
      .split(',')
      .map((t) => t.replace(/\p{Cc}/gu, ' ').trim().toLowerCase())
      .filter((t) => t && t.length <= 32)
      .slice(0, 5),
  };
}

/** One more minute of this station, as entries of day, address and minutes; 90 days are kept. */
export function record(log, url, day = today()) {
  const kept = log.filter((l) => l.day + KEPT_DAYS > day);
  const at = kept.findIndex((l) => l.day === day && l.url === url);
  if (at < 0) return [...kept, { day, url, minutes: 1 }];
  return kept.with(at, { ...kept[at], minutes: kept[at].minutes + 1 });
}

const ranked = (map) => [...map].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1));

/** Addresses by how much they were listened to lately, most first. */
export function liked(log, day = today()) {
  const sums = new Map();
  for (const l of log) {
    if (l.day + KEPT_DAYS <= day) continue;
    // A radio left on all day should not drown out a daily favorite.
    const minutes = l.minutes <= 30 ? l.minutes : Math.sqrt(30 * l.minutes);
    sums.set(l.url, (sums.get(l.url) ?? 0) + minutes * 0.5 ** (Math.max(day - l.day, 0) / HALF_LIFE));
  }
  return ranked(sums);
}

/** The share of each genre in what was heard, largest first; the shares add up to 1. */
export function profile(heard, known) {
  const tags = new Map();
  for (const [url, weight] of heard) {
    const music = known[url]?.tags.filter((t) => !EMPTY_TAGS.has(t)) ?? [];
    // A station with many tags says less about each of them.
    for (const tag of music) tags.set(tag, (tags.get(tag) ?? 0) + weight / music.length);
  }
  const total = [...tags.values()].reduce((a, b) => a + b, 0);
  return ranked(tags).map(([tag, weight]) => [tag, weight / total]);
}

// Require two distinct songs or a favorite before an artist affects discovery.
export function personalProfile(base, history, favorites, day = today(), limit = 0.35) {
  const artists = new Map();
  const seen = new Set();
  for (const [rows, favorite] of [[favorites, true], [history, false]]) {
    for (const row of rows) {
      if (typeof row?.song !== 'string' || typeof row.facts !== 'string') continue;
      const song = normalize(row.song);
      const [artist, title] = song.split(' - ');
      const genre = row.facts.split(' · ')[0].trim().toLowerCase();
      if (!artist || !title || seen.has(song) || EMPTY_TAGS.has(genre) || talk(genre) ||
          !/^[\p{L}\d &./+-]{1,32}$/u.test(genre) || !/\p{L}/u.test(genre)) continue;
      const age = favorite ? 0 : day - today(Date.parse(String(row.when).replace(' ', 'T')));
      if (!Number.isFinite(age) || age < 0 || age >= KEPT_DAYS) continue;
      seen.add(song);
      if (!artists.has(artist)) artists.set(artist, { genres: new Map(), count: 0 });
      const entry = artists.get(artist);
      entry.count += favorite ? 2 : 1;
      const { genres } = entry;
      genres.set(genre, (genres.get(genre) ?? 0) + (favorite ? 3 : 0.5 ** (age / HALF_LIFE)));
    }
  }
  const gains = new Map();
  for (const { genres, count } of artists.values()) {
    if (count < 2) continue;
    const weight = [...genres.values()].reduce((a, b) => a + b, 0);
    for (const [genre, value] of genres) {
      gains.set(genre, (gains.get(genre) ?? 0) + value * Math.min(1, 3 / weight));
    }
  }
  if (!gains.size) return base;
  const total = [...gains.values()].reduce((a, b) => a + b, 0);
  const blend = base.length ? limit * Math.min(1, total / 2) : 1;
  const combined = new Map(base.map(([tag, share]) => [tag, share * (1 - blend)]));
  for (const [tag, weight] of gains) combined.set(tag, (combined.get(tag) ?? 0) + blend * (weight / total));
  return ranked(combined);
}

/** As the station directory spells them, each with stations there: the list of Taste.kt, in its order. */
export const STYLES = [
  'indie rock', 'psychedelic pop', 'alternative rock', 'electronic', 'classic rock', 'dream pop',
  'pop', 'rock', 'metal', 'jazz', 'blues', 'classical', 'hip hop', 'rnb', 'soul', 'house',
  'ambient', 'reggae', 'latin', 'folk', 'oldies', 'turkish pop', 'arabesk', 'türkü',
];

/** Each one is a question to the directory. */
export const MOST_STYLES = 6;

/** The genres picked by hand, when they are what counts. */
export const chosenStyles = ({ priority, styles }) => (priority === 'preferences' ? STYLES.filter((tag) => styles.includes(tag)) : []);

/** Change the genre seed without sending an artist or a song to the directory. */
export function priorityProfile(base, history, favorites, day, settings, song, stationTags) {
  const likedSongs = settings.boostFavorites ? favorites : [];
  const personal = personalProfile(base, history, likedSongs, day);
  if (settings.priority === 'artist' && song?.includes(' - ')) {
    const artist = normalize(song.split(' - ')[0]);
    const tracks = [...history, ...likedSongs].filter((entry) =>
      typeof entry?.song === 'string' && normalize(entry.song.split(' - ')[0]) === artist && entry.facts);
    const exact = tracks.findLast((entry) => normalize(entry.song) === normalize(song));
    return personalProfile(personal, [], exact ? [exact] : tracks, day, 0.75);
  }
  if (settings.priority === 'style') {
    const tags = stationTags.filter((tag) => !EMPTY_TAGS.has(tag) && !talk(tag));
    if (tags.length) return tags.slice(0, 3).map((tag, _, all) => [tag, 1 / all.length]);
  }
  const styles = chosenStyles(settings);
  if (styles.length) return personalProfile(styles.map((tag) => [tag, 1 / styles.length]), [], likedSongs, day, 0.2);
  return personal;
}

/** The genres to ask the directory for; what favorites add never pushes out a chosen one. */
export function seeds(shares, settings) {
  const styles = chosenStyles(settings);
  return [...new Set([...styles, ...shares.map(([tag]) => tag)])].slice(0, styles.length ? MOST_STYLES : 3);
}

const words = (text) => text.replaceAll('İ', 'i').toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
const talk = (text) => words(text).some((w) => TALK.has(w));
/** Turkish and English are understood here. */
const spoken = (language) => language.includes('turkish') || language.includes('english');
const fits = (found, shares) => Math.min(shares.filter(([tag]) => found.info.tags.includes(tag)).reduce((a, [, s]) => a + s, 0), 1);

/** `chosen` styles were picked by hand: one of them is enough. */
export function allowed(found, shares, home, chosen = []) {
  const talked = shares.filter(([tag]) => talk(tag)).reduce((a, [, s]) => a + s, 0);
  const least = Math.min(shares[0]?.[1] ?? 0, 0.2);
  return (
    (talked >= 0.1 || !(talk(found.tags) || talk(found.station.name))) &&
    found.tags.split(',').filter((t) => t.trim()).length <= 10 &&
    !(found.rate >= 1 && found.rate < 48) &&
    (found.info.country === home || spoken(found.language)) &&
    (fits(found, shares) >= least || chosen.some((tag) => found.info.tags.includes(tag)))
  );
}

function score(found, shares, home, most) {
  const count = found.tags.split(',').map((t) => t.trim()).filter((t) => t && !EMPTY_TAGS.has(t)).length;
  // Three at least, so one lucky tag does not count as a pure station.
  const purity = shares.filter(([tag]) => found.info.tags.includes(tag)).length / Math.max(count, 3);
  const place = found.info.country === home || spoken(found.language) ? 1 : found.language ? 0 : 0.5;
  const popular = Math.log(1 + found.clicks) / Math.log(2 + most);
  return 0.6 * fits(found, shares) + 0.2 * Math.min(purity, 1) + 0.1 * place + 0.1 * popular;
}

/** What makes two entries the same broadcast. */
export const sameAs = (name) =>
  words(name.split('(')[0]).filter((w) => !NOISE.has(w)).join(' ') || name.toLowerCase();

/** Neither home nor the rest of the world fills the whole page. */
export function balanced(found, home) {
  const left = { near: 4, far: 4 };
  return found.filter((f) => left[f.info.country === home ? 'near' : 'far']-- > 0).slice(0, 7);
}

/** Multiple favorite songs from one station cast one station vote. */
export function favoriteVotes(favorites, listed, day = today()) {
  const names = new Set(favorites.map((f) => f.station));
  const votes = [];
  for (const { name, url } of listed) {
    if (names.delete(name)) votes.push({ day, url, minutes: ENOUGH_MINUTES });
  }
  return votes;
}

// Keep the ranking cyclic. On short lists, relax cooldowns before repeating the current station.
export function nextPick(found, url, recent = [], explore = false) {
  const start = found.findIndex((f) => f.station.url === url) + 1;
  const choices = [...found.slice(start), ...found.slice(0, start)].filter((f) => f.station.url !== url);
  const preferred = choices.filter((f) => !recent.some((entry) => entry.skipped && entry.url === f.station.url));
  const lastThree = recent.slice(0, 3);
  const fresh = preferred.filter((f) => !lastThree.some((entry) => entry.url === f.station.url));
  // A genre detour must not permanently jump over the same ranked stations.
  const age = (f) => {
    const at = recent.findIndex((entry) => entry.url === f.station.url);
    return at < 0 ? recent.length : at;
  };
  fresh.sort((a, b) => age(b) - age(a));
  if (explore && fresh.length > 1) {
    const familiar = new Set(recent.slice(0, 2).flatMap((entry) => entry.tags));
    const different = fresh.find((f) => f.info.tags.some((tag) => !EMPTY_TAGS.has(tag) && !familiar.has(tag)));
    if (different) return different;
  }
  return fresh[0] ?? preferred[0] ?? choices[0];
}

/**
 * The best of each broadcast that is not `listed`, the best first. Of the styles `chosen` by hand
 * each shows its best station before any shows a second.
 */
export function best(found, shares, listed, home, recent = [], chosen = []) {
  const fit = found.filter((f) => allowed(f, shares, home, chosen));
  const most = Math.max(0, ...fit.map((f) => f.clicks));
  const names = new Set(listed.map((s) => sameAs(s.name)));
  const urls = new Set(listed.map((s) => s.url));
  const ordered = fit
    .map((f) => [f, score(f, shares, home, most) - (recent.includes(f.station.url) ? 0.5 : 0)])
    .sort((a, b) => b[1] - a[1])
    .map(([f]) => f)
    .filter((f) => {
      const name = sameAs(f.station.name);
      if (names.has(name) || urls.has(f.station.url)) return false;
      names.add(name);
      urls.add(f.station.url);
      return true;
    });
  if (!chosen.length) return balanced(ordered, home);
  const first = chosen.map((tag) => ordered.find((f) => f.info.tags.includes(tag))).filter(Boolean);
  return [...new Set([...first, ...ordered])].slice(0, 7);
}
