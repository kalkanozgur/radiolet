// Joins what the devices of one account wrote. The format and its rules: docs/data-format.md
import { normalize } from './logic.js';

const DAY = 86_400_000;
const KEPT = { heard: 200, loud: 500 };

const isSong = (key) => key !== '';
const isList = (key) => /^[0-9a-f]{16}$/.test(key);
const isTime = (text) => /^\d{1,15}$/.test(text);
const isSaved = ([time, , song], key) => isTime(time) && normalize(song) === key;

/** Of every kind: how many fields it has, which keys are good and which fields. */
const KINDS = {
  fav: [4, isSong, isSaved],
  list: [1, isList, ([name]) => name.trim() !== ''],
  in: [4, (key) => isList(key.slice(0, 16)) && key[16] === ' ' && isSong(key.slice(17)), (fields, key) => isSaved(fields, key.slice(17))],
  heard: [3, isSong, ([, song], key) => normalize(song) === key],
  forget: [0, (key) => key === 'heard', () => true],
  loud: [2, (key) => /^https?:\/\/[^\s/?#]\S*$/.test(key), ([lufs, seconds]) => /^-\d{1,2}(\.\d)?$/.test(lufs) && /^\d{1,5}$/.test(seconds)],
};

function parseLine(line, now) {
  const [time, device, sign, kind, key, ...fields] = line.split('\t');
  // The lines come from a file, so only what has the expected shape is kept.
  if (!isTime(time) || Number(time) > now + DAY || !isList(device) || !Object.hasOwn(KINDS, kind ?? '') || !key) return null;
  if (/[\u0000-\u0008\u000b-\u001f\u007f-\u009f]/.test(line)) return null;
  const [count, goodKey, goodFields] = KINDS[kind];
  // A clearing cannot be taken back.
  if (sign === '-' && kind === 'forget') return null;
  const good = sign === '+' ? fields.length === count && goodFields(fields, key) : sign === '-' && !fields.length;
  return good && goodKey(key) ? { time: Number(time), device, sign, kind, key, line } : null;
}

/** By code points, as Rust and Kotlin can do it too; JavaScript itself compares halves of them. */
function compare(a, b) {
  const [x, y] = [[...a], [...b]];
  const at = x.findIndex((c, i) => c !== y[i]);
  return at < 0 ? x.length - y.length : at >= y.length ? 1 : x[at].codePointAt(0) - y[at].codePointAt(0);
}
const newer = (a, b) => a.time - b.time || compare(a.device, b.device) || compare(a.line, b.line);

/** The joined lines of all the files, in any order of them; `now` is the time of the server. */
export function merge(files, now) {
  const all = new Map();
  for (const file of files) {
    const [head, ...lines] = file.split(/\r?\n/);
    if (!/^radiolet-sync\t1\t[0-9a-f]{16}\t[^\t]*$/.test(head)) continue;
    for (const entry of lines.map((line) => parseLine(line, now))) {
      if (!entry) continue;
      const id = `${entry.kind}\t${entry.key}`;
      const known = all.get(id);
      if (!known || newer(entry, known) > 0) all.set(id, entry);
    }
  }
  const forgotten = all.get('forget\theard')?.time ?? -1;
  let kept = [...all].filter(([, e]) => e.kind !== 'heard' || e.time > forgotten);
  for (const [kind, most] of Object.entries(KEPT)) {
    // What was taken out stays known, or an old copy would bring it back.
    const old = kept.filter(([, e]) => e.kind === kind && e.sign === '+').sort(([, a], [, b]) => newer(b, a)).slice(most);
    if (old.length) kept = kept.filter((e) => !old.includes(e));
  }
  return kept.sort(([a], [b]) => compare(a, b)).map(([, e]) => e.line);
}

// --- this device: what changed here, and what the joined lines make of its lists (§4) ---

export const LIMIT = 1_000_000;

/** A whole file of this device. */
export const fileOf = (device, lines) => [`radiolet-sync\t1\t${device}\tWeb`, ...lines, ''].join('\n');

const plain = (text) => String(text ?? '').replace(/\p{Cc}/gu, ' ');
const songsBy = (songs) => new Map(songs.map((s) => [normalize(plain(s.song)), s]).filter(([key]) => key));

/**
 * The lines with what changed between `seen` and `local`, both as
 * { favorites, lists, history, loudness }; songs are { when, station, song, facts }, and a null
 * history is one that is not synced. `ms` reads a `when`, null when it cannot.
 */
export function changes(lines, local, seen, { now, device, ms }) {
  const known = new Map();
  for (const line of lines) {
    const entry = parseLine(line, now);
    if (entry) known.set(`${entry.kind}\t${entry.key}`, entry);
  }
  const has = (kind, key) => known.get(`${kind}\t${key}`)?.sign === '+';
  const put = (sign, kind, key, fields = [], time = now) => {
    const at = Math.max(time, (known.get(`${kind}\t${key}`)?.time ?? -1) + 1);
    const line = [at, device, sign, kind, key, ...fields.map(plain)].join('\t');
    const entry = parseLine(line, now);
    if (entry) known.set(`${kind}\t${key}`, entry);
  };
  const added = ({ when, station, song, facts }) => [Math.min(ms(when) ?? now, now), station, song, facts];

  function songs(kind, prefix, mine, before) {
    for (const [key, song] of mine) if (!before.has(key) && !has(kind, prefix + key)) put('+', kind, prefix + key, added(song));
    for (const key of before.keys()) if (!mine.has(key) && has(kind, prefix + key)) put('-', kind, prefix + key);
  }
  songs('fav', '', songsBy(local.favorites), songsBy(seen.favorites));

  const before = new Map(seen.lists.map((l) => [l.id, l]));
  for (const { id, name, songs: mine } of local.lists) {
    const old = before.get(id);
    if (!has('list', id) || (old && old.name !== name)) put('+', 'list', id, [name]);
    songs('in', `${id} `, songsBy(mine), songsBy(old?.songs ?? []));
    before.delete(id);
  }
  for (const id of before.keys()) if (has('list', id)) put('-', 'list', id);

  if (local.history) {
    const old = songsBy(seen.history ?? []);
    let least = (known.get('forget\theard')?.time ?? -1) + 1;
    for (const [key, song] of songsBy(local.history)) {
      const was = old.get(key);
      const line = known.get(`heard\t${key}`);
      const fields = [song.station, song.song, song.facts];
      if (!was || was.when !== song.when) {
        // The minute alone would put a song heard just now before a clearing of the same minute.
        const at = ms(song.when) ?? now;
        const time = Math.max(now - at < 120_000 ? now : at, least);
        if (!line || line.sign === '-' || line.time < time) put('+', 'heard', key, fields, time);
        least = time + 1;
      } else if (line?.sign === '+' && plain(was.facts) !== plain(song.facts)) put('+', 'heard', key, fields, line.time + 1);
    }
  }

  // With as many as stay, one more would push out another, which its device would then bring again.
  let room = KEPT.loud - [...known.values()].filter((e) => e.kind === 'loud' && e.sign === '+').length;
  for (const [url, { lufs, seconds }] of Object.entries(local.loudness)) {
    if (!Number.isFinite(lufs) || !(seconds > 0)) continue;
    const line = known.get(`loud\t${url}`);
    // Only a longer measurement: two devices would take turns with their own forever.
    if (line?.sign !== '+' && --room < 0) continue;
    if (line?.sign !== '+' || Math.round(seconds) > Number(line.line.split('\t')[6])) put('+', 'loud', url, [lufs.toFixed(1), Math.round(seconds)]);
  }
  return merge([fileOf(device, [...known.values()].map((e) => e.line))], now);
}

/** The lines after the history was cleared here: nothing heard up to now comes back, whatever its clock said. */
export function cleared(lines, { now, device }) {
  const times = lines.map((line) => line.split('\t')).filter(([, , , kind]) => kind === 'heard' || kind === 'forget').map(([time]) => Number(time) + 1);
  const time = times.reduce((a, b) => Math.max(a, b), now);
  return merge([fileOf(device, [...lines, `${time}\t${device}\t+\tforget\theard`])], now);
}

/** What another device must not get from one that does not sync its history. */
export const withoutHistory = (lines) => lines.filter((line) => line.split('\t', 4)[3] !== 'heard');

/** The lists of this device after the lines; `text` writes a time as its lists keep it. */
export function apply(lines, local, text) {
  const all = lines.map((line) => line.split('\t')).filter(([, , sign]) => sign === '+');
  const of = (kind) => all.filter((l) => l[3] === kind).map(([time, , , , key, ...fields]) => ({ time: Number(time), key, fields }));
  const byTime = (a, b) => a.time - b.time || compare(a.key, b.key);
  const songs = (entries) => entries
    .map(({ key, fields: [time, station, song, facts] }) => ({ key, time: Number(time), station, song, facts }))
    .sort(byTime)
    .map(({ time, station, song, facts }) => ({ when: text(time), station, song, facts }));
  const inLists = of('in');
  const place = new Map(local.lists.map((l, i) => [l.id, i]));
  return {
    favorites: songs(of('fav')),
    lists: of('list')
      .sort((a, b) => (place.get(a.key) ?? Infinity) - (place.get(b.key) ?? Infinity) || byTime(a, b))
      .map(({ key, fields: [name] }) => ({ id: key, name, songs: songs(inLists.filter((s) => s.key.startsWith(key))) })),
    history: local.history && of('heard').sort(byTime).map(({ time, fields: [station, song, facts] }) => ({ when: text(time), station, song, facts })),
    loudness: of('loud').reduce((levels, { key, fields }) => {
      const [lufs, seconds] = fields.map(Number);
      return (levels[key]?.seconds ?? 0) >= seconds ? levels : { ...levels, [key]: { ...levels[key], lufs, seconds } };
    }, { ...local.loudness }),
  };
}
