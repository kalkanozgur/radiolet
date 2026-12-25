// One <audio> element: playing, reconnecting, song titles and the system's media card.
import { playable, playlist, streamTitle, tritonMount } from './logic.js';

const TITLE_EVERY = 15_000;
const RETRY = [1, 2, 5, 10, 30]; // seconds
const STALL = 12_000;

const once = (target, name) => new Promise((done) => target.addEventListener(name, done, { once: true }));

async function triton(mount) {
  const url = `https://np.tritondigital.com/public/nowplaying?mountName=${encodeURIComponent(mount)}&numberToFetch=1&eventType=track`;
  const answer = await (await fetch(url, { cache: 'no-store', signal: AbortSignal.timeout(10_000) })).text();
  const xml = new DOMParser().parseFromString(answer, 'text/xml');
  const of = (name) => xml.querySelector(`property[name="${name}"]`)?.textContent.trim() ?? '';
  const cover = of('track_cover_url');
  return {
    title: [of('track_artist_name'), of('cue_title')].filter(Boolean).join(' - '),
    cover: cover.startsWith('https://') ? cover : '',
  };
}

// A second short connection: read up to the first metadata block, then drop it.
async function icy(url) {
  const stop = new AbortController();
  const timer = setTimeout(() => stop.abort(), 10_000);
  try {
    const response = await fetch(url, { headers: { 'Icy-MetaData': '1' }, cache: 'no-store', signal: stop.signal });
    const interval = Number(response.headers.get('icy-metaint'));
    if (!(interval > 0 && interval <= 65536)) return null;
    const reader = response.body.getReader();
    const bytes = new Uint8Array(interval + 1 + 255 * 16);
    let have = 0;
    while (have <= interval || have < interval + 1 + bytes[interval] * 16) {
      const { value, done } = await reader.read();
      if (done) break;
      const part = value.subarray(0, bytes.length - have);
      bytes.set(part, have);
      have += part.length;
    }
    return { title: streamTitle(bytes.subarray(interval + 1, interval + 1 + bytes[interval] * 16)), cover: '' };
  } finally {
    clearTimeout(timer);
    stop.abort();
  }
}

/**
 * `changed` is told after every change of station, state or song; `heard` once per new song.
 * `isName` says whether a title only repeats the station's name.
 */
export function createPlayer(audio, { changed, heard, isName, step }) {
  const state = { station: null, status: 'stopped', song: '', cover: '' };
  let feed = null; // stops our own HLS reader
  let retry = 0;
  let tries = 0;
  let stall = 0;
  let asked = 0;
  let silent = ''; // address whose titles the page may not read

  function show(status = state.status) {
    state.status = status;
    card();
    changed(state);
  }

  function card() {
    if (!('mediaSession' in navigator) || !state.station) return;
    const [artist, ...rest] = state.song.split(' - ');
    const title = rest.join(' - ');
    navigator.mediaSession.metadata = new MediaMetadata({
      title: title || state.song || state.station.name,
      artist: title ? artist : state.song ? state.station.name : '',
      artwork: state.cover ? [{ src: state.cover }] : [],
    });
  }

  function reset() {
    clearTimeout(retry);
    clearTimeout(stall);
    feed?.abort();
    feed = null;
  }

  function connect() {
    reset();
    show('connecting');
    audio.src = playable(state.station.url);
    // A failure arrives as an error event; a refused autoplay only here.
    audio.play().catch((error) => error.name === 'NotAllowedError' && stop());
  }

  function play(station) {
    if (state.station?.url !== station.url) Object.assign(state, { song: '', cover: '' });
    state.station = station;
    tries = 0;
    asked = 0;
    silent = '';
    connect();
    refresh();
  }

  // The address stays loaded: without it the media card goes away and the next play key
  // reaches some other player. A live stream is loaded again on the next play.
  function stop() {
    reset();
    audio.pause();
    show('stopped');
  }

  function lost() {
    if (state.status === 'stopped') return;
    reset();
    show('lost');
    retry = setTimeout(connect, RETRY[Math.min(tries++, RETRY.length - 1)] * 1000);
  }

  // Chromium refuses HLS made of bare AAC pieces, but takes the pieces one by one.
  async function feedHls(url, signal) {
    const source = new MediaSource();
    const text = async (from) => {
      const response = await fetch(from, { cache: 'no-store', signal });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      return response.text();
    };
    audio.src = URL.createObjectURL(source);
    await once(source, 'sourceopen');
    URL.revokeObjectURL(audio.src);
    signal.throwIfAborted();
    const buffer = source.addSourceBuffer('audio/aac');
    buffer.mode = 'sequence';
    audio.play().catch(() => {});
    let media = url;
    let next = 0;
    while (!signal.aborted) {
      const list = playlist(await text(media), media);
      if (list.variant) {
        media = list.variant;
        continue;
      }
      for (const piece of list.segments.filter((s) => s.number >= next)) {
        const bytes = await (await fetch(piece.url, { signal })).arrayBuffer();
        signal.throwIfAborted();
        buffer.appendBuffer(bytes);
        await once(buffer, 'updateend');
        next = piece.number + 1;
      }
      // What has been heard is dropped, or the buffer fills up.
      if (audio.currentTime > 60) {
        buffer.remove(0, audio.currentTime - 30);
        await once(buffer, 'updateend');
      }
      await new Promise((done) => setTimeout(done, 4000));
    }
  }

  async function refresh() {
    const { station, status } = state;
    if (!station || status === 'stopped' || silent === station.url) return;
    if (Date.now() - asked < TITLE_EVERY - 1000) return;
    asked = Date.now();
    const mount = tritonMount(station.url);
    if (!mount && station.url.includes('.m3u8')) return; // HLS carries no ICY title
    let found;
    try {
      found = await (mount ? triton(mount) : icy(playable(station.url)));
    } catch (error) {
      // A TypeError while online means the server does not let pages read; asking again is noise.
      if (error instanceof TypeError && navigator.onLine && !mount) silent = station.url;
      return;
    }
    if (!found) silent = station.url;
    if (state.station !== station || !found?.title || found.title === state.song) return;
    if (isName(found.title, station.name)) return;
    state.song = found.title;
    state.cover = found.cover;
    show();
    heard(state);
  }

  audio.addEventListener('playing', () => {
    clearTimeout(stall);
    tries = 0;
    if (state.status !== 'stopped') show('playing');
  });
  audio.addEventListener('waiting', () => {
    clearTimeout(stall);
    stall = setTimeout(lost, STALL);
  });
  audio.addEventListener('ended', lost);
  audio.addEventListener('error', () => {
    if (state.status === 'stopped') return;
    const hls = !feed && state.station.url.includes('.m3u8') && globalThis.MediaSource?.isTypeSupported('audio/aac');
    if (!hls) return lost();
    feed = new AbortController();
    const { signal } = feed;
    feedHls(playable(state.station.url), signal).catch(() => signal.aborted || lost());
  });
  addEventListener('online', () => state.status === 'lost' && connect());
  // Timers may be slowed in the background; the playing audio also wakes us.
  setInterval(refresh, TITLE_EVERY);
  audio.addEventListener('timeupdate', refresh);

  if ('mediaSession' in navigator) {
    const actions = {
      play: () => state.station && play(state.station),
      pause: stop,
      stop,
      previoustrack: () => step(-1),
      nexttrack: () => step(1),
    };
    for (const [action, run] of Object.entries(actions)) navigator.mediaSession.setActionHandler(action, run);
  }

  return {
    state,
    play,
    stop,
    /** A cover found elsewhere for the current song. */
    setCover(song, cover) {
      if (state.song !== song || state.cover) return;
      state.cover = cover;
      show();
    },
  };
}
