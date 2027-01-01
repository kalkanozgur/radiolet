// Keeps the lists of this browser the same as those of the user's other devices (docs/data-format.md §4).
import { drive as realDrive, isFolder, signIn as realSignIn } from './google.js';
import { newId } from './lists.js';
import { apply, changes, cleared, fileOf, LIMIT, merge, withoutHistory } from './sync.js';

const OURS = /^radiolet-([0-9a-f]{16})\.txt$/;
const SOON = 30_000;
const OFTEN = 15 * 60_000;
const NOTHING = { favorites: [], lists: [], history: null, loudness: {} };

const digest = async (text) => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))), (b) => b.toString(16).padStart(2, '0')).join('');

/**
 * `store` reads and writes what is kept, and throws when it cannot: load() and save(state), key() and
 * setKey(key), local(history) and setLocal(lists). `tell` is called when there is something new to show.
 */
export function createAccount({ store, ms, text, tell, signIn = realSignIn, drive = realDrive, clock = Date.now }) {
  let soon;
  let running = null;
  let status = ''; // '', 'busy', 'done', 'again' (sign in once more), 'offline', 'full'

  const fresh = () => ({ device: store.load()?.device ?? newId(), account: null, signedIn: false, history: false, lines: [], seen: NOTHING, files: {} });
  const state = () => store.load() ?? fresh();
  /** Nothing of this account has been written down yet, so what was taken out elsewhere is not known. */
  const isNew = ({ seen }) => !seen.favorites.length && !seen.lists.length && !seen.history?.length;
  const at = ({ device, offset = 0 }) => ({ now: clock() + offset, device, ms });
  const show = (next) => {
    status = next;
    tell();
  };
  const key = () => {
    const kept = store.key();
    // Another tab may have gone on to another account; the key of this one is not for its songs.
    return kept?.until > clock() && kept.account === state().account?.id ? kept.token : null;
  };

  /** Writes down what changed here; needs no network. */
  function note() {
    const s = state();
    return !s.account || (!s.pending && isNew(s)) ? s : noted(s);
  }

  function noted(s) {
    if (s.pending) return put(s);
    const local = store.local(s.history);
    const next = { ...s, lines: changes(s.lines, local, s.seen, at(s)), seen: local };
    store.save(next);
    return next;
  }

  /** Writes the lists as the lines have them. */
  function put(s) {
    const was = state();
    store.save({ ...s, pending: true });
    try {
      store.setLocal(apply(s.lines, store.local(s.history), text));
    } catch (error) {
      // What did get written counts as changed here; songs added from now on are not written over.
      store.save(was);
      throw error;
    }
    const next = { ...s, pending: false, seen: store.local(s.history) };
    store.save(next);
    return next;
  }

  async function exchange() {
    const before = state();
    const token = key();
    if (!token) return 'again';
    const cloud = drive(token);
    // Another tab may go on to another account at any time; the key here is for this one.
    const same = (now) => now.signedIn && now.account.id === before.account.id;
    const files = await cloud.files();
    if (!same(state())) return '';
    let s = note();
    const name = `radiolet-${s.device}.txt`;
    let own = files.find((f) => f.name === name);
    let { offset } = s;
    const send = async (lines) => {
      const body = fileOf(s.device, lines);
      if (new TextEncoder().encode(body).length > LIMIT) return false;
      own = { ...own, ...(await cloud.write(own.id, body)) };
      // The clock of the server, as this page cannot read the date of an answer.
      offset = Date.parse(own.modifiedTime) - clock() || 0;
      return true;
    };
    if (!own) {
      const folder = files.find(isFolder) ?? (await cloud.folder('RadioLet'));
      own = await cloud.create(name, folder.id);
    }
    if (offset === undefined && !(await send(s.lines))) return 'full';
    const others = files.filter((f) => f.id !== own.id && OURS.test(f.name) && Number(f.size) <= LIMIT);
    const changed = others.filter((f) => f.md5Checksum !== s.files[f.id]);
    const read = await Promise.all(changed.map((f) => cloud.text(f.id)));

    // From here to the end of saving nothing waits, so nothing can change in between.
    s = { ...state(), offset };
    if (!same(s)) return '';
    // At first what was taken out elsewhere, so that the songs here come after it and stay.
    if (isNew(s)) s.lines = merge([fileOf(s.device, s.lines), ...read], at(s).now);
    s = noted(s);
    let lines = merge([fileOf(s.device, s.lines), ...read], at(s).now);
    if (!s.history) lines = withoutHistory(lines);
    // Allowed meanwhile: the files that were passed over have to be read for their history.
    const sums = s.history === before.history ? Object.fromEntries(others.map((f) => [f.id, f.md5Checksum])) : {};
    s = put({ ...s, lines, files: sums });

    const sum = await digest(lines.join('\n'));
    if (sum !== s.sent || own.md5Checksum !== s.own) {
      if (!(await send(lines))) return 'full';
      const now = state();
      // Signed out meanwhile: that is not taken back.
      if (same(now)) store.save({ ...now, offset, sent: sum, own: own.md5Checksum });
    }
    return 'done';
  }

  function sync() {
    clearTimeout(soon);
    if (!state().signedIn) return Promise.resolve();
    running ??= (async () => {
      show('busy');
      try {
        show(await exchange());
      } catch (error) {
        if (error.message === '401') store.setKey(null);
        show(error.message === '401' ? 'again' : 'offline');
      } finally {
        running = null;
      }
    })();
    return running;
  }

  return {
    get status() {
      return status;
    },
    get email() {
      const s = state();
      return s.signedIn ? s.account.email : '';
    },
    get history() {
      return state().history;
    },
    /** Whether a sync needs Google's page first, which only opens from a press. */
    get asleep() {
      return !key();
    },
    /** `mayAdd(email)` is asked before the songs here go to an account they were not in. */
    async enter(mayAdd) {
      const s = state();
      const fetched = await signIn(s.signedIn ? s.account.email : '');
      const account = await drive(fetched.token).account();
      const same = s.account?.id === account.id;
      if (!same && s.account && !(await mayAdd(account.email))) return;
      await running;
      if (state().account?.id !== s.account?.id) throw new Error('other account'); // By another tab.
      store.setKey({ ...fetched, account: account.id });
      store.save(same ? { ...state(), account, signedIn: true } : { ...fresh(), offset: s.offset, account, signedIn: true });
      await sync();
    },
    /** The lists and what is known of them stay, so the same account goes on where it was. */
    async leave(trash) {
      if (trash) {
        const token = key() ?? (await signIn(state().account.email)).token;
        const cloud = drive(token);
        if ((await cloud.account()).id !== state().account.id) throw new Error('other account');
        await running;
        // The folder takes its files along; one of them may lie elsewhere by now.
        const clear = async () => {
          for (const file of await cloud.files()) if (isFolder(file) || OURS.test(file.name)) await cloud.trash(file.id);
        };
        // No exchange begins meanwhile, which would write them anew.
        running = clear();
        await running.finally(() => (running = null));
      }
      await running;
      store.save({ ...state(), signedIn: false, files: {}, sent: '', own: '' });
      store.setKey(null);
      show('');
    },
    setHistory(on) {
      const s = note();
      // Files already read are read again, now with their history.
      store.save({ ...s, history: on, files: {}, seen: { ...s.seen, history: null }, lines: on ? s.lines : withoutHistory(s.lines) });
      return sync();
    },
    /** A list changed here. */
    changed() {
      if (!state().signedIn) return;
      try {
        note();
      } catch (error) {
        console.warn(error); // Found again by the next exchange.
      }
      clearTimeout(soon);
      soon = setTimeout(sync, SOON);
    },
    /** The user cleared the history, which goes for the other devices too. */
    cleared() {
      // Signed out, it is for this device alone.
      if (!state().signedIn || !state().history) return;
      const s = note();
      store.save({ ...s, lines: cleared(s.lines, at(s)) });
      clearTimeout(soon);
      soon = setTimeout(sync, SOON);
    },
    sync,
    start() {
      // Before anything changes in the lists, which would be taken for what was cut off.
      if (state().pending) {
        try {
          note();
        } catch (error) {
          console.warn(error);
        }
      }
      setInterval(sync, OFTEN);
      return sync();
    },
  };
}
