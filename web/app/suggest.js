// Suggestions from what was heard, scored as the Android app scores them (Suggest.kt).

const KEPT_DAYS = 90;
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
    sums.set(l.url, (sums.get(l.url) ?? 0) + l.minutes * 0.5 ** (Math.max(day - l.day, 0) / HALF_LIFE));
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

const words = (text) => text.replaceAll('İ', 'i').toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
const talk = (text) => words(text).some((w) => TALK.has(w));
/** Turkish and English are understood here. */
const spoken = (language) => language.includes('turkish') || language.includes('english');
const fits = (found, shares) => Math.min(shares.filter(([tag]) => found.info.tags.includes(tag)).reduce((a, [, s]) => a + s, 0), 1);

export function allowed(found, shares, home) {
  const talked = shares.filter(([tag]) => talk(tag)).reduce((a, [, s]) => a + s, 0);
  const least = Math.min(shares[0]?.[1] ?? 0, 0.2);
  return (
    (talked >= 0.1 || !(talk(found.tags) || talk(found.station.name))) &&
    found.tags.split(',').filter((t) => t.trim()).length <= 10 &&
    !(found.rate >= 1 && found.rate < 48) &&
    (found.info.country === home || spoken(found.language)) &&
    fits(found, shares) >= least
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

// Follow the ranking, wrapping only after the last suggestion.
export function nextPick(found, url) {
  const at = found.findIndex((f) => f.station.url === url);
  const next = found[at + 1] ?? found[0];
  return next?.station.url === url ? undefined : next;
}

/** The best of each broadcast that the list does not have, the best first. */
export function best(found, shares, listed, home) {
  const fit = found.filter((f) => allowed(f, shares, home));
  const most = Math.max(0, ...fit.map((f) => f.clicks));
  const names = new Set(listed.map((s) => sameAs(s.name)));
  const urls = new Set(listed.map((s) => s.url));
  const ordered = fit
    .map((f) => [f, score(f, shares, home, most)])
    .sort((a, b) => b[1] - a[1])
    .map(([f]) => f)
    .filter((f) => {
      const name = sameAs(f.station.name);
      if (names.has(name) || urls.has(f.station.url)) return false;
      names.add(name);
      urls.add(f.station.url);
      return true;
    });
  return balanced(ordered, home);
}
