// Evens out how loud the stations are, by the rules of the Windows app's loudness.rs and
// testdata/loudness.txt: each is measured once and turned down by a fixed amount, never up.
// The page cannot reach the sound that plays, so a second connection is measured, where the
// station allows pages to read it.
import { playlist } from './logic.js';

const TARGET = -18;
// Seconds of sound after which a first value is used, and after which it is final.
const FIRST = 10;
export const ENOUGH = 45;
const MOST_BYTES = 4_000_000;

/** How much to turn a station down, in dB; `seconds` is 0 or missing while it is not measured. */
export const gain = ({ lufs = 0, seconds = 0, trim = 0 } = {}) => Math.min(0, (seconds ? TARGET - lufs : 0) + trim);

/** What a level in dB does to the amplitude. */
export const factor = (db) => 10 ** (db / 20);

/** The levels with one changed, the latest last; more than 500 are not kept. */
export function changed(levels, url, change) {
  const { [url]: old, ...rest } = levels;
  return Object.fromEntries([...Object.entries(rest), [url, { ...old, ...change }]].slice(-500));
}

/** LUFS by ITU-R BS.1770 of one array of samples for each channel; null for silence. */
export function loudness(channels, rate) {
  let k = Math.tan((Math.PI * 1681.974450955533) / rate);
  let q = 0.7071752369554196;
  const high = 10 ** (3.999843853973347 / 20);
  const band = high ** 0.4996667741545416;
  let a0 = 1 + k / q + k * k;
  const [b0, b1, b2] = [(high + (band * k) / q + k * k) / a0, (2 * (k * k - high)) / a0, (high - (band * k) / q + k * k) / a0];
  const [a1, a2] = [(2 * (k * k - 1)) / a0, (1 - k / q + k * k) / a0];
  k = Math.tan((Math.PI * 38.13547087602444) / rate);
  q = 0.5003270373238773;
  a0 = 1 + k / q + k * k;
  const [c1, c2] = [(2 * (k * k - 1)) / a0, (1 - k / q + k * k) / a0];

  const step = Math.floor(rate / 10);
  const tenths = new Float64Array(Math.floor(channels[0].length / step));
  // One channel comes out of both speakers.
  const weight = channels.length === 1 ? 2 : 1;
  for (const samples of channels) {
    let [s1, s2, p1, p2] = [0, 0, 0, 0];
    for (let tenth = 0, i = 0; tenth < tenths.length; tenth++) {
      let sum = 0;
      for (const end = i + step; i < end; i++) {
        const x = samples[i];
        const y = b0 * x + s1;
        s1 = b1 * x - a1 * y + s2;
        s2 = b2 * x - a2 * y;
        const z = y + p1;
        p1 = -2 * y - c1 * z + p2;
        p2 = y - c2 * z;
        sum += z * z;
      }
      tenths[tenth] += (sum * weight) / step;
    }
  }
  const level = (power) => -0.691 + 10 * Math.log10(power);
  const mean = (all) => all.reduce((a, b) => a + b, 0) / all.length;
  const loud = Array.from({ length: Math.max(0, tenths.length - 3) }, (_, i) => mean(tenths.subarray(i, i + 4))).filter((p) => level(p) > -70);
  if (!loud.length) return null;
  // Pauses and quiet talk between songs do not count.
  const gate = level(mean(loud)) - 10;
  return level(mean(loud.filter((p) => level(p) > gate)));
}

async function get(url, signal) {
  const response = await fetch(url, { cache: 'no-store', signal });
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return response;
}

/** The station's sound as it comes, in pieces. */
async function* sound(url, signal) {
  if (!url.includes('.m3u8')) {
    const reader = (await get(url, signal)).body.getReader();
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return;
      yield value;
    }
  }
  const seen = new Set();
  for (let round = 0; round < 40; round++) {
    const response = await get(url, signal);
    const list = playlist(await response.text(), response.url);
    if (list.variant) {
      url = list.variant;
      continue;
    }
    for (const piece of list.segments.filter((s) => !seen.has(s.url))) {
      seen.add(piece.url);
      yield new Uint8Array(await (await get(piece.url, signal)).arrayBuffer());
    }
    await new Promise((done) => setTimeout(done, 4000));
  }
}

/** Calls `measured(lufs, seconds)` soon and again for good; rejects where pages may not listen. */
export async function listen(url, signal, measured) {
  const stop = new AbortController();
  const parts = [];
  let size = 0;
  let due = FIRST;
  const since = performance.now();
  try {
    for await (const part of sound(url, AbortSignal.any([signal, stop.signal]))) {
      parts.push(part);
      size += part.length;
      // A live station sends at least as much sound as time goes by.
      const passed = (performance.now() - since) / 1000;
      if (passed < due && size < MOST_BYTES) continue;
      const heard = await new OfflineAudioContext(1, 1, 48_000).decodeAudioData(await new Blob(parts).arrayBuffer());
      signal.throwIfAborted();
      // The decoder may drop a piece at either end.
      const last = heard.duration >= ENOUGH - 2;
      const seconds = last ? ENOUGH : Math.floor(heard.duration);
      const lufs = loudness(Array.from({ length: heard.numberOfChannels }, (_, i) => heard.getChannelData(i)), heard.sampleRate);
      if (lufs !== null && seconds > 0) measured(Math.round(lufs * 10) / 10, seconds);
      if (last || size >= MOST_BYTES) return;
      due = passed + ENOUGH - heard.duration;
    }
  } finally {
    stop.abort();
  }
}
