// End-to-end check of the web app in a real Chrome, with the steps of software/tests/e2e.ps1:
// mouse and keys only, muted, own profile. The stations and the directory are stand-ins, so it
// needs no network and sends nothing anywhere.
// Usage: node web/e2e.mjs [folder for screenshots] [air | pages]; the two parts can run side by side.
// CHROME names another browser.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const out = resolve(process.argv[2] ?? mkdtempSync(join(tmpdir(), 'radiolet-web-')));
const part = process.argv[3];
mkdirSync(out, { recursive: true });
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
let failed = 0;
let passed = 0;
function check(name, ok, info = '') {
  ok ? passed++ : failed++;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}  ${info}`);
}

// --- the app's files and the stations ---

const RATE = 44100; // Chrome reads 32 KB blocks, so a slow stream would start late
const wav = Buffer.alloc(44);
wav.write('RIFF', 0);
wav.writeUInt32LE(0x7fffffff, 4);
wav.write('WAVEfmt ', 8);
[[16, 16], [22, 1], [24, RATE], [28, RATE], [32, 1], [34, 8]].forEach(([at, value]) => (at === 16 || at === 24 || at === 28 ? wav.writeUInt32LE(value, at) : wav.writeUInt16LE(value, at)));
wav.writeUInt16LE(1, 20);
wav.write('data', 36);
wav.writeUInt32LE(0x7fffff00, 40);
const tone = Buffer.from(Uint8Array.from({ length: RATE }, (_, i) => 128 + 20 * Math.sin((i * 2 * Math.PI * 440) / RATE)));

const TYPES = { html: 'text/html', js: 'text/javascript', css: 'text/css', svg: 'image/svg+xml', wasm: 'application/wasm', webmanifest: 'application/manifest+json' };
const app = new URL('./app/', import.meta.url);
const opened = {};
let song = 'Sanatçı - Şarkı 1';
let down = false;
const server = createServer((request, response) => {
  if (down) return request.socket.destroy();
  const { pathname } = new URL(request.url, 'http://localhost');
  const name = pathname === '/' ? 'index.html' : pathname.slice(1);
  const file = new URL(name, app);
  if (!file.href.startsWith(app.href) || !existsSync(file)) return response.writeHead(404).end();
  response.writeHead(200, { 'Content-Type': TYPES[name.split('.').pop()] ?? 'application/octet-stream' });
  response.end(readFileSync(file));
});
// On another address, as real stations are: the service worker keeps out of those.
const radio = createServer((request, response) => {
  const path = request.url;
  response.setHeader('Access-Control-Allow-Origin', '*');
  response.setHeader('Access-Control-Expose-Headers', 'icy-metaint');
  if (request.method === 'OPTIONS') return response.writeHead(204, { 'Access-Control-Allow-Headers': 'icy-metadata' }).end();
  if (path === '/dead') return; // takes the call, says nothing
  if (request.headers['icy-metadata']) {
    if (path !== '/titled') return response.writeHead(200, { 'Content-Type': 'audio/wav' }).end();
    const title = Buffer.from(`StreamTitle='${song}';`);
    const size = Math.ceil(title.length / 16);
    response.writeHead(200, { 'Content-Type': 'audio/wav', 'icy-metaint': '1000' });
    return response.end(Buffer.concat([tone.subarray(0, 1000), Buffer.from([size]), title, Buffer.alloc(size * 16 - title.length)]));
  }
  if (path === '/cover') return response.writeHead(200, { 'Content-Type': 'image/svg+xml' }).end('<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300"><rect width="300" height="300" fill="#c00000"/></svg>');
  // The app listens in once more to measure the loudness.
  if (request.headers['sec-fetch-dest'] !== 'empty') opened[path] = (opened[path] ?? 0) + 1;
  response.writeHead(200, { 'Content-Type': 'audio/wav' });
  response.write(Buffer.concat([wav, tone, tone, tone, tone]));
  const more = setInterval(() => response.write(tone), 1000);
  response.on('close', () => clearInterval(more));
  if (path === '/drop') setTimeout(() => response.destroy(), 1500);
});
for (const one of [server, radio]) await new Promise((done) => one.listen(0, '127.0.0.1', done));
const site = `http://127.0.0.1:${server.address().port}/`;
// The app plays everything over https; the browser is sent from there to the server above.
const RADIO = 'https://radio.test/';
const stream = (name) => RADIO + name;

const DIRECTORY = [
  ['TRT Haber', 'news', 'TR', 'turkish'],
  ['TRT Radyo Haber', 'news,talk', 'TR', 'turkish'],
  ['Caz Istanbul', 'jazz', 'TR', 'turkish'],
  ['Jazz World', 'jazz', 'US', 'english'],
  ['Alternative One', 'alternative,rock', 'GB', 'english'],
  ['Electronic Two', 'electronic', 'TR', 'english'],
  ['Electronic Three', 'electronic', 'DE', 'english'],
].map(([name, tags, countrycode, language], i) => ({ name, tags, countrycode, language, url_resolved: stream(`d${i}`), bitrate: 128, clickcount: 100 - i, favicon: '' }));

// The user's Drive, with what a television of the same account wrote.
const DRIVE = [{ id: 'tv', name: `radiolet-${'b'.repeat(16)}.txt`, mimeType: 'text/plain', text: `radiolet-sync\t1\t${'b'.repeat(16)}\tTV\n5\t${'b'.repeat(16)}\t+\tfav\ttv - song\t1798747200000\tEksen\tTV - Song\trock\n` }];
function google(url, { method, postData }) {
  const shown = ({ text, ...file }) => ({ ...file, ...(text !== undefined && { size: String(text.length), md5Checksum: `${text.length}${text.slice(-40)}` }), modifiedTime: new Date().toISOString() });
  if (url.pathname.endsWith('/about')) return { user: { permissionId: '7', emailAddress: 'someone@example.com' } };
  const file = DRIVE.find((f) => url.pathname.endsWith(`/${f.id}`));
  if (method === 'POST') return shown(DRIVE[DRIVE.push({ id: `f${DRIVE.length}`, text: '', ...JSON.parse(postData) }) - 1]);
  if (method === 'PATCH' && url.pathname.startsWith('/upload/')) file.text = postData;
  else if (method === 'PATCH') DRIVE.splice(DRIVE.indexOf(file), 1);
  else if (url.searchParams.get('alt') === 'media') return file.text;
  return file ? shown(file) : { files: DRIVE.map(shown) };
}

/** What the outside world answers; null for an address the app has no business with. */
function outside(request) {
  const url = new URL(request.url);
  const of = (name) => url.searchParams.get(name);
  if (url.hostname === 'www.googleapis.com') return request.method === 'OPTIONS' ? {} : google(url, request);
  if (url.hostname === 'all.api.radio-browser.info') {
    if (url.pathname.endsWith('/byurl')) return DIRECTORY.filter((s) => s.url_resolved === of('url'));
    return DIRECTORY.filter((s) =>
      (!of('name') || (of('nameExact') ? s.name === of('name') : s.name.toLowerCase().includes(of('name').toLowerCase()))) &&
      (!of('tag') || s.tags.split(',').includes(of('tag'))) &&
      (!of('countrycode') || s.countrycode === of('countrycode')) &&
      (!of('language') || s.language === of('language')));
  }
  if (url.hostname === 'itunes.apple.com') {
    return { results: of('term').toLowerCase() === 'radiohead' ? [{ artistName: 'Radiohead', primaryGenreName: 'Alternative' }] : [] };
  }
  if (url.hostname === 'musicbrainz.org') {
    if (url.pathname.endsWith('/artist')) return { artists: [] };
    if (url.pathname.includes('/artist/')) return { genres: [{ name: 'electronic', count: 2 }] };
    // Knows every song, on an album nobody scanned.
    const [, title, name] = /recording:"([^"]*)" AND artist:\(([^)]*)\)/.exec(of('query'));
    return { recordings: [{ title, 'artist-credit': [{ name, artist: { id: 'a' } }], 'first-release-date': '1997-05-21', releases: [] }] };
  }
  // Streams that stay silent, and the list of one of them.
  if (['ice6.somafm.com', 'dygedge.radyotvonline.net'].includes(url.hostname)) return {};
  if (url.hostname === 'somafm.com') {
    const now = Math.floor(Date.now() / 1000);
    return { songs: [{ title: 'Newest', artist: 'A', date: `${now - 60}` }, { title: 'Older', artist: 'B', date: `${now - 300}` }] };
  }
  return null;
}

// --- the browser ---

const chromePath = process.env.CHROME ?? [
  'C:/Program Files/Google/Chrome/Application/chrome.exe', '/usr/bin/google-chrome', '/usr/bin/chromium',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
].find(existsSync);
if (!chromePath) throw new Error('No Chrome found; set CHROME');
const profile = mkdtempSync(join(tmpdir(), 'radiolet-chrome-'));
const chrome = spawn(chromePath, ['--headless=new', '--mute-audio', '--no-first-run', '--disable-gpu', '--disable-extensions', '--remote-debugging-port=0', `--user-data-dir=${profile}`, 'about:blank'], { stdio: 'ignore' });
for (let i = 0; i < 100 && !existsSync(join(profile, 'DevToolsActivePort')); i++) await wait(200);
await wait(200);
const [port] = readFileSync(join(profile, 'DevToolsActivePort'), 'utf8').split('\n');
const target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === 'page');
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((done) => (socket.onopen = done));
const asked = new Map();
const errors = [];
const strangers = [];
const listeners = {};
let number = 0;
const send = (method, params = {}) => new Promise((done, fail) => {
  asked.set(++number, { done, fail, method });
  socket.send(JSON.stringify({ id: number, method, params }));
});
socket.onmessage = ({ data }) => {
  const { id, method, params, result, error } = JSON.parse(data);
  if (id) {
    const { done, fail, method: name } = asked.get(id);
    asked.delete(id);
    return error ? fail(new Error(`${name}: ${error.message}`)) : done(result);
  }
  listeners[method]?.(params);
};
listeners['Runtime.exceptionThrown'] = ({ exceptionDetails: e }) => errors.push(e.exception?.description ?? e.text);
listeners['Log.entryAdded'] = ({ entry }) => entry.source === 'security' && errors.push(entry.text);
listeners['Fetch.requestPaused'] = ({ requestId, request }) => {
  if (request.url.startsWith(RADIO)) {
    const url = request.url.replace(RADIO, `http://127.0.0.1:${radio.address().port}/`);
    return send('Fetch.continueRequest', { requestId, url }).catch(() => {});
  }
  const answer = outside(request);
  if (!answer) {
    strangers.push(request.url);
    return send('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' }).catch(() => {});
  }
  send('Fetch.fulfillRequest', {
    requestId, responseCode: 200, body: Buffer.from(typeof answer === 'string' ? answer : JSON.stringify(answer)).toString('base64'),
    responseHeaders: [{ name: 'Access-Control-Allow-Origin', value: '*' }, { name: 'Access-Control-Allow-Headers', value: 'authorization, content-type' }, { name: 'Access-Control-Allow-Methods', value: 'PATCH' }, { name: 'Content-Type', value: 'application/json' }],
  }).catch(() => {}); // The page gave up on it meanwhile.
};
for (const domain of ['Page', 'Runtime', 'Log', 'DOM']) await send(`${domain}.enable`);
await send('Fetch.enable', { patterns: [{ urlPattern: 'https://*' }] });
await send('Browser.grantPermissions', { permissions: ['clipboardReadWrite', 'clipboardSanitizedWrite'] });
await send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: out });
const { userAgent } = await send('Browser.getVersion');
const plain = userAgent.replace('Headless', '');
await send('Emulation.setUserAgentOverride', { userAgent: plain, acceptLanguage: 'tr-TR' });
// What the page wanted opened outside the browser.
const launched = [];
listeners['Page.frameRequestedNavigation'] = ({ url }) => /^(radiolet|intent):/.test(url) && launched.push(url);
await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'dark' }] });
// Song searches would open real sites; they are written down instead.
// Google's page answers yes at once, as its way back does.
await send('Page.addScriptToEvaluateOnNewDocument', { source: `window.went = []; window.open = (url) => {
  went.push(url);
  if (!url.startsWith('https://accounts.google.com/')) return null;
  const asked = new URL(url).searchParams;
  setTimeout(() => new BroadcastChannel('radiolet-' + asked.get('state')).postMessage({ state: asked.get('state'), access_token: 'key', expires_in: '3600', scope: asked.get('scope') }), 50);
  return {};
};` });

const size = (width, height) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
async function run(code) {
  const { result, exceptionDetails: e } = await send('Runtime.evaluate', { expression: code, awaitPromise: true, returnByValue: true });
  if (e) throw new Error(`${e.exception?.description ?? e.text} in ${code}`);
  return result.value;
}
async function until(code, ms = 5000) {
  for (const end = Date.now() + ms; ; await wait(100)) {
    const value = await run(code).catch(() => false);
    if (value || Date.now() > end) return value;
  }
}
async function go(address) {
  await send('Page.navigate', { url: 'about:blank' });
  await send('Page.navigate', { url: address });
  await until(`document.readyState === 'complete' && !!document.querySelector('#toggle')?.onclick`);
  await wait(300);
}
async function shot(name) {
  await wait(250);
  writeFileSync(join(out, `${name}.png`), Buffer.from((await send('Page.captureScreenshot')).data, 'base64'));
}
/** A real click where the element is; one that is hidden or covered fails. `words` picks among several. */
async function click(selector, words = '', { button = 'left', part = 0.5 } = {}) {
  const find = `[...document.querySelectorAll(${JSON.stringify(selector)})].find((e) => e.checkVisibility() && (e.textContent + (e.ariaLabel ?? '')).includes(${JSON.stringify(words)}))`;
  const at = await run(`(() => { const e = ${find}; if (!e) return null; e.scrollIntoView({ block: 'nearest' }); const r = e.getBoundingClientRect(); const x = r.left + r.width * ${part}, y = r.top + r.height / 2; const top = document.elementFromPoint(x, y); return { x, y, free: e === top || e.contains(top) }; })()`);
  if (!at?.free) throw new Error(`${selector} "${words}" is ${at ? 'covered' : 'not there'}`);
  for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x: at.x, y: at.y, button, clickCount: 1 });
  await wait(250);
}
const CODES = { Enter: 13, Escape: 27, ' ': 32, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Backspace: 8 };
async function key(name, times = 1) {
  const event = { key: name, windowsVirtualKeyCode: CODES[name] ?? (name.length === 1 ? name.toUpperCase().charCodeAt(0) : 0), ...(name === 'Enter' && { text: '\r' }), ...(name.length === 1 && { text: name }) };
  // Held down, a key repeats.
  for (let i = 0; i < times; i++) await send('Input.dispatchKeyEvent', { type: 'keyDown', autoRepeat: i > 0, ...event });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event, text: undefined });
  await wait(150);
}
const type = (text) => send('Input.insertText', { text });
const text = (selector) => run(`document.querySelector(${JSON.stringify(selector)}).textContent`);
const kept = (name) => run(`JSON.parse(localStorage.getItem('radiolet.${name}'))`);
const names = () => run(`[...document.querySelectorAll('#list .row')].map((r) => r.dataset.name).join()`);
const focused = () => run(`document.activeElement.dataset.name ?? (document.activeElement.id || document.activeElement.textContent)`);
const playingNow = () => run(`document.querySelector('#list [aria-current=true]')?.dataset.name ?? ''`);
/** Sound moves on. */
const plays = async (ms = 6000) => (await until(`document.querySelector('#status').textContent.includes('Çalıyor') && !document.querySelector('#audio').paused`, ms)) && run(`(async () => { const a = document.querySelector('#audio'), was = a.currentTime; await new Promise((d) => setTimeout(d, 700)); return a.currentTime > was; })()`);
const fits = () => run(`document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('.option, .title h1, .title button')].filter((e) => e.checkVisibility()).every((e) => { const r = e.getBoundingClientRect(); const s = e.querySelector('span')?.getBoundingClientRect(); return r.right <= innerWidth + 0.5 && r.height < 110 && (!s || s.height < 60); })`);
const setting = (name) => run(`[...document.querySelectorAll('.option')].find((o) => o.textContent.includes(${JSON.stringify(name)}))?.getAttribute('aria-checked')`);
const settingCounts = new Map();
async function section(id) {
  if (await run("location.hash.startsWith('#settings/')")) await key('Escape');
  check('back at settings before ' + id, (await run('location.hash')) === '#settings');
  const selector = '#options [data-section="' + id + '"]';
  const title = await text(selector + ' span');
  await click(selector);
  settingCounts.set(id, await run("document.querySelectorAll('#options .option').length"));
  const address = (await run('location.hash')) === '#settings/' + id;
  check('settings section ' + id, address && (await text('#settings h1')) === title && await fits());
}
const background = () => run('getComputedStyle(document.body).backgroundColor');

try {
  await size(400, 860);
  const list = [['Bir', 'one'], ['İki', 'two'], ['Titled', 'titled']].map(([n, s]) => `${n} | ${stream(s)}`).join('\n');
  await go(`${site}#station=Bir`);
  if (part !== 'pages') check('who first comes by a link gets its question', (await run(`document.querySelector('#ask').open`)) && (await text('#question')).includes('Bir'), await run('location.hash'));
  await go(site);
  if (part !== 'pages') {
    check('the first visit tells how it is used', (await run('location.hash')) === '#guide' && (await text('#guide h2')) === 'Nasıl kullanılır' && (await fits()), await text('#guide h2'));
    await shot('guide');
    await click('#guide-done');
    check('and leads to the radio', (await run('location.hash')) === '' && (await run(`!document.querySelector('#main').hidden`)));
    check('the page opens with the default list', (await run(`document.querySelectorAll('#list .row').length`)) > 3, await names());
    await shot('main');

    await run(`localStorage.setItem('radiolet.list', JSON.stringify(${JSON.stringify(`# yorum\n${list}`)}))`);
    await go(site);
    for (const name of ['Bir', 'İki']) {
      await click('#list .row', name);
      check(`${name} plays`, (await plays()) && (await playingNow()) === name);
    }
    await click('#toggle');
    check('stop is silent and says so', (await run(`document.querySelector('#audio').paused`)) && (await text('#status')).includes('Durdu'), await text('#status'));
    await click('#toggle');
    check('play goes on with the last station', (await plays()) && (await playingNow()) === 'İki');
    await click('#list .row', 'İki');
    check('a click on the playing row stops it', await run(`document.querySelector('#audio').paused`));

    await click('#list .row', 'Bir');
    await click('#previous');
    const before = await playingNow();
    await click('#next');
    check('previous and next go around the list', before === 'Titled' && (await playingNow()) === 'Bir', `${before}, ${await playingNow()}`);

    await click('#volume', '', { part: 0.3 });
    const quiet = await run(`Math.round(document.querySelector('#audio').volume * 100)`);
    await key('ArrowRight');
    const louder = await run(`Math.round(document.querySelector('#audio').volume * 100)`);
    await click('#list .row', 'İki');
    const other = await run(`document.querySelector('#volume').value`);
    await click('#list .row', 'Bir');
    check('a click and the arrows set the volume', Math.abs(quiet - 30) < 5 && louder === quiet + 1, `${quiet}, ${louder}`);
    check('one volume serves every station while their loudness is evened out', Number(await run(`document.querySelector('#volume').value`)) === louder && Number(other) === louder, `${other}, ${louder}`);
    // The tone is at -16.8 LUFS, so it goes down to 87 % of what the slider says.
    for (const end = Date.now() + 20_000; !(await run(`localStorage.getItem('radiolet.loudness')`)) && Date.now() < end; ) await wait(300);
    await wait(600);
    const level = await run(`localStorage.getItem('radiolet.loudness')`);
    const down = await run(`document.querySelector('#audio').volume * 100 / document.querySelector('#volume').value`);
    check('a loud station is measured and turned down', /"lufs":-16\.[7-9]/.test(level) && Math.abs(down - 0.87) < 0.02, `${level} ${down}`);
    await run('document.activeElement.blur()');
    await key('m');
    const muted = await run(`document.querySelector('#audio').muted`);
    await key('m');
    check('m mutes and unmutes', muted && !(await run(`document.querySelector('#audio').muted`)));
    await key(' ');
    check('space stops', await run(`document.querySelector('#audio').paused`));

    await click('#list .row', 'Bir');
    await click('#sleep');
    await shot('sleep');
    await click('#popup button', '15 dakika');
    check('the sleep timer shows on the card', (await text('#status')).includes('uyku'), await text('#status'));

    // Titles, history and favorites.
    await click('#list .row', 'Titled');
    check('the song and its artist show', (await until(`document.querySelector('#title').textContent === 'Şarkı 1'`, 8000)) && (await text('#artist')) === 'Sanatçı');
    check('the station is marked as naming songs', await run(`!!document.querySelector('#list .row[data-name=Titled] .note')`));
    await click('#song');
    check('a click looks the song up', (await run('went.at(-1)')).startsWith('https://open.spotify.com/search/Sanat'), await run('went.at(-1)'));
    await click('#like');
    await shot('playing');
    song = 'Sanatçı - Şarkı 2';
    check('a new song replaces it', await until(`document.querySelector('#title').textContent === 'Şarkı 2'`, 20_000));
    await click('#open-history');
    check('history lists both, the newest first', (await run(`[...document.querySelectorAll('#songs .row')].map((r) => r.textContent.match(/Şarkı \\d/)[0]).join()`)) === 'Şarkı 2,Şarkı 1');
    check('with genre and year', await until(`document.querySelector('#songs small').textContent.includes('Electronic · 1997')`, 10_000), await text('#songs small'));
    check('history fits its page', await fits());
    await shot('history');
    // The card of a song: the cover, and beside it the words.
    await run(`{ const all = JSON.parse(localStorage['radiolet.history']); all.at(-1).cover = '${RADIO}cover'; localStorage['radiolet.history'] = JSON.stringify(all); navigator.canShare = () => true; navigator.share = async (what) => { window.shared = what; }; }`);
    await click('#favorites');
    await click('#all');
    await click('#songs .more');
    await click('#popup button', 'Paylaş');
    const middle = `document.querySelector('#share canvas').getContext('2d').getImageData(210, 210, 1, 1).data.join()`;
    check('the card of a song has its cover', await until(`${middle} === '192,0,0,255'`), await run(middle));
    await wait(200);
    await shot('share-song');
    await click('#share button', 'Cihazda paylaş');
    const sent = await until(`window.shared && createImageBitmap(shared.files[0]).then((p) => [shared.files[0].type, p.width, p.height, shared.text].join('|'))`);
    check('and goes out as a picture with the words', new RegExp(`^image/jpeg\\|800\\|420\\|🎵 Sanatçı - Şarkı 2\n📻 Titled\n${site}#song=`).test(sent), sent);
    await click('#share button', 'Resmi kopyala');
    check('or to the clipboard', await until(`document.querySelector('#share [role=status]').textContent === 'Resim kopyalandı.'`), await text('#share [role=status]'));
    await click('#share button', 'Kapat');
    await click('#favorites');
    check('favorites has the liked one', (await run(`document.querySelectorAll('#songs .row').length`)) === 1 && (await text('#songs .row')).includes('Şarkı 1'));
    await shot('favorites');
    await click('#list-more');
    await click('#popup button', 'Spotify’a aktar');
    check('Spotify asks before it connects', (await text('#playlist')).includes('Client ID') && (await text('#playlist')).includes('Sanatçı - Şarkı 1') && (await run('went.length')) === 1);
    await shot('spotify');
    await click('#playlist button', 'Kapat');
    await click('#songs .icon', 'favorilerden çıkar');
    check('without favorites Spotify is not offered', await run(`document.querySelector('#list-more').disabled`));
    await click('#on-air');
    check('a station without a list has what was heard of it', (await run(`document.querySelectorAll('#songs .row').length`)) === 2 && (await text('#songs-note')) === 'Titled: burada duyduğun şarkılar', await text('#songs-note'));
    await click('#all');
    await key('Escape');
    await click('#menu');
    await section('songs');
    await click('.option', 'Şarkı geçmişi tut');
    await click('.option', 'Şarkı geçmişini sil');
    await shot('clear');
    await click('#answers button', 'Vazgeç');
    check('the history stays when it is switched off, and after a no', (await kept('history')).length > 0);
    await click('.option', 'Şarkı geçmişini sil');
    await click('#answers button', 'Sil');
    check('the history is deleted after a yes', !(await kept('history'))?.length);
    await click('.option', 'Şarkı geçmişi tut');
    await key('Escape');
    await key('Escape');
    check('Escape goes back to the list', await run(`document.querySelector('#main').checkVisibility()`));

    // Trouble on the air.
    await run(`localStorage.setItem('radiolet.list', JSON.stringify(${JSON.stringify(`${list}\nDrop | ${stream('drop')}\nDead | ${stream('dead')}\nSoma | https://ice6.somafm.com/u80s-128-mp3\nEksen | https://dygedge.radyotvonline.net/radyoeksen/playlist.m3u8`)}))`);
    await go(site);
    await click('#list .row', 'Soma');
    await click('#open-history');
    await click('#on-air');
    check('the songs a station played', await until(`[...document.querySelectorAll('#songs .row')].map((r) => r.querySelector('span:nth-child(2)').firstChild.data).join() === 'A - Newest,B - Older'`) && (await text('#songs-note')) === 'Soma: radyonun son çaldıkları', await text('#songs-note'));
    check('the three tabs fit', await fits());
    await shot('on-air');
    await key('Escape');
    await click('#list .row', 'Eksen');
    await click('#open-history');
    await click('#on-air');
    check('Radyo Eksen has its page instead', (await run(`document.querySelector('#songs-note a').href`)) === 'https://radioeksen.com/');
    await key('Escape');
    await click('#list .row', 'Drop');
    for (const end = Date.now() + 15_000; (opened['/drop'] ?? 0) < 2 && Date.now() < end; ) await wait(200);
    check('reconnects after a drop', opened['/drop'] >= 2, opened['/drop']);
    await click('#list .row', 'Dead');
    check('a dead station is connecting', (await text('#status')).includes('Bağlanıyor'), await text('#status'));
    check('then says there is no answer', await until(`document.querySelector('#status').textContent.includes('yanıt vermiyor')`, 25_000));
    await click('#toggle');
  }
  if (part !== 'air') {
    await run(`localStorage.setItem('radiolet.list', JSON.stringify(${JSON.stringify(`${list}\nDrop | ${stream('drop')}\nDead | ${stream('dead')}`)}))`);
    await go(site);
    // The station's menu.
    await click('#list .more', 'İki');
    await click('#popup button', 'Yukarı taşı');
    check('a station moves up', (await names()).startsWith('İki,Bir'), await names());
    await click('#list .row', 'İki', { button: 'right' });
    await click('#popup button', 'Düzenle');
    await run(`document.querySelector('#name').select()`);
    await type('Yeni ad');
    await shot('edit');
    await click('#save');
    check('and is renamed', (await names()).startsWith('Yeni ad,Bir'), await names());
    await click('#list .more', 'Dead');
    await click('#popup button', 'Sil');
    await click('#answers button', 'Vazgeç');
    const still = await names();
    await click('#list .more', 'Dead');
    await click('#popup button', 'Sil');
    await click('#answers button', 'Sil');
    check('deleting asks first', still.includes('Dead') && !(await names()).includes('Dead'));
    await click('#list .more', 'Yeni ad');
    await click('#popup button', 'Paylaş');
    const link = await run(`document.querySelector('#share input[readonly]').value`);
    check('a station gives its link', link === `${site}#station=Yeni%20ad` || link === `${site}#station=Yeni+ad`, link);
    await wait(300);
    await shot('share');
    await click('#share button', 'Kapat');
    await go(link);
    const asks = async (platform) => {
      launched.length = 0;
      await send('Emulation.setUserAgentOverride', { userAgent: plain, acceptLanguage: 'tr-TR', userAgentMetadata: { platform, platformVersion: '', architecture: '', model: '', mobile: false, brands: [] } });
      await go(link);
      return `${launched.join()} ${await run(`[...document.querySelectorAll('#answers button')].map((b) => b.textContent).join()`)}`;
    };
    const onWindows = await asks('Windows');
    check('on Windows the app is asked for, the page stays', /^radiolet:#station=Yeni\+ad Kapat,Çal$/.test(onWindows), onWindows);
    const onAndroid = await asks('Android');
    check('on Android it is offered', onAndroid === ' Kapat,Uygulamada aç,Çal', onAndroid);
    await shot('shared-android');
    await click('#answers button', 'Uygulamada aç');
    check('and a press asks for it', await until(`true`) && launched.join().startsWith('intent://kalkanozgur.github.io/radiolet/#station=Yeni+ad#Intent;'), launched.join());
    await asks('');
    check('the link asks before it plays', (await text('#question')).includes('Yeni ad') && (await run(`document.querySelector('#audio').paused`)));
    await click('#answers button', 'Çal');
    check('and plays after a yes', (await plays()) && (await playingNow()) === 'Yeni ad');
    await click('#toggle');

    // Search.
    await click('#open-search');
    await type('trt haber');
    check('search finds stations while typing', await until(`document.querySelectorAll('#results .row').length === 1`), await text('#search-status'));
    check('search fits its page', await fits());
    const had = (await names()).split(',').length;
    await click('#results .row');
    check('a click listens to a result', await plays());
    check('without adding it', (await names()).split(',').length === had);
    await click('#results .icon');
    check('the plus adds it', (await names()).endsWith('TRT Haber'), await names());
    await shot('search');
    for (const [words, station] of [['jazz', 'Jazz World'], ['Radiohead', 'Alternative One']]) {
      await run(`document.querySelector('#query').select()`);
      await type(words);
      await key('Enter');
      check(`Enter finds stations for ${words}`, await until(`document.querySelector('#results').textContent.includes(${JSON.stringify(station)})`), await text('#search-status'));
    }
    await click('#second');
    await run(`document.querySelector('#query').select()`);
    await type('jazz');
    await key('Enter');
    check('the country button narrows it', await until(`(() => { const found = document.querySelector('#results').textContent; return found.includes('Caz Istanbul') && !found.includes('Jazz World'); })()`), await text('#second'));
    await click('#search .back');
    // The browser goes back a moment later, so every step back is waited for.
    check('back returns to the list', await until(`document.querySelector('#main').checkVisibility()`));

    // Suggestions and settings.
    await click('#discover');
    check('discover asks for the suggestions first', (await run(`document.querySelector('#allow').checkVisibility()`)) && !(await kept('settings')).listening);
    await click('#styles');
    await click('#choose .pick', 'Caz');
    await click('#choose button', 'Kaydet');
    check('a style alone brings suggestions', (await until(`document.querySelector('#results').textContent.includes('Caz Istanbul')`)) && !(await kept('settings')).listening, await text('#search-status'));
    check('and is named above them', (await text('#styles')) === 'Sevdiğin tarzlar: Caz', await text('#styles'));
    await shot('styles-search');
    await click('#styles');
    await click('#choose .pick', 'Caz');
    await click('#choose button', 'Kaydet');
    check('without one they are asked for again', (await until(`document.querySelector('#allow').checkVisibility()`)) && (await kept('settings')).priority === 'smart');
    await click('#search .back');
    await until(`document.querySelector('#main').checkVisibility()`);
    await click('#menu');
    const sixRows = () => run("document.querySelectorAll('#options .option').length === 6");
    check('the gear opens the settings page', (await run('location.hash')) === '#settings' && await sixRows());
    check('settings fit the page', await fits());
    await section('play');
    check('playback keeps the volume setting', (await setting('Ses düzeyini dengele')) === 'true');
    await key('Escape');
    await shot('settings');
    await section('picks');
    await click('.option', 'Akıllı Next');
    check('Smart Next turns the suggestions on', (await setting('Akıllı Next')) === 'true' && (await setting('Öneri için geçmiş tut')) === 'true');
    await click('.option', 'Öneri için geçmiş tut');
    check('and goes off with them', (await setting('Akıllı Next')) === 'false');
    await click('.option', 'Akıllı Next');
    await click('.option', 'Öneri önceliği');
    await shot('priority');
    await click('#choose .pick', 'Tercihlerim');
    check('preferences ask for the styles', await until(`document.querySelector('#choose[open]')?.textContent.includes('Sevdiğin tarzlar')`));
    for (const name of ['Ambient', 'Blues', 'Dream pop', 'Elektronik', 'Folk', 'House']) await click('#choose .pick', name);
    check('six styles are the most', (await run(`document.querySelectorAll('#choose .pick:disabled').length`)) === 18);
    await shot('styles');
    await click('#choose button', 'Kaydet');
    check('all styles are kept and shown', (await kept('settings')).styles.length === 6 && (await kept('settings')).priority === 'preferences');
    check('and their row still fits', await fits());
    await shot('settings-discovery');
    await click('.option', 'Sevdiğin tarzlar');
    await click('#choose .pick', 'Folk');
    await click('#choose button', 'Vazgeç');
    check('cancel changes nothing', (await kept('settings')).styles.length === 6);
    await section('songs');
    await click('.option', 'Şarkı arama servisi');
    await click('#choose .pick', 'YouTube Music');
    check('the song service changes', (await kept('settings')).service === 2);
    await section('look');
    const looks = {};
    for (const [name, value] of [['Koyu', 'dark'], ['AMOLED', 'amoled'], ['Açık', 'light']]) {
      if (name === 'AMOLED') await click('.option', name);
      else {
        await click('.option', 'Tema');
        await click('#choose .pick', name);
      }
      looks[value] = await background();
      await shot(`theme-${value}`);
    }
    check('the themes differ: grey, black, white', Object.values(looks).join(' ') === 'rgb(32, 32, 32) rgb(0, 0, 0) rgb(255, 255, 255)', Object.values(looks).join(' '));
    await section('stations');
    await click('.option', 'Listeyi dosyaya kaydet');
    for (let i = 0; i < 30 && !existsSync(join(out, 'stations.txt')); i++) await wait(100);
    check('the list is exported', existsSync(join(out, 'stations.txt')) && readFileSync(join(out, 'stations.txt'), 'utf8') === (await kept('list')));
    writeFileSync(join(out, 'import.txt'), `# benim\nİçeri | ${stream('in')}\n`);
    const { root } = await send('DOM.getDocument');
    const { nodeId } = await send('DOM.querySelector', { nodeId: root.nodeId, selector: '#file' });
    await send('DOM.setFileInputFiles', { nodeId, files: [join(out, 'import.txt')] });
    await until(`document.querySelector('#ask').open`);
    await click('#answers button', 'Sona ekle');
    check('a list is imported', (await names()).endsWith('İçeri'), await names());
    await key('Escape');
    await click('#open-about');
    check('i opens About', (await run('location.hash')) === '#about' && (await text('#about')).includes('MIT') && (await fits()), await text('#version'));
    await shot('about');
    await run(`navigator.share = async ({ url }) => { window.shared = url; }`);
    await click('#share-app');
    check('About shares the address of the app', (await run('window.shared')) === site, await run('window.shared'));
    check('About leads to the form', /\/feedback#web\/\d+\.\d+\.\d+$/.test(await run('document.getElementById("feedback").href')), await run('document.getElementById("feedback").href'));
    check('About leads to the privacy policy', (await run(`document.getElementById('privacy').href.endsWith('/privacy') && fetch('privacy.html').then((r) => r.text())`)).includes('drive.file'));
    await click('#open-guide');
    check('the guide is found in About', (await run('location.hash')) === '#guide' && (await run(`document.querySelector('#guide-new').checkVisibility()`)));
    await click('#guide .back');
    check('back from the guide to About', await until(`location.hash === '#about' && document.activeElement.id === 'open-guide'`), await focused());
    await click('#about .back');
    check('back from About to the settings', await until(`location.hash === '#settings' && document.activeElement.id === 'open-about'`), await focused());
    await section('look');
    await click('.option', 'Dil');
    await click('#choose .pick', 'English');
    const english = "document.querySelector('#settings h1').textContent === 'Look and language'";
    check('the language changes in place', await until(english + " && document.querySelector('#options').textContent.includes('Theme')"));
    check('English fits too', await fits());
    await shot('settings-english');
    await click('.option', 'Dil');
    await click('#choose .pick', 'Türkçe');
    // The page itself is in Turkish, so wait for what the script adds.
    await until(`document.querySelector('#options').textContent.includes('Tema')`);
    await key('Escape');
    await key('Escape');
    check('Escape leaves the settings', await run(`document.querySelector('#main').checkVisibility()`));

    // Discovery.
    await click('#list .row', 'Bir');
    await plays();
    await click('#discover');
    const found = await until(`document.querySelector('#keep').checkVisibility() && document.querySelector('#title').textContent`);
    check('discover plays a station of the styles', /Electronic/.test(found) && (await plays()), found);
    check('Next is marked as smart', await run(`document.querySelector('#next').classList.contains('smart')`));
    await click('#smart');
    check('its button leads Next back to the list', !(await run(`document.querySelector('#next').classList.contains('smart')`)) && (await text('#toast')) === 'Sonraki artık listende ilerler.', await text('#toast'));
    await click('#smart');
    check('and to suggestions again', await run(`document.querySelector('#next').classList.contains('smart') && document.querySelector('#smart').getAttribute('aria-pressed') === 'true'`));
    await click('#next');
    const second = await until(`(() => { const now = document.querySelector('#title').textContent; return now !== ${JSON.stringify(found)} && now; })()`);
    check('Smart Next plays another suggestion', /Electronic/.test(second), second);
    await shot('discover');
    await click('#never');
    check('a refused one goes, another comes', (await until(`document.querySelector('#title').textContent === ${JSON.stringify(found)}`)) && (await kept('unwanted')).map((s) => s.name).join() === second, await text('#title'));
    await click('#keep');
    check('the suggestion can be added', (await names()).endsWith(found));
    check('then there is nothing left to refuse', !(await run(`document.querySelector('#never').checkVisibility()`)));
    await click('#menu');
    await section('picks');
    await click('.option', 'Önerilmeyenler');
    await click('#choose .pick', second);
    await click('#choose button', 'Kaydet');
    check('the settings take a refusal back', (await kept('unwanted')).length === 0 && !(await text('#options')).includes('Önerilmeyenler'));
    await key('Escape');
    await key('Escape');
    await until(`document.querySelector('#main').checkVisibility()`);
    await click('#previous');
    check('previous stays in the list', await until(`!!document.querySelector('#list [aria-current=true]')`), await playingNow());
    await click('#toggle');

    // Off, wide and on a television.
    await until('navigator.serviceWorker.controller || navigator.serviceWorker.ready.then(() => true)');
    await wait(500);
    down = true;
    await go(site);
    check('opens without a network', (await run(`document.querySelectorAll('#list .row').length`)) > 3);
    down = false;
    await size(1280, 800);
    await go(`${site}#settings`);
    check('settings open by their address on a wide screen', await sixRows() && await fits());
    await shot('wide-settings');
    await size(1920, 1080);
    await go(`${site}?tv=1`);
    await key('ArrowDown');
    const row = await focused();
    await key('Enter');
    check('the remote walks and plays', (await plays()) && (await playingNow()) === row, row);
    await key('Enter', 4);
    check('OK held down opens the menu', await run(`document.querySelector('#popup').open`));
    await key('Escape');
    await shot('tv');
    for (let i = 0; i < 12 && (await focused()) !== 'open-search'; i++) await key('ArrowUp');
    for (let i = 0; i < 3 && (await focused()) !== 'menu'; i++) await key(i ? 'ArrowRight' : 'ArrowUp');
    await key('Enter');
    check('the remote reaches the settings', (await run('location.hash')) === '#settings', await focused());
    check('without a song search on a television', (await run(`document.querySelector('#options').textContent.includes('Şarkı arama servisi')`)) === false);
    const seen = [];
    for (let i = 0; i < 20; i++) {
      seen.push(await focused());
      await key('ArrowDown');
    }
    const all = await run(`document.querySelectorAll('#options .option').length`);
    check('and walks through every row', new Set(seen).size === all, `${new Set(seen).size} of ${all}`);
    await shot('tv-settings');
    await key('Escape');
    await go(`${site}#history`);
    await run(`localStorage.setItem('radiolet.history', JSON.stringify([{ when: '2026-12-25 15:04', station: 'Bir', song: 'A - B' }]))`);
    await go(`${site}#history`);
    await key('Enter', 4);
    check('OK held down on a song opens its menu', (await text('#popup')) === 'Listeye ekle…' && (await run(`document.querySelector('#popup').open`)), await focused());
    await key('Escape');
    await click('#favorites');
    await click('#favorites');
    check('the remote keeps the list menu', (await text('#popup')).includes('Yeni liste…'));
    await key('Escape');
    await go(`${site}?tv=0`);

    // Station groups.
    await run(`localStorage.setItem('radiolet.list', JSON.stringify(${JSON.stringify(`# yorum\n${list}`)}))`);
    await run(`localStorage.setItem('radiolet.settings', JSON.stringify({ ...JSON.parse(localStorage.getItem('radiolet.settings')), smartNext: false }))`);
    await go(site);
    const heads = () => run(`[...document.querySelectorAll('#list .head h2 button')].map((b) => b.dataset.group).join()`);
    const toGroup = async (station, group) => {
      await click('#list .more', station);
      await click('#popup button', 'Gruba taşı…');
      await click('#popup button', group);
    };
    await toGroup('İki', 'Yeni grup…');
    await type('Gece');
    await key('Enter');
    check('a station goes to a new group, under its name', (await heads()) === 'Gece' && (await names()) === 'Bir,Titled,İki' && (await kept('list')).includes('# @group: Gece'), await names());
    await toGroup('Titled', 'Gece');
    check('and another into that group', (await names()) === 'Bir,İki,Titled', await names());
    await click('#list .row', 'İki');
    await click('#next');
    const inGroup = await playingNow();
    await click('#next');
    check('next stays in the group of the station on', inGroup === 'Titled' && (await playingNow()) === 'İki', `${inGroup}, ${await playingNow()}`);
    await click('#previous');
    check('and so does previous', (await playingNow()) === 'Titled', await playingNow());
    await click('#toggle');
    await click('#list .more', 'İki');
    check('the first of a group has no way up', !(await text('#popup')).includes('Yukarı taşı'), await text('#popup'));
    await key('Escape');
    await run(`document.querySelector('#list .row').focus()`);
    await key('ArrowDown');
    check('the arrows reach a group name', (await focused()) === '▾ Gece', await focused());
    await shot('groups');
    await key('Enter');
    const heading = '#list .head h2 button';
    check('a group folds', (await text(heading)).startsWith('▸ Gece · 2') && (await names()) === 'Bir');
    await go(site);
    check('a folded group survives reload', await run(`document.querySelector('.head h2 button').ariaExpanded === 'false'`));
    await click(heading, 'Gece', { button: 'right' });
    await click('#popup button', 'Grubun adını değiştir');
    await run(`document.querySelector('#choose input').select()`);
    await type('Sabah');
    await key('Enter');
    check('renaming keeps the fold and focus', (await heads()) === 'Sabah' && (await focused()).startsWith('▸ Sabah · 2'), await heads());
    await click(heading);
    check('a group opens', (await text(heading)) === '▾ Sabah' && (await names()) === 'Bir,İki,Titled');
    await click('#list .head .more');
    await click('#popup button', 'Grubu sil');
    await click('#answers button', 'Grubu sil');
    check('a group goes, its stations stay', (await heads()) === '' && (await names()) === 'Bir,İki,Titled' && (await kept('list')).startsWith('# yorum\n'), await names());

    await click('#new-group');
    await type('Toplu');
    await key('Enter');
    await click('#choose .pick', 'İki');
    await click('#choose .pick', 'Titled');
    await shot('move-stations');
    await click('#choose button', 'Taşı');
    check('two stations move together', (await heads()) === 'Toplu' && /@group: Toplu\nİki.*\nTitled/.test(await kept('list')), await kept('list'));
    await toGroup('Bir', 'Yeni grup…');
    await type('Test');
    await key('Enter');
    await click('#list .head .more', 'Test');
    await click('#popup button', 'Grubu yukarı taşı');
    check('a group moves up', (await heads()) === 'Test,Toplu' && (await focused()) === '▾ Test');
    await click('#list .head .more', 'Test');
    await click('#popup button', 'Grubu aşağı taşı');
    check('a group moves down', (await heads()) === 'Toplu,Test');
    await click('#list .head .more', 'Test');
    await click('#popup button', 'Grubu sil');
    await click('#answers button', 'Grubu sil');
    await click('#list .head .more');
    await click('#popup button', 'İstasyon taşı…');
    await click('#choose .pick', 'Bir');
    await click('#choose button', 'Taşı');
    check('the group menu moves the rest', (await names()) === 'İki,Titled,Bir');

    // Song lists.
    await size(400, 860);
    const rows = () => run(`document.querySelectorAll('#songs .row').length`);
    const tabName = async () => (await text('#chips [aria-pressed=true]')).split(' · ')[0];
    await run(`localStorage.setItem('radiolet.history', JSON.stringify([{ when: '2026-12-25 15:04', station: 'Bir', song: 'A - B', cover: '${RADIO}cover' }, { when: '2026-12-25 15:05', station: 'Bir', song: 'C - D' }]))`);
    await click('#open-history');
    await click('#favorites');
    check('the first press only shows the favorites', !(await run(`document.querySelector('#popup').open`)) && (await tabName()) === 'Favoriler');
    await click('#new-list');
    await type('Yolculuk');
    await key('Enter');
    check('a new list is opened', (await tabName()) === 'Yolculuk' && (await text('#no-songs')) === 'Bu listede henüz şarkı yok.', await tabName());
    check('creation opens the picker', (await text('#choose-title')) === 'Yolculuk: şarkı ekle');
    await click('#choose button', 'Vazgeç');
    const swipe = async (dx, dy = 0) => {
      const touch = (type, points) => send('Input.dispatchTouchEvent', { type, touchPoints: points });
      await touch('touchStart', [{ x: 200, y: 410 }]);
      for (let i = 1; i <= 4; i++) await touch('touchMove', [{ x: 200 + dx * i / 4, y: 410 + dy * i / 4 }]);
      await touch('touchEnd', []);
      await wait(220);
    };
    const selected = () => run("document.querySelector('#history .tabs [aria-pressed=true]').id");
    await swipe(-120);
    check('left from an empty list reaches radio', (await selected()) === 'on-air');
    await swipe(-120);
    check('radio is the last page', (await selected()) === 'on-air');
    await swipe(120);
    check('right returns to the list', (await selected()) === 'favorites' && (await tabName()) === 'Yolculuk');
    await swipe(120);
    check('favorites precede lists', (await tabName()) === 'Favoriler');
    await swipe(120);
    check('all precedes favorites', (await selected()) === 'all');
    await swipe(120);
    check('all is the first page', (await selected()) === 'all');
    await swipe(-95, 135);
    check('vertical motion stays on all', (await selected()) === 'all');
    await swipe(-120);
    await swipe(-120);
    await click('#add-songs');
    await click('#choose .pick', 'A - B');
    await click('#choose .pick', 'C - D');
    await shot('add-songs');
    await click('#choose button', 'Ekle');
    check('the chosen songs appear newest first', (await rows()) === 2 && (await text('#songs .row')).includes('C - D'));
    for (const name of ['C - D', 'A - B']) {
      await click('#songs .more', name);
      await click('#popup button', 'Bu listeden çıkar');
    }
    await click('#all');
    const toList = async (name) => {
      await click('#songs .more', 'A - B');
      await click('#popup button', 'Listeye ekle…');
      if (name === 'Yeni liste…') return click('#sheet-new');
      await click('#memberships label', name);
      check('membership is saved without closing', await run(`document.querySelector('#song-sheet').open && !!document.querySelector('#memberships input:checked')`));
      check('the sheet opens at the bottom', await run(`document.querySelector('#song-sheet').getBoundingClientRect().bottom === innerHeight`));
      await shot('song-sheet');
      await click('#done');
    };
    await toList('Yolculuk');
    await click('#favorites');
    check('a song goes into it, with its cover', (await rows()) === 1 && (await run(`!!document.querySelector('#songs img')`)) && (await kept('lists')).includes('\tBir\tA - B\n'), await kept('lists'));
    check('the history with lists fits', await fits());
    await shot('list');
    await click('#all');
    await click('#songs .more', 'A - B');
    await click('#popup button', 'Listeye ekle…');
    check('the list that has it is marked', await run(`document.querySelector('#memberships input:checked')?.parentElement.textContent === 'Yolculuk · 1'`));
    await click('#memberships label', 'Yolculuk');
    await key('Escape');
    check('Escape returns to song options', await run(`document.activeElement.matches('#songs .more')`));
    check('and picking it again takes it out', !(await kept('lists')).includes('A - B'), await kept('lists'));
    await run(`{
      const history = JSON.parse(localStorage['radiolet.history']);
      localStorage['radiolet.history'] = JSON.stringify(history.reverse());
      dispatchEvent(new StorageEvent('storage', { key: 'radiolet.history' }));
    }`);
    check('a reordered history keeps the same song focused', await run(`document.activeElement.ariaLabel === 'A - B: seçenekler'`));
    await click('#songs .row', 'A - B', { button: 'right' });
    check('the context menu follows the phone order', (await text('#popup')) === 'Listeye ekle…Şarkı adını kopyalaPaylaşBağlantıyı kopyala');
    await click('#popup button', 'Listeye ekle…');
    const before = await kept('lists');
    await run(`localStorage.removeItem('radiolet.lists')`);
    await click('#memberships label', 'Yolculuk');
    check('a deleted list is not recreated', (await text('#sheet-alert')).includes('Bu liste artık yok') && !(await kept('lists')));
    await click('#done');
    await run(`localStorage.setItem('radiolet.lists', JSON.stringify(${JSON.stringify(before)}))`);
    await toList('Yeni liste…');
    await type('Gece');
    await key('Enter');
    check('a new list can start with the song', /\tGece\n.*\tA - B\n$/.test(await kept('lists')), await kept('lists'));
    await click('#done');
    await run(`localStorage.removeItem('radiolet.history')`);
    await click('#favorites');
    await click('#chips button', 'Gece');
    check('clearing the history leaves the lists', (await rows()) === 1 && (await tabName()) === 'Gece');
    await click('#list-more');
    await click('#popup button', 'Listenin adını değiştir');
    await run(`document.querySelector('#choose input').select()`);
    await type('Akşam');
    await key('Enter');
    check('a list is renamed', (await tabName()) === 'Akşam', await tabName());
    await click('#list-more');
    await click('#popup button', 'Listeyi sil');
    await click('#answers button', 'Sil');
    check('a list with songs is deleted after a yes', (await tabName()) === 'Favoriler' && !(await kept('lists')).includes('Akşam'), await kept('lists'));
    await click('#chips button', 'Yolculuk');
    await click('#list-more');
    await click('#popup button', 'Listeyi sil');
    check('an empty one at once', (await tabName()) === 'Favoriler' && (await kept('lists')) === '');
    await key('Escape');
    await until(`document.querySelector('#main').checkVisibility()`);
    await size(1280, 800);
    await click('#list .row', 'Titled');
    await until(`document.querySelector('#song-more').checkVisibility()`, 8000);
    await click('#song-more');
    await click('#popup button', 'Listeye ekle…');
    await click('#sheet-new');
    await type('Çalan');
    await key('Enter');
    check('the song on air goes into a list', (await kept('lists')).includes('\tTitled\tSanatçı - Şarkı'), await kept('lists'));
    check('the wide sheet is centered', await run(`(() => {
      const r = document.querySelector('#song-sheet').getBoundingClientRect();
      return r.width <= 720 && Math.abs(r.top + r.bottom - innerHeight) < 1;
    })()`));
    await shot('song-more');
    await click('#done');
    await click('#toggle');

    // The same songs on another device.
    await click('#menu');
    await section('account');
    check('all sections retain the settings', settingCounts.size === 6 && [...settingCounts.values()].reduce((a, b) => a + b) >= 14);
    await click('.option', 'Google ile eşitle');
    const offered = (await text('#popup')).includes('Giriş yap: dinleme geçmişi de');
    await click('#popup button', 'Giriş yap: favoriler ve listeler');
    await until(`document.querySelector('#options').textContent.includes('Güncel')`);
    check('signing in writes the lists, history is optional', offered && DRIVE.some((f) => f.text?.includes('Çalan')) && !DRIVE.some((f) => f.text?.includes('\theard\t')));
    check('only its own files of Drive are asked for', (await run('went.at(-1)')).includes('scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.file&'));
    await click('.option', 'Google ile eşitle');
    await click('#popup button', 'Dinleme geçmişini de eşitle');
    await until(`document.querySelector('#options').textContent.includes('Güncel')`);
    await click('.option', 'Google ile eşitle');
    check('the history follows after a yes', DRIVE.some((f) => f.name?.includes('radiolet-') && f.text.includes('\theard\t')) && (await text('#popup')).includes('Dinleme geçmişini artık eşitleme'));
    check('the favorite of the other device is here', (await kept('favorites')).some((f) => f.song === 'TV - Song' && f.facts === 'rock'));
    check('the key stays out of what is kept', !(await run('JSON.stringify(localStorage)')).includes('access') && !(await run('JSON.stringify(localStorage)')).includes('"key"'));
    check('the menu names the account', (await text('#popup')).includes('someone@'));
    check('the account fits the page', await fits());
    await shot('account');
    await click('#popup button', 'Çıkış yap, Drive’daki dosyaları çöpe at');
    check('signing out clears Drive when asked, and keeps the songs', (await until(`document.querySelector('#options').textContent.includes('Google ile eşitleKapalı')`)) && !DRIVE.length && (await kept('favorites')).some((f) => f.song === 'TV - Song'), DRIVE.map((f) => f.name).join());
  }
  check('no error in the page', !errors.length, errors.join('; '));
  check('nothing else was asked for', !strangers.length, strangers.join(' '));
} catch (error) {
  await shot('failure').catch(() => {});
  check('ran to the end', false, [error.message, ...errors].join('; '));
} finally {
  const gone = new Promise((done) => chrome.on('exit', done));
  await Promise.race([send('Browser.close').catch(() => {}), wait(3000)]);
  await Promise.race([gone, wait(3000)]);
  chrome.kill();
  for (const one of [server, radio]) {
    one.close();
    one.closeAllConnections();
  }
  try {
    rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
  } catch {
    // Chrome still holds a file; it is in the temporary folder.
  }
}
console.log(`${passed} passed, ${failed} failed; pictures in ${out}`);
process.exit(failed ? 1 : 0);
