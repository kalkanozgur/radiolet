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
