// The station list code of the Windows app (web/core), compiled to WebAssembly.
const [DEFAULTS, PARSE, ADD, REPLACE, REMOVE, UP, DOWN, IS_NAME] = [0, 1, 2, 3, 4, 5, 6, 7];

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
    const text = new TextDecoder().decode(new Uint8Array(memory.buffer, from, length));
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
    add: (text, name, url) => run(ADD, text, name, url),
    replace: (text, old, name, url) => run(REPLACE, text, old.name, old.url, name, url),
    remove: (text, s) => run(REMOVE, text, s.name, s.url),
    up: (text, s) => run(UP, text, s.name, s.url),
    down: (text, s) => run(DOWN, text, s.name, s.url),
    isName: (title, station) => run(IS_NAME, title, station) === '1',
  };
}
