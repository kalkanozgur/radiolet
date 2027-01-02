// The station list code of the Windows app (web/core), compiled to WebAssembly.
const [DEFAULTS, PARSE, ADD, REPLACE, REMOVE, UP, DOWN, IS_NAME, GROUPS, MOVE, RENAME_GROUP, WITHOUT_GROUP, MOVE_GROUP] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

export async function load(source) {
  const { instance } = await WebAssembly.instantiate(await source, {});
  const { memory, alloc, call, release } = instance.exports;

  // Null when the change cannot be made.
  function run(op, ...fields) {
    const input = new TextEncoder().encode(fields.map((f) => f.replaceAll('\0', '')).join('\0'));
    const at = alloc(input.length);
    new Uint8Array(memory.buffer, at, input.length).set(input);
    const answer = call(op, at, input.length);
    if (answer === 0n) return null;
    const from = Number(answer >> 32n);
    const length = Number(answer & 0xffffffffn);
    const text = new TextDecoder('utf-8', { ignoreBOM: true }).decode(new Uint8Array(memory.buffer, from, length));
    release(from, length);
    return text;
  }

  return {
    defaults: () => run(DEFAULTS),
    parse(text) {
      const fields = run(PARSE, text).split('\0');
      const list = [];
      for (let i = 0; i + 1 < fields.length; i += 2) list.push({ name: fields[i], url: fields[i + 1] });
      return list;
    },
    /** The main list, whose name is empty, then the groups: { name, stations }. */
    groups(text) {
      const fields = run(GROUPS, text).split('\0');
      const all = this.parse(text);
      const groups = [];
      for (let i = 0; i + 1 < fields.length; i += 2) groups.push({ name: fields[i], stations: all.splice(0, Number(fields[i + 1])) });
      return groups;
    },
    add: (text, name, url, group = '') => run(ADD, text, name, url, group),
    replace: (text, old, name, url) => run(REPLACE, text, old.name, old.url, name, url),
    remove: (text, s) => run(REMOVE, text, s.name, s.url),
    up: (text, s) => run(UP, text, s.name, s.url),
    down: (text, s) => run(DOWN, text, s.name, s.url),
    /** To the end of a group, a new one if need be; the main list has no name. */
    move: (text, s, group) => run(MOVE, text, s.name, s.url, group),
    moveGroup: (text, group, up) => run(MOVE_GROUP, text, group, up ? 'up' : 'down'),
    renameGroup: (text, old, name) => run(RENAME_GROUP, text, old, name),
    withoutGroup: (text, group) => run(WITHOUT_GROUP, text, group),
    isName: (title, station) => run(IS_NAME, title, station) === '1',
  };
}
