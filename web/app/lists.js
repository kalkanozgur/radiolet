// The user's song lists, as the lines of lists.txt (docs/data-format.md §2), tested by lists.test.mjs.
import { normalize } from './logic.js';

export const MOST_LISTS = 12;

const plain = (text) => String(text ?? '').replace(/\p{Cc}/gu, ' ');
/** A name as it is stored; empty when nothing is left of it. */
const listName = (typed) => [...plain(typed).trim()].slice(0, 40).join('').trimEnd();

export const newId = () => Array.from(crypto.getRandomValues(new Uint8Array(8)), (b) => b.toString(16).padStart(2, '0')).join('');

export const has = (list, song) => list.songs.some((s) => normalize(s.song) === normalize(song));

/** To the end of the list; the same song stays as it was. */
export function put(list, entry) {
  if (!has(list, entry.song)) list.songs.push(entry);
}

export function take(list, song) {
  list.songs = list.songs.filter((s) => normalize(s.song) !== normalize(song));
}

/** A new list at the end; false without a name or with enough lists. */
export function create(all, id, typed) {
  const name = listName(typed);
  if (!name || all.length >= MOST_LISTS) return false;
  all.push({ id, name, songs: [] });
  return true;
}

export function rename(list, typed) {
  list.name = listName(typed) || list.name;
}

export function parse(text) {
  const all = new Map();
  let list = null;
  for (const line of text.replace(/^\uFEFF/, '').split(/\r?\n/)) {
    const [first, ...rest] = line.split('\t');
    if (first === '@list') {
      const [id, typed] = rest;
      const name = listName(typed);
      list = /^[0-9a-f]{16}$/.test(id) && name ? all.get(id) ?? { id, name, songs: [] } : null;
      if (list) all.set(id, list);
    } else if (list && rest.length >= 2) {
      const [station, song, ...facts] = rest;
      put(list, { when: first, station, song, facts: facts.join(' ') });
    }
  }
  return [...all.values()];
}

export const format = (all) => all.flatMap(({ id, name, songs }) => [
  `@list\t${id}\t${name}`,
  ...songs.map(({ when, station, song, facts }) => [when, station, song, ...(facts ? [facts] : [])].map(plain).join('\t')),
]).map((line) => `${line}\n`).join('');
