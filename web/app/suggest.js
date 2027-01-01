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

/** An artist's tags as the station directory spells them; the first word that fits decides. */
const GENRES = [
  ['turkish pop', 'turkish pop'], ['arabesk', 'arabesk'], ['folk', 'folk'], ['hip hop', 'hip hop'], ['rap', 'hip hop'],
  ['metal', 'metal'], ['rock', 'rock'], ['grunge', 'rock'], ['jazz', 'jazz'], ['classical', 'classical'],
  ['electro', 'electronic'], ['dance', 'dance'], ['pop', 'pop'], ['blues', 'blues'],
];
const broad = (name) => GENRES.find(([word]) => name.includes(word))?.[1];

/** A catalogue's genre as the station directory spells it: catalogues write "Rap/Hip Hop". */
export function genre(name) {
  const plain = name.trim().toLowerCase();
  return plain.includes('/') ? broad(plain) ?? plain.split('/')[0].trim() : plain;
}

/** The genres of the eight artists heard the most; the songs of the history already have them. */
export function artistProfile(history, favorites, day = today()) {
  const known = {};
  const log = [];
  for (const [rows, minutes] of [[history, 1], [favorites, ENOUGH_MINUTES]]) {
    for (const row of rows) {
      if (typeof row?.song !== 'string' || typeof row.facts !== 'string' || !row.song.includes(' - ')) continue;
      const artist = normalize(row.song).split(' - ')[0];
      const tag = broad(genre(row.facts.split(' · ')[0]));
      const on = minutes > 1 ? day : today(Date.parse(String(row.when).replace(' ', 'T')));
      if (!artist || !tag || !Number.isFinite(on)) continue;
      known[artist] = { tags: [tag] };
      log.push({ day: on, url: artist, minutes });
    }
  }
  return profile(liked(log, day).slice(0, 8), known);
}

/** Artists say more than the stations they were heard on; either alone stands for both. */
export function blend(artists, stations) {
  if (!artists.length || !stations.length) return artists.length ? artists : stations;
  const all = new Map(artists.map(([tag, share]) => [tag, 0.6 * share]));
  for (const [tag, share] of stations) all.set(tag, (all.get(tag) ?? 0) + 0.4 * share);
  return ranked(all);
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
      const tag = genre(row.facts.split(' · ')[0]);
      if (!artist || !title || seen.has(song) || EMPTY_TAGS.has(tag) || talk(tag) ||
          !/^[\p{L}\d &./+-]{1,32}$/u.test(tag) || !/\p{L}/u.test(tag)) continue;
      const age = favorite ? 0 : day - today(Date.parse(String(row.when).replace(' ', 'T')));
      if (!Number.isFinite(age) || age < 0 || age >= KEPT_DAYS) continue;
      seen.add(song);
      if (!artists.has(artist)) artists.set(artist, { genres: new Map(), count: 0 });
      const entry = artists.get(artist);
      entry.count += favorite ? 2 : 1;
      const { genres } = entry;
      genres.set(tag, (genres.get(tag) ?? 0) + (favorite ? 3 : 0.5 ** (age / HALF_LIFE)));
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

/**
 * Genres near another one, as the directory spells them; the first whose name is part of the genre
 * counts. Each has enough stations there.
 */
const NEAR = [
  ['turkish pop', ['arabesk', 'türkü', 'dance']],
  ['arabesk', ['türkü', 'turkish pop', 'folk']],
  ['türkü', ['arabesk', 'folk', 'turkish pop']],
  ['indie', ['alternative rock', 'new wave', 'folk']],
  ['psychedelic', ['progressive rock', 'indie rock', 'ambient']],
  ['dream pop', ['indie rock', 'ambient', 'synthpop']],
  ['alternative', ['indie rock', 'grunge', 'punk']],
  ['metal', ['hard rock', 'progressive rock', 'punk']],
  ['punk', ['ska', 'grunge', 'alternative rock']],
  ['rock', ['blues', 'indie rock', 'progressive rock', 'grunge']],
  ['jazz', ['soul', 'swing', 'funk', 'blues']],
  ['blues', ['soul', 'jazz', 'country']],
  ['classical', ['opera', 'ambient', 'jazz']],
  ['hip hop', ['rnb', 'funk', 'soul']],
  ['rap', ['hip hop', 'rnb', 'funk']],
  ['rnb', ['soul', 'hip hop', 'funk']],
  ['soul', ['funk', 'rnb', 'jazz']],
  ['funk', ['soul', 'disco', 'jazz']],
  ['house', ['techno', 'disco', 'chillout']],
  ['techno', ['house', 'electronic', 'ambient']],
  ['dance', ['house', 'disco', 'electronic']],
  ['electro', ['house', 'ambient', 'synthpop']],
  ['ambient', ['chillout', 'classical', 'electronic']],
  ['reggae', ['ska', 'latin', 'soul']],
  ['latin', ['salsa', 'reggae', 'dance']],
  ['folk', ['country', 'blues', 'indie rock']],
  ['oldies', ['soul', 'country', 'classic rock']],
  ['new wave', ['synthpop', 'indie rock', 'punk']],
  ['pop', ['dance', 'rnb', 'synthpop', 'disco']],
];
/** Hardly any station has these. */
const RARE = new Set(['psychedelic pop', 'dream pop']);
const AT_HOME_ONLY = new Set(['turkish pop', 'arabesk', 'türkü']);

/**
 * What to ask the directory for: `seeds`, the genres that decide, and when nothing was picked by hand
 * also one of the smaller ones, one `near` them and one for a `surprise`, others every day.
 */
export function plan(shares, settings, home, day = today()) {
  const chosen = chosenStyles(settings);
  // What favorites add never pushes out a chosen one.
  const tags = shares.map(([tag]) => tag);
  const top = [...new Set([...chosen, ...tags])].slice(0, chosen.length ? MOST_STYLES : 3);
  const smart = !chosen.length && !['artist', 'style'].includes(settings.priority);
  if (!smart || !top.length) return { seeds: top, near: '', surprise: '' };
  const ofDay = (all) => all[day % all.length];
  const fresh = (tag) => !tags.includes(tag) && !RARE.has(tag) && (home === 'TR' || !AT_HOME_ONLY.has(tag));
  const small = ofDay(tags.slice(3, 10).filter((tag) => !talk(tag)));
  const around = [...new Set(top.flatMap((tag) => NEAR.find(([name]) => tag.includes(name))?.[1] ?? []))];
  const near = ofDay(around.filter(fresh)) ?? '';
  const surprise = ofDay(STYLES.filter((tag) => fresh(tag) && !around.includes(tag))) ?? '';
  return { seeds: small ? [...top, small] : top, near, surprise };
}

const words = (text) => text.replaceAll('İ', 'i').toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
const talk = (text) => words(text).some((w) => TALK.has(w));
/** Turkish and English are understood here. */
const spoken = (language) => language.includes('turkish') || language.includes('english');
const fits = (found, shares) => Math.min(shares.filter(([tag]) => found.info.tags.includes(tag)).reduce((a, [, s]) => a + s, 0), 1);

/** One of the genres that were `asked` for is enough. */
export function allowed(found, shares, home, asked = []) {
  const talked = shares.filter(([tag]) => talk(tag)).reduce((a, [, s]) => a + s, 0);
  const least = Math.min(shares[0]?.[1] ?? 0, 0.2);
  return (
    (talked >= 0.1 || !(talk(found.tags) || talk(found.station.name))) &&
    found.tags.split(',').filter((t) => t.trim()).length <= 10 &&
    !(found.rate >= 1 && found.rate < 48) &&
    (found.info.country === home || spoken(found.language)) &&
    (fits(found, shares) >= least || asked.some((tag) => found.info.tags.includes(tag)))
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

/** They carry the streams of stations that have nothing to do with each other. */
const HOSTS = new Set([
  'akamaized.net', 'amazonaws.com', 'asurahosting.com', 'cdnstream.com', 'cdnstream1.com', 'citrus3.com', 'cloudfront.net',
  'fastcast4u.com', 'ihrhls.com', 'infomaniak.ch', 'laut.fm', 'liderhost.com.tr', 'live365.com', 'mediacp.eu', 'netradyom.com',
  'netyayin.net', 'ozelip.com', 'radio.co', 'radioca.st', 'radiojar.com', 'radioking.com', 'radyohizmeti.com',
  'radyotvonline.com', 'radyotvonline.net', 'rcast.net', 'securenetsystems.net', 'sharp-stream.com', 'shoutca.st',
  'ssl-stream.com', 'streamabc.net', 'streamguys1.com', 'streamtheworld.com', 'torontocast.com', 'yayin.com.tr',
  'yayindakiler.com', 'yesstreaming.net', 'zeno.fm',
]);

/** Who is behind a station: the domain, unless many share it, and what its name starts with. */
export function owners({ name, url }) {
  const title = sameAs(name.split(/ - |[:|]/)[0].trim() || name);
  const labels = (url.split('/')[2] ?? '').split(':')[0].toLowerCase().split('.');
  const wide = labels.length > 2 && labels.at(-1).length === 2 && labels.at(-2).length <= 3;
  const domain = labels.slice(wide ? -3 : -2).join('.');
  return /^\d+$/.test(labels.at(-1)) || HOSTS.has(domain) ? [title] : [title, domain];
}

/** How many suggestions show at a time, and how many there are to go on to. */
export const PAGE = 7;
const PAGES = 3;
const SLOTS = ['', 'home', 'near', '', 'abroad', 'home', 'surprise'];

/** What was shown on earlier days moves back: further for every day, less the longer ago. Today's page stays as it is. */
export function shownBefore(log, day = today()) {
  const back = new Map();
  for (const l of log) if (l.day < day) back.set(l.url, (back.get(l.url) ?? 0) + 0.12 * 0.5 ** ((day - l.day - 1) / 3));
  return back;
}

const music = (found) => found.info.tags.filter((tag) => !EMPTY_TAGS.has(tag));

/** How many of their genres two stations share, from 0 to 1. */
function alike(a, b) {
  const [x, y] = [music(a), music(b)];
  const both = x.filter((tag) => y.includes(tag)).length;
  const all = x.length + y.length - both;
  return all ? both / all : 0;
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
 * Stations to show, page after page: good ones that are also unlike the others of their page. Each says
 * what it is there for: '', 'near', 'abroad' or 'surprise'. None is `listed`; the `recent` ones and those
 * in `shown` move back. Of the styles `chosen` by hand each
 * shows its best station before any shows a second, and countries do not matter.
 */
export function best(found, shares, listed, home, { seeds = [], near = '', surprise = '', recent = [], shown = new Map(), chosen = [] } = {}) {
  const fit = found.filter((f) => allowed(f, shares, home, [...seeds, near, surprise]));
  const most = Math.max(0, ...fit.map((f) => f.clicks));
  const names = new Set(listed.map((s) => sameAs(s.name)));
  const urls = new Set(listed.map((s) => s.url));
  const left = fit
    .map((f) => ({
      f,
      value: score(f, shares, home, most) - (recent.includes(f.station.url) ? 0.5 : 0) - (shown.get(f.station.url) ?? 0),
      owners: owners(f.station),
    }))
    // The address decides between equals, so that every platform shows the same.
    .sort((a, b) => b.value - a.value || (a.f.station.url < b.f.station.url ? -1 : 1))
    .filter(({ f }) => {
      const name = sameAs(f.station.name);
      if (names.has(name) || urls.has(f.station.url)) return false;
      names.add(name);
      urls.add(f.station.url);
      return true;
    });
  const has = (c, tag) => tag !== '' && c.f.info.tags.includes(tag);
  const own = (c) => seeds.some((tag) => has(c, tag)) || !(has(c, near) || has(c, surprise));
  const all = [];
  for (let p = 0; p < PAGES; p++) {
    const page = [];
    const take = (c, why) => {
      left.splice(left.indexOf(c), 1);
      page.push(c);
      all.push({ ...c.f, why });
    };
    const count = (test) => page.filter(test).length;
    /** The best of these, by rules that give way one after another when nothing else is left. */
    const pick = (from) => {
      const rules = [
        (c) => !page.some((o) => o.owners.some((owner) => c.owners.includes(owner))),
        (c) => count((o) => o.f.info.country === c.f.info.country) < (chosen.length ? PAGE : c.f.info.country === home ? 4 : 2),
      ];
      for (let n = rules.length; n >= 0; n--) {
        let top = null;
        for (const c of from) {
          if (!rules.slice(0, n).every((rule) => rule(c))) continue;
          const value = 0.8 * c.value - 0.2 * Math.max(0, ...page.map((o) => alike(o.f, c.f)));
          if (!top || value > top.value) top = { c, value };
        }
        if (top) return top.c;
      }
      return null;
    };
    if (!p) {
      for (const style of chosen) {
        const c = left.find((one) => has(one, style));
        if (c && page.length < PAGE) take(c, '');
      }
    }
    while (page.length < PAGE && left.length) {
      const why = chosen.length ? '' : SLOTS[page.length];
      const special = {
        home: (c) => own(c) && home !== '' && c.f.info.country === home,
        near: (c) => has(c, near),
        abroad: (c) => own(c) && home !== '' && c.f.info.country !== '' && c.f.info.country !== home && !count((o) => o.f.info.country === c.f.info.country),
        surprise: (c) => has(c, surprise) && !fits(c.f, shares),
      }[why];
      const c = special && pick(left.filter(special));
      if (c) take(c, why === 'home' ? '' : why);
      else take(pick(left.filter(own)) ?? pick(left), '');
    }
  }
  return all;
}
