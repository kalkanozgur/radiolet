import assert from 'node:assert/strict';
import test from 'node:test';
import { createAccount } from './account.js';

const DAY = 86_400_000;
const NOW = Date.UTC(2027, 0, 1, 12);
const utc = (time) => new Date(time).toISOString().slice(0, 16).replace('T', ' ');
const ms = (when) => Date.parse(`${when.replace(' ', 'T')}Z`);

/** The Drive of one user, on a clock of its own. */
function cloud(world, user = 'u1') {
  const files = [];
  let made = 0;
  const stamp = (file) => Object.assign(file, { md5Checksum: `${file.text.length}-${++made}`, size: String(file.text.length), modifiedTime: new Date(world.time).toISOString() });
  const shown = ({ text, ...file }) => file;
  return {
    files,
    reads: 0,
    api() {
      if (world.down) throw new Error('offline');
      return {
        account: async () => ({ id: user, email: `${user}@example.com` }),
        files: async () => files.map(shown),
        text: async (id) => (this.reads++, files.find((f) => f.id === id).text),
        folder: async (name) => (files.push({ id: 'folder', name, mimeType: 'application/vnd.google-apps.folder' }), { id: 'folder' }),
        create: async (name) => shown((files.push(stamp({ id: `f${++made}`, name, text: '' })), files.at(-1))),
        write: async (id, text) => shown(stamp(Object.assign(files.find((f) => f.id === id), { text }))),
        trash: async (id) => void files.splice(files.findIndex((f) => f.id === id), 1),
      };
    },
  };
}

function device(world, drive, ahead = 0) {
  const lists = { favorites: [], lists: [], history: [], loudness: {} };
  const d = { drive, lists, state: null, key: null };
  d.account = createAccount({
    store: {
      load: () => structuredClone(d.state),
      save: (state) => (d.state = structuredClone(state)),
      key: () => d.key,
      setKey: (key) => (d.key = key),
      local: (history) => structuredClone({ ...lists, history: history ? lists.history : null }),
      setLocal({ history, ...next }) {
        if (d.full) throw new Error('quota');
        Object.assign(lists, next, history && { history });
      },
    },
    ms, text: utc, tell() {},
    signIn: async () => ({ token: 't', until: Infinity }),
    drive: () => d.drive.api(),
    clock: () => world.time + ahead,
  });
  const song = (name) => ({ when: utc(world.time + ahead), station: 'Eksen', song: name, facts: '' });
  d.like = (name) => (lists.favorites.push(song(name)), d.account.changed());
  d.unlike = (name) => (lists.favorites = lists.favorites.filter((f) => f.song !== name), d.account.changed());
  d.hear = (name) => (lists.history.push(song(name)), d.account.changed());
  d.liked = () => lists.favorites.map((f) => f.song).join();
  d.heard = () => lists.history.map((f) => f.song).join();
  return d;
}

const yes = async () => true;
/** Two devices of one account, signed in. */
async function pair(ahead) {
  const world = { time: NOW };
  const drive = cloud(world);
  const [a, b] = [device(world, drive), device(world, drive, ahead)];
  return { world, drive, a, b, both: async () => { for (const d of [a, b, a]) { world.time += 1000; await d.account.sync(); } } };
}
// The timers of `changed` would hold the process.
const later = globalThis.setTimeout;
globalThis.setTimeout = (...args) => later(...args).unref();

test('the first sign-in of two devices loses nothing, and later changes go both ways', async () => {
  const { a, b, both, drive } = await pair();
  a.like('A - 1');
  b.like('B - 1');
  await a.account.enter(yes);
  await b.account.enter(yes);
  await both();
  assert.equal(a.liked(), 'A - 1,B - 1');
  assert.equal(b.liked(), a.liked());
  a.unlike('B - 1');
  b.like('B - 2');
  await both();
  assert.equal(a.liked(), 'A - 1,B - 2');
  assert.equal(b.liked(), a.liked());
  // With nothing new, nothing is read or written.
  await both();
  const before = [drive.reads, JSON.stringify(drive.files)];
  await both();
  assert.deepEqual([drive.reads, JSON.stringify(drive.files)], before);
});

test('liked and taken back before a sync leaves nothing behind', async () => {
  const { a, b, both } = await pair();
  await a.account.enter(yes);
  await b.account.enter(yes);
  a.like('A - 1');
  a.unlike('A - 1');
  await both();
  assert.equal(b.liked() + a.liked(), '');
});

test('a clock three hours ahead neither wins nor survives a clearing', async () => {
  const { a, b, both, world } = await pair(3 * 3_600_000);
  for (const d of [a, b]) {
    await d.account.enter(yes);
    await d.account.setHistory(true);
  }
  b.like('X - 1');
  b.hear('H - 1');
  await both();
  assert.equal(a.heard(), 'H - 1');
  world.time += 1000;
  a.unlike('X - 1');
  a.lists.history = [];
  a.account.cleared();
  await both();
  assert.equal(b.liked() + b.heard(), '');
  world.time += 1000;
  b.hear('H - 2');
  await both();
  assert.equal(a.heard(), 'H - 2');
});

test('a device that was away for days reads what is newer than its own file', async () => {
  const { a, b, world, both } = await pair();
  await a.account.enter(yes);
  await b.account.enter(yes);
  world.time += 4 * DAY;
  b.like('B - 1');
  await b.account.sync();
  world.time += DAY;
  await both();
  assert.equal(a.liked(), 'B - 1');
});

test('the history goes nowhere without its own yes, and comes whole after it', async () => {
  const { a, b, both, drive } = await pair();
  a.hear('H - 1');
  b.hear('H - 2');
  await a.account.enter(yes);
  await b.account.enter(yes);
  await both();
  assert.ok(!drive.files.some((f) => f.text?.includes('heard')));
  await a.account.setHistory(true);
  await both();
  assert.equal(b.heard(), 'H - 2');
  await b.account.setHistory(true);
  await both();
  assert.equal(b.heard(), 'H - 1,H - 2');
  await a.account.setHistory(false);
  assert.ok(!drive.files.find((f) => f.name.includes(a.state.device)).text.includes('heard'));
});

test('another account gets the songs only after a yes', async () => {
  const { a, world } = await pair();
  await a.account.enter(yes);
  await a.account.setHistory(true);
  a.like('A - 1');
  await a.account.leave(false);
  a.drive = cloud(world, 'u2');
  await a.account.enter(async () => false);
  assert.equal(a.account.email, '');
  assert.equal(a.drive.files.length, 0);
  await a.account.enter(yes);
  assert.equal(a.account.email, 'u2@example.com');
  assert.ok(a.drive.files.some((f) => f.text?.includes('A - 1')));
  assert.equal(a.account.history, false);
});

test('signed out and in again, what was taken out elsewhere stays out', async () => {
  const { a, b, both } = await pair();
  a.like('A - 1');
  await a.account.enter(yes);
  await b.account.enter(yes);
  await a.account.leave(false);
  b.unlike('A - 1');
  await b.account.sync();
  await a.account.enter(yes);
  await both();
  assert.equal(a.liked() + b.liked(), '');
});

test('a file the user deleted or changed in Drive is written again', async () => {
  const { a, b, both, drive } = await pair();
  a.like('A - 1');
  await a.account.enter(yes);
  await b.account.enter(yes);
  const own = () => drive.files.find((f) => f.name.includes(a.state.device));
  Object.assign(own(), { text: 'nonsense', md5Checksum: 'other' });
  await both();
  assert.ok(own().text.includes('A - 1'));
  drive.files.length = 0;
  await both();
  assert.ok(own().text.includes('A - 1'));
  assert.equal(b.liked(), 'A - 1');
});

test('without a network the lists stay, and the next sync brings them together', async () => {
  const { a, b, both, world } = await pair();
  await a.account.enter(yes);
  await b.account.enter(yes);
  world.down = true;
  a.like('A - 1');
  await a.account.sync();
  assert.equal(a.account.status, 'offline');
  assert.equal(a.liked(), 'A - 1');
  world.down = false;
  await both();
  assert.equal(b.liked(), 'A - 1');
});

test('the files go to the trash only when asked', async () => {
  const { a, drive } = await pair();
  a.like('A - 1');
  await a.account.enter(yes);
  await a.account.leave(true);
  assert.equal(drive.files.length, 0);
  assert.equal(a.liked(), 'A - 1');
});

test('on the first sign-in a song stays that another device had taken out, even by a faster clock', async () => {
  const { a, b, both, world } = await pair(5000);
  await b.account.enter(yes);
  b.like('A - 1');
  b.unlike('A - 1');
  b.like('A - 1');
  await b.account.sync();
  b.unlike('A - 1');
  await b.account.sync();
  a.like('A - 1');
  await a.account.enter(yes);
  await both();
  assert.equal(a.liked() + b.liked(), 'A - 1A - 1');
  assert.ok(world.time > NOW);
});

test('clearing the history while signed out is for this device alone', async () => {
  const { a, b, both } = await pair();
  for (const d of [a, b]) {
    await d.account.enter(yes);
    await d.account.setHistory(true);
  }
  a.hear('H - 1');
  await both();
  await a.account.leave(false);
  a.lists.history = [];
  a.account.cleared();
  await a.account.enter(yes);
  await both();
  assert.equal(b.heard(), 'H - 1');
});

test('a key is not used for the songs of another account, nor its files for a clearing', async () => {
  const { a, world } = await pair();
  a.like('A - 1');
  await a.account.enter(yes);
  const [first, second] = [a.drive, cloud(world, 'u2')];
  // Another tab went on to another account; the key here is still the old one.
  a.state = { ...a.state, account: { id: 'u2', email: '' }, files: {}, sent: '' };
  const before = JSON.stringify(first.files);
  await a.account.sync();
  assert.equal(a.account.status, 'again');
  assert.equal(JSON.stringify(first.files), before);
  a.state.account = { id: 'u1', email: '' };
  a.key = null;
  second.files.push({ id: 'x', name: `radiolet-${'c'.repeat(16)}.txt`, text: '', size: '0' });
  a.drive = second;
  await assert.rejects(a.account.leave(true));
  assert.equal(second.files.length, 1);
});

test('lists that could not be written are not taken for cleared ones', async () => {
  const { a, b, both } = await pair();
  b.like('B - 1');
  await b.account.enter(yes);
  await a.account.enter(yes);
  b.like('B - 2');
  await b.account.sync();
  a.full = true;
  await a.account.sync();
  a.full = false;
  await both();
  assert.equal(a.liked() + b.liked(), 'B - 1,B - 2B - 1,B - 2');
});

test('more measured stations than stay do not take turns forever', async () => {
  const { a, b, both, drive } = await pair();
  for (const [d, from] of [[a, 0], [b, 300]]) {
    for (let i = from; i < from + 300; i++) d.lists.loudness[`https://a.b/${i}`] = { lufs: -10, seconds: 45 };
    await d.account.enter(yes);
  }
  await both();
  await both();
  const before = JSON.stringify(drive.files);
  await both();
  assert.equal(JSON.stringify(drive.files), before);
});

test('another tab going on to another account during a sync leaves that account out of it', async () => {
  const { a } = await pair();
  a.like('A - 1');
  await a.account.enter(yes);
  const api = a.drive.api.bind(a.drive);
  const before = JSON.stringify(a.drive.files);
  a.drive.api = () => ({
    ...api(),
    files: async () => {
      a.state = { ...a.state, account: { id: 'u2', email: '' }, files: {}, sent: '' };
      a.like('B - 1');
      return api().files();
    },
  });
  await a.account.sync();
  assert.equal(JSON.stringify(a.drive.files), before);
});

test('a song added after the lists could not be written stays', async () => {
  const { a, b, both } = await pair();
  a.like('A - 1');
  await a.account.enter(yes);
  await b.account.enter(yes);
  b.like('B - 1');
  await b.account.sync();
  a.full = true;
  await a.account.sync();
  a.full = false;
  a.like('A - 2');
  a.account.changed();
  await both();
  await both();
  assert.ok(a.liked().includes('A - 2') && a.liked().includes('B - 1') && a.liked() === b.liked());
});

test('beyond the measurements that stay a new one still goes along', async () => {
  const { a, b, both } = await pair();
  for (let i = 0; i < 500; i++) a.lists.loudness[`https://a.b/${i}`] = { lufs: -10, seconds: 45 };
  await a.account.enter(yes);
  await b.account.enter(yes);
  a.lists.loudness['https://a.b/new'] = { lufs: -12, seconds: 45 };
  await both();
  assert.equal(b.lists.loudness['https://a.b/new']?.lufs, -12);
});
