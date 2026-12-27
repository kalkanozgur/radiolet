// One <audio> element: playing, reconnecting, sleep, song titles and the system's media card.
// The rules are those of the Android app's RadioService.kt.
import { playable, playlist, streamTitle, tritonMount } from './logic.js';

const TITLE_EVERY = 15_000;
const RETRY = [1, 2, 5]; // seconds; the last one repeats
const STALL = 12_000;
const NO_ANSWER = 20_000;
const GIVE_UP = 30 * 60_000;

const once = (target, name) => new Promise((done) => target.addEventListener(name, done, { once: true }));

async function triton(mount) {
  const url = `https://np.tritondigital.com/public/nowplaying?mountName=${encodeURIComponent(mount)}&numberToFetch=1&eventType=track`;
  const answer = await (await fetch(url, { cache: 'no-store', signal: AbortSignal.timeout(10_000) })).text();
  const xml = new DOMParser().parseFromString(answer, 'text/xml');
  const of = (name) => xml.querySelector(`property[name="${name}"]`)?.textContent.trim() ?? '';
  const cover = of('track_cover_url');
  return {
    title: [of('track_artist_name'), of('cue_title')].filter(Boolean).join(' - '),
    cover: cover.startsWith('https://') && URL.canParse(cover) ? cover : '',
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
    if (!(have > interval && have >= interval + 1 + bytes[interval] * 16)) return null;
    return { title: streamTitle(bytes.subarray(interval + 1, interval + 1 + bytes[interval] * 16)), cover: '' };
  } finally {
    clearTimeout(timer);
    stop.abort();
  }
}

/**
 * State: station, status ('stopped' | 'connecting' | 'playing'), noAnswer, song, cover, sleepAt.
 * `changed` follows every change, `heard` every new song, `minute` every minute of sound.
 * `isName` says whether a title only repeats the station's name.
 */
export function createPlayer(audio, { changed, heard, minute, isName, step, cancelDiscovery }) {
  const state = { station: null, status: 'stopped', noAnswer: false, song: '', cover: '', sleepAt: 0 };
  let feed = null; // stops our own HLS reader
  let retry = 0;
  let tries = 0;
  let stall = 0;
  let buffering = false;
  let asked = 0;
  let round = 0; // one for every play and stop
  let silent = ''; // address whose titles the page may not read
  let since = 0; // when sound was last expected but missing
  let heardFor = 0; // milliseconds of sound not yet counted
  let ticked = Date.now();
  let started = null; // first uninterrupted playback, excluding buffering and retries

  function show() {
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
      artwork: state.cover || state.logo ? [{ src: state.cover || state.logo }] : [],
    });
    navigator.mediaSession.playbackState = state.status === 'stopped' ? 'paused' : 'playing';
  }

  function reset() {
    clearTimeout(retry);
    clearTimeout(stall);
    buffering = false;
    feed?.abort();
    feed = null;
  }

  function connect() {
    reset();
    state.status = 'connecting';
    since ||= Date.now();
    show();
    audio.src = playable(state.station.url);
    // A failure arrives as an error event; a refused autoplay only here.
    audio.play().catch((error) => error.name === 'NotAllowedError' && stop());
  }

  function play(station) {
    cancelDiscovery();
    Object.assign(state, { station, song: '', cover: '', logo: '', noAnswer: false });
    round++;
    heardFor = 0;
    started = null;
    since = 0;
    tries = 0;
    asked = 0;
    silent = '';
    connect();
    refresh();
  }

  // The address stays loaded: without it the media card goes away and the next play key
  // reaches some other player. A live stream is loaded again on the next play.
  function stop() {
    cancelDiscovery();
    round++;
    reset();
    since = 0;
    Object.assign(state, { status: 'stopped', noAnswer: false, song: '', cover: '', sleepAt: 0 });
    audio.pause();
    show();
  }

  /** The station left the list. */
  function clear() {
    stop();
    state.station = null;
    if ('mediaSession' in navigator) navigator.mediaSession.metadata = null;
    changed(state);
  }

  function lost() {
    started = false;
    if (state.status === 'stopped') return;
    reset();
    state.status = 'connecting';
    since ||= Date.now();
    show();
    retry = setTimeout(connect, RETRY[Math.min(tries++, RETRY.length - 1)] * 1000);
  }

  function sleep(minutes) {
    state.sleepAt = minutes && state.status !== 'stopped' ? Date.now() + minutes * 60_000 : 0;
    show();
  }

  // Timers may be slowed in the background, so everything is measured by the clock and the
  // playing audio also wakes us.
  function tick() {
    const now = Date.now();
    const passed = now - ticked;
    if (passed < 900) return;
    ticked = now;
    if (state.status === 'stopped') return;
    if (state.sleepAt && now >= state.sleepAt) return stop();
    if (state.status === 'playing') {
      heardFor += Math.min(passed, 10_000);
      if (heardFor >= 60_000) {
        heardFor -= 60_000;
        minute(state.station.url);
      }
    } else if (since) {
      if (now - since >= GIVE_UP) return stop();
      if (!state.noAnswer && now - since >= NO_ANSWER) {
        state.noAnswer = true;
        show();
      }
    }
    refresh();
  }

  // Chromium refuses HLS made of bare AAC pieces, but takes the pieces one by one.
  async function feedHls(url, signal) {
    const source = new MediaSource();
    const get = async (from) => {
      const response = await fetch(from, { cache: 'no-store', signal });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      return response;
    };
    const address = URL.createObjectURL(source);
    audio.src = address;
    await once(source, 'sourceopen');
    URL.revokeObjectURL(address);
    signal.throwIfAborted();
    const buffer = source.addSourceBuffer('audio/aac');
    buffer.mode = 'sequence';
    audio.play().catch((error) => error.name === 'NotAllowedError' && stop());
    let hops = 0;
    let media = url;
    let next = 0;
    while (!signal.aborted) {
      const response = await get(media);
      // Entries are relative to where a redirect ended up.
      const list = playlist(await response.text(), response.url);
      if (list.variant) {
        if (++hops > 5) throw new Error('too many variants');
        media = list.variant;
        continue;
      }
      hops = 0;
      for (const piece of list.segments.filter((s) => s.number >= next)) {
        const bytes = await (await get(piece.url)).arrayBuffer();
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
    if (Date.now() - asked < TITLE_EVERY) return;
    asked = Date.now();
    const mount = tritonMount(station.url);
    if (!mount && station.url.includes('.m3u8')) return; // HLS carries no ICY title
    let found;
    const mine = round;
    try {
      found = await (mount ? triton(mount) : icy(playable(station.url)));
    } catch (error) {
      if (mine !== round) return;
      // A TypeError while online means the server does not let pages read; asking again is noise.
      if (error instanceof TypeError && navigator.onLine && !mount) silent = station.url;
      return;
    }
    if (mine !== round) return;
    if (!found) silent = station.url;
    if (!found) return;
    const title = found.title && !isName(found.title, station.name) ? found.title : '';
    if (title === state.song) return;
    state.song = title;
    state.cover = title ? found.cover : '';
    show();
    if (title) heard(state);
  }

  audio.addEventListener('playing', () => {
    clearTimeout(stall);
    tries = 0;
    since = 0;
    buffering = false;
    if (state.status === 'stopped') return;
    if (state.status !== 'playing') ticked = Date.now();
    if (started === null) started = performance.now();
    state.status = 'playing';
    state.noAnswer = false;
    show();
  });
  audio.addEventListener('waiting', () => {
    clearTimeout(stall);
    if (state.status === 'stopped') return;
    stall = setTimeout(lost, STALL);
    if (state.status !== 'playing') return;
    started = false;
    state.status = 'connecting';
    buffering = true;
    since ||= Date.now();
    show();
  });
  // The system or a headset paused it; a live stream does not go on from old audio, so it stops.
  audio.addEventListener('pause', () => {
    if (!audio.paused || audio.ended || audio.error || state.status === 'stopped') return;
    // Our own HLS reader is paused until its source opens.
    if (feed && state.status !== 'playing' && !buffering) return;
    stop();
  });
  audio.addEventListener('ended', lost);
  audio.addEventListener('error', () => {
    started = false;
    if (state.status === 'stopped') return;
    const hls = !feed && state.station.url.includes('.m3u8') && globalThis.MediaSource?.isTypeSupported('audio/aac');
    if (!hls) return lost();
    feed = new AbortController();
    const { signal } = feed;
    feedHls(playable(state.station.url), signal).catch(() => signal.aborted || lost());
  });
  addEventListener('online', () => state.status === 'connecting' && connect());
  setInterval(tick, 1000);
  audio.addEventListener('timeupdate', tick);
  document.addEventListener('visibilitychange', tick);

  if ('mediaSession' in navigator) {
    const actions = {
      play: () => state.station && play(state.station),
      pause: stop,
      stop,
      previoustrack: () => step(-1),
      nexttrack: () => step(1),
    };
    for (const [action, run] of Object.entries(actions)) {
      try {
        navigator.mediaSession.setActionHandler(action, run);
      } catch {
        // This browser has no such button.
      }
    }
  }

  return {
    state,
    quickSkip() {
      if (state.status !== 'playing' || typeof started !== 'number' || audio.paused || audio.error) return false;
      const elapsed = performance.now() - started;
      return elapsed >= 3000 && elapsed < 20_000;
    },
    resetListening() {
      heardFor = 0;
      ticked = Date.now();
      started = false;
    },
    play,
    stop,
    clear,
    sleep,
    setLogo(url, logo) {
      if (state.station?.url !== url || state.logo === logo) return;
      state.logo = logo;
      show();
    },
    /** A cover found elsewhere for the current song. */
    setCover(song, cover) {
      if (state.song !== song || state.cover) return;
      state.cover = cover;
      show();
    },
  };
}
