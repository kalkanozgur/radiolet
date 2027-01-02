// The screens of the Android app: main (MainActivity), search and history, with its texts.
import { exportFavorites } from './spotify-ui.js';
import { createAccount } from './account.js';
import { load as loadCore } from './core.js';
import { setLanguage, t } from './i18n.js';
import { drawCard } from './card.js';
import { changed as changedLevels, ENOUGH, factor, gain, listen as listenIn } from './loudness.js';
import { candidates, create, format, has, MOST_LISTS, newId, parse as parseLists, put, rename, take } from './lists.js';
import { appLink, caption, heard as addHeard, normalize, playable, playedSongs, searchWords, shareLink, sharedFavorites, sharedItem, songSource, toggled } from './logic.js';
import { COVERS, directory, discoverStations, findFacts } from './net.js';
import { createPlayer } from './player.js';
import { artistProfile, best, blend, chosenStyles, DEFAULT_INFO, KEPT_DAYS, ENOUGH_MINUTES, favoriteVotes, info, liked, MOST_STYLES, nextPick, PAGE, plan, priorityProfile, profile, record, shownBefore, STYLES, today } from './suggest.js';
import { arrows, ask, askText, choose, element, icon, menu, toast } from './ui.js';

// Same order as the Windows app; `settings.service` is a position in this list.
const SERVICES = [
  ['Spotify', 'https://open.spotify.com/search/'],
  ['YouTube', 'https://www.youtube.com/results?search_query='],
  ['YouTube Music', 'https://music.youtube.com/search?q='],
  ['Apple Music', 'https://music.apple.com/search?term='],
  ['Bandcamp', 'https://bandcamp.com/search?q='],
  ['Discogs', 'https://www.discogs.com/search/?q='],
  ['Qobuz', 'https://www.qobuz.com/us-en/search/tracks/'],
];

const $ = (id) => document.getElementById(id);
const audio = $('audio');
/** A browser in English says nothing about where it is, so the clock is asked first. */
const country = /\/Istanbul$/.test(Intl.DateTimeFormat().resolvedOptions().timeZone) ? 'TR'
  : navigator.languages.map((l) => new Intl.Locale(l).region).find(Boolean) ?? new Intl.Locale(navigator.language).maximize().region ?? '';

// Everything stays in this browser.
const read = (key, fallback) => {
  try {
    return JSON.parse(localStorage.getItem(`radiolet.${key}`)) ?? fallback;
  } catch {
    return fallback;
  }
};
// Blocked or full storage loses what was to be kept, not the radio.
const mustWrite = (key, value) => localStorage.setItem(`radiolet.${key}`, JSON.stringify(value));
const write = (key, value) => {
  try {
    mustWrite(key, value);
  } catch (error) {
    console.warn(error);
  }
  if (['favorites', 'lists', 'history'].includes(key)) account.changed();
};
const forget = (key) => {
  try {
    localStorage.removeItem(`radiolet.${key}`);
  } catch (error) {
    console.warn(error);
  }
};

// `?tv=1` lays the screens out for a television and is remembered; `?tv=0` forgets it.
const asked = new URLSearchParams(location.search).get('tv');
if (asked !== null) write('tv', asked === '1');
const tv = read('tv', false) === true;
if (tv) {
  document.documentElement.dataset.tv = '';
  $('list').before($('card'), $('verdict'));
  $('hint').textContent = 'Düzenlemek için OK’e uzun bas'; // translated with the page
}

const core = await loadCore(fetch('core.wasm').then((r) => r.arrayBuffer()));
let text = read('list', null) ?? core.defaults();
// Suggestions are asked for on the search page; where an older version kept them unasked, they stay on.
const settings = { theme: '', service: 0, cover: true, keep: true, listening: false, smartNext: false, even: true, priority: 'smart', styles: [], boostFavorites: true, reduceRepeats: true, artists: false, notify: false, lang: '', ...read('settings', {}) };
document.documentElement.lang = setLanguage(settings.lang, navigator.language);
translatePage();
const saved = { last: '', volume: 100, volumes: {}, ...read('state', {}) };
const logos = read('logos', {});
/** Of `STYLES`, in the same order. */
const STYLE_NAMES = [
  'Indie rock', 'Psikedelik pop', 'Alternatif rock', 'Elektronik', 'Klasik rock', 'Dream pop', 'Pop', 'Rock', 'Metal', 'Caz', 'Blues', 'Klasik müzik',
  'Hip hop', 'R&B', 'Soul', 'House', 'Ambient', 'Reggae', 'Latin', 'Folk', 'Eski şarkılar', 'Türkçe pop', 'Arabesk', 'Türkü',
].map((name) => t(name));
const styleNames = () => STYLES.map((tag, i) => settings.styles.includes(tag) && STYLE_NAMES[i]).filter(Boolean).join(', ');
const byHand = () => chosenStyles(settings).length > 0;
/** Styles picked by hand need nothing of what was heard. */
const suggests = () => settings.listening || byHand();

/** The page is written in Turkish; its texts and labels are changed where they stand. */
function translatePage() {
  for (const node of document.querySelectorAll('[aria-label], [placeholder]')) {
    for (const name of ['aria-label', 'placeholder']) if (node.hasAttribute(name)) node.setAttribute(name, t(node.getAttribute(name)));
  }
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walk.nextNode(); node; node = walk.nextNode()) {
    const words = node.data.trim();
    if (words) node.data = node.data.replace(words, t(words));
  }
}

const stations = () => core.parse(text);
/** The station as the list would store it, or null when it could not be loaded again. */
const clean = (name, url) => {
  const added = core.add('', name, url);
  return added === null ? null : core.parse(added)[0];
};
const net = directory(clean);

// --- what is known of the stations ---

function known() {
  // The stations every new list starts with.
  const defaults = core.parse(core.defaults()).map((s, i) => [s.url, info(...DEFAULT_INFO[i])]);
  return { ...Object.fromEntries(defaults), ...read('info', {}) };
}
const learn = (url, what) => write('info', { ...read('info', {}), [url]: what });
const badgeOf = (station, what = known()) => what[station.url]?.country || [...station.name][0]?.toUpperCase() || '';

/** The country codes of the list, for the stations typed in by hand. */
async function learnCountries() {
  const what = known();
  let learned = false;
  for (const station of stations().filter((s) => !what[s.url]?.country)) {
    const found = await net.describe(station, country).catch(() => null);
    if (!found) continue;
    learn(station.url, found);
    learned = true;
  }
  // Drawn again only for news: it would drop a held key.
  if (learned) renderList();
}

// --- player ---

const player = createPlayer(audio, {
  changed(state) {
    measure(state);
    showPlayer();
  },
  heard: newSong,
  minute: (url) => settings.listening && write('listened', record(read('listened', []), url)),
  isName: core.isName,
  step,
  cancelDiscovery,
});

function play(station) {
  // A station only tried out from the search does not replace the last one.
  if (isListed(station.url)) {
    saved.last = station.url;
    write('state', saved);
  }
  turned = wantedGain(station.url);
  setVolume(ownVolume(station.url), false);
  player.play(station);
  logo(station);
}

const current = () => player.state.station ?? stations().find((s) => s.url === saved.last) ?? stations()[0] ?? null;
const isListed = (url) => stations().some((s) => s.url === url);
/** The station on air that is not in the list. */
const unlisted = () => (player.state.station && !isListed(player.state.station.url) ? player.state.station : null);
const playing = () => player.state.status !== 'stopped';

let discovery;
const recentPicks = [];
let pickCount = 0;

function cancelDiscovery() {
  discovery?.abort();
  discovery = null;
  $('discover').removeAttribute('aria-busy');
}

/** Plays a suggestion; `otherwise` is told why there is none. */
async function discover(otherwise = toast) {
  if (!suggests()) return open('search');
  if (discovery) return;
  const skipped = player.quickSkip();
  discovery = new AbortController();
  const { signal } = discovery;
  $('discover').setAttribute('aria-busy', 'true');
  const waiting = setTimeout(() => !signal.aborted && toast(t('Öneriler aranıyor…')), 300);
  try {
    const { found } = await picks(AbortSignal.any([signal, AbortSignal.timeout(15_000)]));
    if (signal.aborted) return;
    const url = current()?.url;
    const next = nextPick(found, url, settings.reduceRepeats ? recentPicks : recentPicks.filter((p) => p.skipped), (pickCount + 1) % 5 === 0);
    if (!next) return otherwise(found.length ? t('Başka öneri yok.') : t('Henüz öneri çıkmadı; biraz dinle.'));
    if (skipped && recentPicks[0]?.url === url) recentPicks[0].skipped = true;
    recentPicks.unshift({ url: next.station.url, tags: next.info.tags });
    if (recentPicks.length > 20) recentPicks.pop();
    pickCount++;
    keepShown([next]);
    listen(next);
  } catch {
    if (!signal.aborted) otherwise(t('Arama yapılamadı. İnternet bağlantını kontrol edip yeniden dene.'));
  } finally {
    clearTimeout(waiting);
    if (!signal.aborted) cancelDiscovery();
  }
}

function step(by) {
  if (by === 1 && settings.smartNext && settings.listening) return discover((why) => (stations().length ? walk(1) : toast(why)));
  walk(by);
}

function walk(by) {
  // Around the group of the station that is on.
  const all = core.groups(text).find((g) => g.stations.some((s) => s.url === current()?.url))?.stations ?? stations();
  if (!all.length) return;
  const at = all.findIndex((s) => s.url === current()?.url);
  play(all[at < 0 ? 0 : (at + by + all.length) % all.length]);
}

/** Every station keeps its own volume, unless their loudness is evened out. */
const ownVolume = (url) => (settings.even ? saved.volume : saved.volumes[url] ?? saved.volume);

function setVolume(volume, keep = true) {
  $('volume').value = volume;
  audio.volume = (volume / 100) * factor(turned);
  if (!keep) return;
  saved.volume = volume;
  const url = player.state.station?.url;
  if (url && !settings.even) saved.volumes[url] = volume;
  write('state', saved);
}

/** How far the sound is turned down now, in dB. */
let turned = 0;
let easing = 0;
/** The address being measured, and what ends that. */
let measuring = '';
let stopMeasuring = new AbortController();
const levels = () => read('loudness', {});
const wantedGain = (url) => (settings.even && url ? gain(levels()[url]) : 0);

/** Goes to the wanted loudness a little every tenth of a second. */
function evenOut() {
  clearInterval(easing);
  easing = setInterval(() => {
    const left = wantedGain(player.state.station?.url) - turned;
    turned += Math.max(-0.5, Math.min(0.5, left));
    setVolume(Number($('volume').value), false);
    if (Math.abs(left) <= 0.5) clearInterval(easing);
  }, 100);
}

function setLevel(url, change) {
  write('loudness', changedLevels(levels(), url, change));
  evenOut();
}

/** Follows the player: a station not yet known is measured while it plays. */
function measure({ station, status }) {
  if (status === 'connecting' && station.url === measuring) return;
  const url = status === 'playing' ? station.url : '';
  if (url === measuring) return;
  stopMeasuring.abort();
  measuring = url;
  // Where the page cannot set the volume, knowing the loudness would be of no use.
  if (!url || !settings.even || $('volume-row').hidden || levels()[url]?.seconds >= ENOUGH) return;
  stopMeasuring = new AbortController();
  listenIn(playable(url), stopMeasuring.signal, (lufs, seconds) => setLevel(url, { lufs, seconds })).catch(() => {
    // Most often a station pages may not read; it stays as loud as it is.
  });
}

const fetching = new Set();

async function logo(station) {
  if (station.url in logos) return player.setLogo(station.url, logos[station.url]);
  if (fetching.has(station.url)) return;
  fetching.add(station.url);
  try {
    logos[station.url] = await net.logo(station);
    write('logos', logos);
    player.setLogo(station.url, logos[station.url]);
    showPlayer();
  } catch {
    // Asked again next time.
  } finally {
    fetching.delete(station.url);
  }
}

// --- card ---

const isFavorite = (song) => has({ songs: read('favorites', []) }, song);
const setIcon = (button, name, label) => {
  button.firstElementChild.firstElementChild.setAttribute('href', `#i-${name}`);
  if (label) button.setAttribute('aria-label', label);
};

function showPlayer() {
  const { status, noAnswer, song, sleepAt } = player.state;
  const station = current();
  $('share-current').hidden = !tv || (!station && !song);
  const [first, ...rest] = song.split(' - ');
  const heading = (rest.length ? rest.join(' - ') : song) || station?.name || 'RadioLet';
  // Setting it again would start the sliding of a long name over.
  if ($('title').textContent !== heading) slide(heading);
  $('artist').textContent = rest.length ? first : '';
  $('artist').hidden = !rest.length;
  const state = status === 'stopped' ? t('Durdu') : status === 'playing' ? t('Çalıyor') : noAnswer ? t('Yayın yanıt vermiyor, yeniden deneniyor…') : t('Bağlanıyor…');
  const until = sleepAt ? t('uyku {}', new Date(sleepAt).toLocaleTimeString(document.documentElement.lang, { hour: '2-digit', minute: '2-digit' })) : '';
  const line = [song ? station.name : '', state, until].filter(Boolean).join(' · ');
  // A screen reader says this line every time it is set.
  if ($('status').textContent !== line) $('status').textContent = line;
  $('antenna').dataset.state = status === 'connecting' && noAnswer ? 'lost' : status;

  $('badge').textContent = station ? badgeOf(station) : '';
  const picture = (song && player.state.cover) || logos[station?.url] || '';
  if (($('logo').getAttribute('src') ?? '') !== picture) {
    $('logo').hidden = !picture;
    if (picture) $('logo').src = picture;
    else $('logo').removeAttribute('src');
  }

  $('like').hidden = !song;
  const on = song && isFavorite(song);
  setIcon($('like'), on ? 'hearted' : 'heart', on ? t('Favorilerden çıkar') : t('Favorilere ekle'));
  $('song-more').hidden = tv || !song;
  if (song) $('song-more').ariaLabel = t('{}: seçenekler', song);
  $('like').classList.toggle('liked', Boolean(on));
  // A television has nothing to search with.
  const opens = Boolean(song) && !tv;
  $('song').classList.toggle('opens', opens);
  for (const [name, value] of [['tabindex', '0'], ['role', 'button'], ['aria-label', `${t('Şarkıyı ara')}: ${song}`]]) {
    if (opens) $('song').setAttribute(name, value);
    else $('song').removeAttribute(name);
  }
  $('card').classList.toggle('on', playing());
  $('sleep').hidden = !playing();
  const tried = unlisted();
  $('keep').hidden = !tried;
  // Only where there are suggestions; a television has no room for it.
  $('never').hidden = tv || !tried || !suggests() || read('unwanted', []).some((s) => s.url === tried.url);
  setIcon($('toggle'), playing() ? 'stop' : 'play', playing() ? t('Durdur') : t('Çal'));
  document.title = song ? `${song} · RadioLet` : 'RadioLet';
  for (const head of $('list').querySelectorAll('[aria-expanded=false]')) {
    const active = playing() && head.folded.some((s) => s.url === station?.url);
    const label = '▸ ' + head.dataset.group + ' · ' + head.folded.length + (active ? ' · ' + t('çalıyor') : '');
    if (head.textContent !== label) head.textContent = label;
  }
  for (const row of $('list').querySelectorAll('.row')) {
    const active = playing() && row.dataset.url === player.state.station?.url;
    row.setAttribute('aria-current', active);
    row.setAttribute('aria-label', active ? t('{}, çalıyor', row.dataset.name) : row.dataset.name);
  }
  markResults();
}

function slide(heading) {
  const title = $('title');
  title.classList.remove('slides');
  const words = element('span', {}, heading);
  title.replaceChildren(words);
  const over = words.offsetWidth - title.clientWidth;
  if (over <= 0 || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  title.style.setProperty('--by', `${-over}px`);
  title.style.setProperty('--time', `${over / 30}s`);
  title.classList.add('slides');
}

// --- songs: history, cover, notification ---

const localTime = (ms) => new Date(ms).toLocaleString('sv').slice(0, 16); // "2026-12-25 15:04"
const now = () => localTime(Date.now());

async function newSong({ station, song, cover }) {
  // A dash marks a song; a slogan alone proves nothing.
  if (song.includes(' - ') && !singing().includes(station.url)) {
    write('singing', [...singing(), station.url].slice(-500));
    renderList();
  }
  if (settings.keep) write('history', addHeard(read('history', []), { when: now(), station: station.name, song }));
  renderSongs();
  const known = settings.keep ? read('history', []).findLast((h) => h.song === song) : null;
  // What was found before is there at once; older versions kept covers of another service.
  const kept = settings.cover && known?.cover?.startsWith(COVERS) ? known.cover : '';
  if (kept) player.setCover(song, kept);
  else if (cover) remember(song, { cover });
  await notify(station, song, cover || kept);
  if (!settings.cover || ((kept || cover) && known?.facts)) return;
  await findFacts(song, () => player.state.song === song, ({ cover: found, facts }) => {
    if (found) player.setCover(song, found);
    remember(song, { facts, cover: found || cover });
    if (found && !cover) notify(station, song, found, true);
  }).catch(() => {}); // Asked again when the song is heard again.
}

/** Adds what was found out about a song to its line in the history. */
function remember(song, more) {
  if (!settings.keep) return;
  const all = read('history', []);
  const last = all.findLast((h) => h.song === song);
  if (!last) return;
  for (const [key, value] of Object.entries(more)) if (value) last[key] = value;
  write('history', all);
  renderSongs();
}

/** The song as a notification; `again` only puts the cover on one that is still there. */
async function notify(station, song, picture, again = false) {
  if (player.state.song !== song || !settings.notify || globalThis.Notification?.permission !== 'granted') return;
  const worker = await navigator.serviceWorker?.ready;
  if (!worker || player.state.song !== song) return;
  if (again && !(await worker.getNotifications({ tag: 'song' })).length) return;
  await worker.showNotification(song, {
    body: station.name,
    icon: picture || logos[station.url] || 'icon.svg',
    tag: 'song',
    silent: true,
    data: { song, station: station.name, search: searchUrl(song) },
    actions: [
      { action: 'search', title: t('Şarkıyı ara') },
      { action: 'like', title: isFavorite(song) ? t('Favorilerden çıkar') : t('Favorilere ekle') },
    ],
  });
}

const searchUrl = (song) => SERVICES[settings.service][1] + encodeURIComponent(searchWords(song));
const look = (song) => window.open(searchUrl(song), '_blank', 'noopener');

function like(station, song) {
  // With the cover and the facts, when the history has them.
  const known = read('history', []).findLast((h) => h.song === song);
  const all = read('favorites', []);
  const existing = all.find((f) => normalize(f.song) === normalize(song));
  write('favorites', toggled(all, existing ?? { ...known, when: now(), station, song }));
  renderSongs();
  showPlayer();
}

// --- the lists on the user's other devices ---

const bare = ({ when, station, song, facts = '' }) => ({ when, station, song, facts });
const account = createAccount({
  store: {
    load: () => read('sync', null),
    save: (state) => mustWrite('sync', state),
    // Gone with the tab: a page cannot keep a key out of reach of others.
    key: () => JSON.parse(sessionStorage.getItem('radiolet.key')),
    setKey: (key) => sessionStorage.setItem('radiolet.key', JSON.stringify(key)),
    local: (history) => ({
      favorites: read('favorites', []).map(bare),
      lists: lists().map((l) => ({ ...l, songs: l.songs.map(bare) })),
      history: history ? read('history', []).map(bare) : null,
      loudness: levels(),
    }),
    setLocal(next) {
      const covers = new Map([...read('favorites', []), ...read('history', [])].map((s) => [normalize(s.song), s.cover]).filter(([, cover]) => cover));
      const covered = (songs) => songs.map((s) => ({ ...s, cover: covers.get(normalize(s.song)) }));
      mustWrite('favorites', covered(next.favorites));
      mustWrite('lists', format(next.lists));
      if (next.history) mustWrite('history', covered(next.history));
      mustWrite('loudness', next.loudness);
      renderSongs();
      showPlayer();
    },
  },
  ms: (when) => {
    const time = new Date(when.replace(' ', 'T')).getTime();
    return Number.isNaN(time) ? null : time;
  },
  text: localTime,
  tell: () => renderSettings(),
});
const SYNC_STATUS = { busy: 'Eşitleniyor…', done: 'Güncel', again: 'Yeniden bağlan', offline: 'Bağlantı yok', full: 'Dosya çok büyük' };

/** Runs what may open Google's page, and says when it did not work. */
async function withGoogle(run) {
  try {
    await run();
    return true;
  } catch (error) {
    toast(error.message === 'popup' ? t('Açılır pencereye izin ver.') : t('Google ile giriş yapılamadı.'));
    return false;
  } finally {
    renderSettings();
  }
}

const mayAdd = async (email) => (await ask(t('Bu cihazdaki favoriler ve listeler {} hesabına da eklensin mi?', email), [t('Vazgeç'), t('Ekle')])) === t('Ekle');

async function signIn(history) {
  if (await withGoogle(() => account.enter(mayAdd)) && account.email && settings.keep && account.history !== history) account.setHistory(history);
}

async function clearHistory() {
  const question = account.email && account.history
    ? t('Şarkı geçmişin eşitlenen bütün cihazlardan silinsin mi? Geri alınamaz. Favoriler ve listeler kalır.')
    : t('Şarkı geçmişin bu cihazdan silinsin mi? Geri alınamaz. Favoriler ve listeler kalır.');
  if ((await ask(question, [t('Vazgeç'), t('Sil')])) !== t('Sil')) return;
  forget('history');
  account.cleared();
  renderSongs();
}

function accountMenu(event) {
  const ready = account.email && !account.asleep;
  const items = [];
  if (ready) {
    items.push({ text: t('Şimdi eşitle'), run: () => withGoogle(() => account.sync()) });
    if (settings.keep) items.push({
      text: account.history ? t('Dinleme geçmişini artık eşitleme') : t('Dinleme geçmişini de eşitle'),
      run: () => account.setHistory(!account.history),
    });
  } else {
    items.push({ text: t('Giriş yap: favoriler ve listeler'), run: () => signIn(false) });
    if (settings.keep) items.push({ text: t('Giriş yap: dinleme geçmişi de'), run: () => signIn(true) });
  }
  if (account.email) items.push({ text: t('Çıkış yap'), run: () => withGoogle(() => account.leave(false)) });
  if (ready) items.push({ text: t('Çıkış yap, Drive’daki dosyaları çöpe at'), run: () => withGoogle(() => account.leave(true)) });
  menu(event.currentTarget, items, account.email || t('Google ile eşitle'));
}

// --- station list ---

/** Addresses heard to name their songs; learned only from listening. */
const singing = () => read('singing', []);
function noteIcon() {
  const note = icon('note');
  note.classList.add('note');
  note.setAttribute('role', 'img');
  note.setAttribute('aria-label', t('Şarkı adı var'));
  return note;
}

const closedGroups = () => new Set(read('closedGroups', []));

function setList(changed, renamed) {
  if (changed === null) return false;
  const closed = closedGroups();
  if (closed.size) {
    const before = core.groups(text);
    const next = new Set();
    for (const { name, stations } of core.groups(changed)) {
      const key = normalize(name);
      const old = renamed && key === normalize(renamed.to) ? normalize(renamed.from) : key;
      if (!closed.has(old)) continue;
      const urls = new Set(before.find((g) => normalize(g.name) === old)?.stations.map((s) => s.url));
      if (stations.every((s) => urls.has(s.url))) next.add(key);
    }
    write('closedGroups', [...next]);
  }
  text = changed;
  write('list', text);
  renderList();
  return true;
}

function renderList() {
  const active = document.activeElement;
  const { url: focused, group: focusedGroup } = active.dataset;
  const restore = $('list').contains(active);
  const groups = core.groups(text);
  const what = known();
  const songs = singing();
  const rows = (list) =>
    list.map((station) => {
      const row = element('button', { className: 'row', type: 'button' }, element('span', { className: 'mark' }, badgeOf(station, what)), element('span', {}, station.name));
      if (songs.includes(station.url)) row.append(noteIcon());
      row.dataset.url = station.url;
      row.dataset.name = station.name;
      // The playing station stops; any other one plays.
      row.onclick = () => (playing() && player.state.station?.url === station.url ? player.stop() : play(station));
      const more = element('button', { className: 'icon more', type: 'button' }, icon('more'));
      more.setAttribute('aria-label', t('{}: seçenekler', station.name));
      more.setAttribute('aria-haspopup', 'menu');
      more.dataset.url = station.url;
      more.onclick = () => stationMenu(more, station);
      // A long press, a right click or the menu key.
      row.oncontextmenu = (event) => {
        event.preventDefault();
        stationMenu(row, station);
      };
      return element('li', {}, row, more);
    });
  const closed = closedGroups();
  $('list').replaceChildren(...groups.flatMap(({ name, stations: list }) => {
    if (!name) return rows(list);
    const folded = !tv && closed.has(normalize(name));
    const head = groupHead(name, folded ? list : null);
    return folded ? [head] : [head, ...rows(list)];
  }));
  const any = groups.some((g) => g.stations.length);
  $('empty').hidden = any;
  if (any && !tv) {
    const add = element('button', { id: 'new-group' }, icon('add'), t('Yeni grup'));
    add.onclick = async () => {
      const name = await askText(t('Grup adı'));
      if (name?.trim()) moveStations(name.trim());
    };
    $('list').append(element('li', {}, add));
    if (active.id === 'new-group') add.focus();
  }
  if (restore && !active.isConnected && document.activeElement === document.body) {
    const same = [...$('list').querySelectorAll('button')].find((b) =>
      b.classList.contains('more') === active.classList.contains('more') &&
      (focused ? b.dataset.url === focused : b.dataset.group === focusedGroup));
    const folded = [...$('list').querySelectorAll('[aria-expanded=false]')].find((b) => b.folded.some((s) => s.url === focused));
    (same ?? folded ?? $('list').querySelector('.row') ?? $('open-search')).focus();
  }
  showPlayer();
}

function groupHead(name, folded) {
  const head = element('button', { type: 'button', textContent: tv ? name : '▾ ' + name });
  head.dataset.group = name;
  if (tv) {
    head.setAttribute('aria-haspopup', 'menu');
    head.onclick = () => groupMenu(head, name);
  } else {
    head.setAttribute('aria-expanded', !folded);
    head.folded = folded;
    head.onclick = () => {
      const closed = closedGroups();
      if (folded) closed.delete(normalize(name));
      else closed.add(normalize(name));
      write('closedGroups', [...closed]);
      renderList();
      focusGroup(name);
    };
  }
  head.oncontextmenu = (event) => {
    event.preventDefault();
    groupMenu(head, name);
  };
  const row = element('li', { className: 'head' }, element('h2', {}, head));
  if (!tv) {
    const more = element('button', { className: 'icon more', ariaLabel: t('{}: seçenekler', name), ariaHasPopup: 'menu' }, icon('more'));
    more.dataset.group = name;
    more.onclick = () => groupMenu(more, name);
    row.append(more);
  }
  return row;
}

const focusGroup = (name) => [...$('list').querySelectorAll('.head h2 button')].find((b) => normalize(b.dataset.group) === normalize(name))?.focus();

async function moveStations(group) {
  const options = core.groups(text).filter((g) => normalize(g.name) !== normalize(group))
    .flatMap(({ name, stations }) => stations.map((s) => [s, name ? s.name + ' · ' + name : s.name]));
  if (!options.length) return toast(t('Bütün istasyonlar zaten bu grupta.'));
  const picked = await choose(t('“{}” grubuna taşı', group), options, [], Infinity, t('Taşı'));
  if (!picked?.length) return;
  let changed = text;
  for (const station of picked) {
    changed = core.move(changed, station, group);
    if (changed === null) return;
  }
  if (setList(changed)) focusGroup(group);
}

function groupMenu(anchor, name) {
  const all = core.groups(text);
  const groups = all.filter((g) => g.name);
  const at = groups.findIndex((g) => g.name === name);
  const move = (up) => {
    if (setList(core.moveGroup(text, name, up))) focusGroup(name);
  };
  const canMove = !tv && all.some((g) => g.name !== name && g.stations.length);
  menu(anchor, [
    ...(at > 0 ? [{ text: t('Grubu yukarı taşı'), run: () => move(true) }] : []),
    ...(at < groups.length - 1 ? [{ text: t('Grubu aşağı taşı'), run: () => move(false) }] : []),
    ...(canMove ? [{ text: t('İstasyon taşı…'), run: () => moveStations(name) }] : []),
    {
      text: t('Grubun adını değiştir'),
      run: async () => {
        const typed = await askText(t('Grup adı'), name);
        if (typed === null) return;
        if (setList(core.renameGroup(text, name, typed), { from: name, to: typed })) focusGroup(typed.trim());
      },
    },
    {
      text: t('Grubu sil'),
      run: async () => {
        const first = core.groups(text).find((g) => g.name === name)?.stations[0];
        if (!tv && first && await ask(t('“{}” grubu silinsin mi? İstasyonlar ana listeye geçer.', name), [t('Vazgeç'), t('Grubu sil')]) !== t('Grubu sil')) return;
        setList(core.withoutGroup(text, name));
        focusStation(first?.url ?? current()?.url);
      },
    },
  ]);
}

const focusStation = (url) => [...$('list').querySelectorAll('.row')].find((r) => r.dataset.url === url)?.focus();

function stationMenu(anchor, station) {
  const groups = core.groups(text);
  const own = groups.find((g) => g.stations.some((s) => s.url === station.url));
  const all = own?.stations ?? [];
  const at = all.findIndex((s) => s.url === station.url);
  const move = (changed) => {
    setList(changed);
    focusStation(station.url);
  };
  menu(anchor, [
    { text: t('Düzenle'), run: () => edit(station) },
    { text: t('Paylaş'), run: () => share('', station.name) },
    ...(settings.even && !$('volume-row').hidden ? [{ text: t('Ses ayarı…'), run: () => pickTrim(station) }] : []),
    ...(at > 0 ? [{ text: t('Yukarı taşı'), run: () => move(core.up(text, station)) }] : []),
    ...(at < all.length - 1 ? [{ text: t('Aşağı taşı'), run: () => move(core.down(text, station)) }] : []),
    { text: t('Gruba taşı…'), run: () => groupChoice(anchor, station, groups, own) },
    { text: t('Sil'), run: () => remove(station) },
  ]);
}

function groupChoice(anchor, station, groups, own) {
  const move = (name) => {
    setList(core.move(text, station, name));
    focusStation(station.url);
  };
  const choices = groups.length > 1 ? groups.map((g) => ({ text: g.name || t('Ana liste'), checked: g === own, run: () => g !== own && move(g.name) })) : [];
  const add = {
    text: t('Yeni grup…'),
    run: async () => {
      const name = await askText(t('Grup adı'));
      // No name would mean the main list.
      if (name?.trim()) move(name);
    },
  };
  menu(anchor, tv ? [...choices, add] : [add, ...choices]);
}

/** The fine adjustment of one station, in dB, for when the measured loudness does not feel right. */
async function pickTrim(station) {
  const options = [[6, t('Daha yüksek')], [3, t('Biraz yüksek')], [0, t('Normal')], [-3, t('Biraz kısık')], [-6, t('Daha kısık')]];
  const trim = await choose(t('Ses ayarı…'), options, levels()[station.url]?.trim ?? 0);
  if (trim !== null) setLevel(station.url, { trim });
}

async function remove(station) {
  if ((await ask(t('{} silinsin mi?', station.name), [t('Vazgeç'), t('Sil')])) !== t('Sil')) return;
  const loaded = player.state.station?.url === station.url;
  if (setList(core.remove(text, station)) && loaded) player.clear();
}

/** Changes `old`, or adds a new station when there is none. */
function edit(old) {
  $('form-title').textContent = old ? t('İstasyonu düzenle') : t('Yeni istasyon');
  $('name').value = old?.name ?? '';
  $('url').value = old?.url ?? '';
  $('form-error').textContent = '';
  $('save').onclick = (event) => {
    const fail = (message) => {
      event.preventDefault();
      $('form-error').textContent = message;
    };
    const station = clean($('name').value, $('url').value);
    if (!station) return fail(t('Ad boş olamaz; adres http:// veya https:// ile başlamalı.'));
    if (stations().some((s) => s.url === station.url && s.url !== old?.url)) return fail(t('Bu adres listede var.'));
    const loaded = old && playing() && player.state.station?.url === old.url;
    if (!setList(old ? core.replace(text, old, station.name, station.url) : core.add(text, station.name, station.url))) {
      return fail(t('Liste yazılamadı.'));
    }
    // Goes on under the new name; another address is connected to at once.
    if (loaded && station.url !== old.url) play(station);
    else if (loaded) player.state.station = station;
    showPlayer();
  };
  $('form').showModal();
}

// --- search ---

let submitted = '';
let searching = new AbortController();
let typed = 0;
/** With an empty box: the popular stations instead of the suggested ones. */
let popular = false;
/** For typed words: only stations of this country. */
let homeOnly = false;
/** The last suggestions, what they were made from and when; asked for again after six hours. */
let lastPicks = null;

const words = () => $('query').value.trim();

function chooseTab(other) {
  if (words()) homeOnly = other;
  else popular = other;
  // Another tab's rows would look like this one's.
  show([]);
  search();
}

/** The buttons under the box are tabs while it is empty, and a country filter for a search. */
function showTabs() {
  const empty = !words();
  const home = country && new Intl.DisplayNames([document.documentElement.lang], { type: 'region' }).of(country);
  const chosen = empty ? popular : homeOnly;
  $('first').textContent = empty ? t('Önerilen') : t('Tümü');
  $('second').textContent = !empty ? home : home ? t('Popüler: {}', home) : t('Popüler');
  $('second').hidden = !empty && !home;
  $('first').setAttribute('aria-pressed', !chosen);
  $('second').setAttribute('aria-pressed', chosen);
}

/** What is typed, or the chosen tab; `focus` after Enter. */
async function search(focus = false, shared = false) {
  clearTimeout(typed);
  const query = words();
  searching.abort();
  if (focus) submitted = query;
  showTabs();
  $('by-address').hidden = Boolean(query);
  // A television has the styles in its settings.
  $('styles').hidden = tv || Boolean(query) || popular;
  $('styles').replaceChildren(icon('heart'), element('span', {}, byHand() ? t('Sevdiğin tarzlar: {}', styleNames()) : t('Sevdiğin tarzları seç')));
  if (!shared && [...query].length === 1 && submitted !== query) {
    $('allow').hidden = true;
    show([]);
    $('search-status').textContent = '';
    return;
  }
  searching = new AbortController();
  const { signal } = searching;
  // Suggestions are asked for where they would show.
  const off = !query && !popular && !suggests();
  $('allow').hidden = !off;
  if (off) {
    show([]);
    $('search-status').textContent = t('Dinlediklerine göre öneri kapalı. Süreler yalnız bu cihazda tutulur.');
    return;
  }
  const waits = [
    // An answer quicker than this would only flicker.
    setTimeout(() => $('results').classList.add('waiting'), 300),
    setTimeout(() => ($('search-status').textContent = t('Biraz uzun sürüyor…')), 3000),
  ];
  signal.addEventListener('abort', () => waits.forEach(clearTimeout));
  $('search-status').textContent = t('Aranıyor…');
  let answer;
  try {
    answer = await answerTo(query, AbortSignal.any([signal, AbortSignal.timeout(15_000)]));
  } catch {
    answer = { found: [], line: t('Arama yapılamadı. İnternet bağlantını kontrol edip yeniden dene.') };
  }
  if (signal.aborted) return;
  waits.forEach(clearTimeout);
  show(answer.found);
  $('by-address').hidden = Boolean(query && answer.found.length);
  $('search-status').textContent = answer.line;
  // With a remote the next press has to land on the results, not in the text box.
  if (focus && answer.found.length) $('results').querySelector('.row').focus();
}

/** Stations, and what the line above them says. */
async function answerTo(query, signal) {
  if (query) {
    const region = homeOnly ? country : '';
    const found = submitted === query
      ? await discoverStations(net, query, region, [...read('history', []), ...read('favorites', [])], signal, settings.cover)
      : await net.search(query, region, signal);
    return { found, line: found.length ? t(tv ? '{} istasyon · OK: dinle, +: ekle' : '{} istasyon · dokun: dinle, +: ekle', found.length) : t('Sonuç yok.') };
  }
  if (popular) return { found: await net.popular(country, signal), line: t('En çok dinlenenler') };
  const { found: all, tags, enough } = await picks(signal);
  const found = all.slice(0, PAGE);
  keepShown(found);
  if (!found.length) return { found, line: t('Henüz öneri çıkmadı; biraz dinle.') };
  if (byHand()) return { found, line: t('Sevdiğin tarzlara göre') };
  return { found, line: enough ? t('Öneri türleri: {}', tags) : t('Listendeki istasyonlara göre: {}', tags) };
}

function show(found) {
  $('results').classList.remove('waiting');
  $('results').replaceChildren(
    ...found.map((f) => {
      const { station } = f;
      const detail = element('small');
      detail.dataset.detail = f.detail;
      const row = element('button', { className: 'row', type: 'button' }, element('span', { className: 'mark' }, badgeOf(station, { [station.url]: f.info })), element('span', {}, station.name, detail), noteIcon());
      row.dataset.url = station.url;
      row.onclick = () => listen(f);
      const plus = element('button', { className: 'icon', type: 'button' }, icon('add'));
      plus.onclick = () => add(f);
      plus.dataset.name = station.name;
      return element('li', {}, row, plus);
    }),
  );
  $('results').scrollTop = 0;
  markResults();
}

/** Which result plays, is in the list, or is known to name its songs. */
function markResults() {
  if ($('search').hidden) return;
  const listed = new Set(stations().map((s) => s.url));
  const songs = new Set(singing());
  for (const { children: [row, plus] } of $('results').children) {
    const { url } = row.dataset;
    const active = playing() && player.state.station?.url === url;
    row.setAttribute('aria-current', active);
    row.querySelector('.note').toggleAttribute('hidden', !songs.has(url));
    const detail = row.querySelector('small');
    detail.textContent = [active && t('Çalıyor'), detail.dataset.detail, listed.has(url) && t('listede')].filter(Boolean).join(' · ');
    plus.classList.toggle('liked', listed.has(url));
    setIcon(plus, listed.has(url) ? 'check' : 'add', listed.has(url) ? t('Listede: {}', plus.dataset.name) : t('{}: listeye ekle', plus.dataset.name));
  }
}

/** Plays a result without adding it. */
function listen({ station, info: what }) {
  if (playing() && player.state.station?.url === station.url) return;
  // Kept, so that its country and genres are known if it is added later.
  learn(station.url, what);
  play(station);
}

/** Adds a result; the page stays open and what is on goes on. */
function add({ station, info: what }) {
  learn(station.url, what);
  if (!isListed(station.url) && !setList(core.add(text, station.name, station.url))) {
    $('search-status').textContent = t('Liste yazılamadı.');
    return;
  }
  if (player.state.station?.url === station.url) {
    saved.last = station.url;
    write('state', saved);
  }
  $('search-status').textContent = t('Listede: {}', station.name);
  markResults();
}

/** What was suggested and when, so that other days show others; nothing while no listening is kept. */
const keepShown = (found) => settings.listening &&
  write('shown', found.reduce((log, f) => record(log, f.station.url), read('shown', [])));

/** Asked about once while the page is open, whether or not the directory had genres for them. */
const described = new Set();

async function picks(signal) {
  const listed = stations();
  const day = today();
  const log = read('listened', []).filter((l) => l.day + KEPT_DAYS > day);
  const favorites = read('favorites', []);
  // The station a favorite was heard on counts as listened to.
  const votes = favoriteVotes(favorites, listed, day);
  log.push(...votes);
  // Until enough was heard, the list itself says what is liked.
  const enough = log.reduce((sum, l) => sum + l.minutes, 0) >= ENOUGH_MINUTES;
  const heard = enough ? liked(log, day) : listed.map((s) => [s.url, 1]);
  const what = known();
  const chosen = chosenStyles(settings);
  // Styles picked by hand need nothing known about the stations.
  for (const [url] of chosen.length ? [] : heard.slice(0, 5)) {
    const station = listed.find((s) => s.url === url);
    if (!station || what[url]?.tags.length || described.has(url)) continue;
    const found = await net.describe(station, country, signal).catch(() => undefined);
    signal.throwIfAborted();
    if (found !== undefined) described.add(url);
    if (found) learn(url, (what[url] = found));
  }
  const history = settings.keep ? read('history', []) : [];
  const weighted = blend(settings.artists ? artistProfile(history, favorites, day) : [], profile(heard, what));
  const base = weighted.length ? weighted : profile(listed.map((s) => [s.url, 1]), what);
  const shares = priorityProfile(base, history, favorites, day, settings, player.state.song, what[current()?.url]?.tags ?? []);
  const wanted = plan(shares, settings, country, day);
  const genres = [...wanted.seeds, wanted.near, wanted.surprise].filter(Boolean);
  const key = JSON.stringify([country, chosen.length > 0, ...genres]);
  // Only cache directory candidates. Minutes, favorites and saved stations can change at any time.
  let pool = lastPicks?.key === key && Date.now() - lastPicks.at < 6 * 3_600_000 ? lastPicks.pool : null;
  if (!pool) {
    const asked = chosen.length ? genres.map((tag) => net.tagged(tag, '', signal)) :
      genres.flatMap((tag) => [net.tagged(tag, null, signal), ...(country ? [net.tagged(tag, country, signal)] : [])]);
    const answers = await Promise.allSettled(asked);
    signal.throwIfAborted();
    if (answers.length && answers.every((a) => a.status === 'rejected')) throw answers[0].reason;
    pool = answers.flatMap((a) => a.value ?? []);
    if (pool.length && answers.every((a) => a.status === 'fulfilled')) lastPicks = { key, at: Date.now(), pool };
  }
  const recent = settings.reduceRepeats ? recentPicks.slice(0, 3).map((p) => p.url) : [];
  const before = settings.reduceRepeats ? shownBefore(read('shown', []), day) : new Map();
  const found = best(pool, shares, [...listed, ...read('unwanted', [])], country, { ...wanted, recent, shown: before, chosen }).map((row) => {
    const match = shares.find(([tag]) => row.info.tags.includes(tag))?.[0];
    const why = {
      near: () => t('Benzeri: {}', wanted.near),
      abroad: () => t('Başka ülkeden: {}', match ?? row.info.country),
      surprise: () => t('Günün sürprizi: {}', wanted.surprise),
      '': () => match && t('Eşleşme: {}', match),
    }[row.why]();
    return why ? { ...row, detail: [why, row.detail].filter(Boolean).join(' · ') } : row;
  });
  return { found, enough: (enough && weighted.length > 0) || shares !== base, tags: genres.slice(0, 2).join(', ') };
}

// --- history and favorites ---

// 'all' (heard here), 'favorites' or 'on-air' (what the station says it played).
let tab = 'all';
/** The list the favorites tab shows; empty for the favorites themselves. */
let listId = '';
const gone = () => t('Bu liste artık yok; başka bir cihazda silinmiş.');
const lists = () => parseLists(read('lists', ''));
const shownList = () => lists().find((l) => l.id === listId);
function saveLists(all) {
  write('lists', format(all));
  renderSongs();
}
let played = { songs: [] }; // null songs: those heard of the station here
const radioTime = (at) => localTime(at * 1000);

// Radyo Eksen lets no other page read its list.
const PAGES = { eksen: 'https://radioeksen.com/' };

/** Asks the station for its list, only when that tab is opened. Without one: what was heard of it here. */
async function askStation() {
  const station = current();
  const mine = { station, songs: [], note: t('Aranıyor…') };
  played = mine;
  const source = station && songSource(station.url);
  if (!source || PAGES[source.kind]) {
    mine.songs = null;
    mine.note = t('{}: burada duyduğun şarkılar', station?.name ?? '');
    mine.page = PAGES[source?.kind];
    return;
  }
  renderSongs();
  try {
    const answer = await fetch(source.ask, { cache: 'no-store', signal: AbortSignal.timeout(10_000) });
    if (!answer.ok) throw new Error(answer.status);
    const found = playedSongs(source.kind, await answer.text(), Date.now() / 1000);
    // An empty answer says no more than none.
    if (!found.length) throw new Error('no songs');
    mine.songs = found.map(({ at, song }) => ({ when: radioTime(at), station: station.name, song }));
    mine.note = t('{}: radyonun son çaldıkları', station.name);
  } catch {
    mine.songs = null;
    mine.note = t('Radyonun listesi alınamadı; burada duyduğun şarkılar');
  }
  if (played === mine) renderSongs();
}

const songPositions = new Map();
let songPage = '';

function swipeSongs(direction) {
  const pages = [['all', ''], ['favorites', ''], ...lists().map(({ id }) => ['favorites', id]), ['on-air', '']];
  const at = pages.findIndex(([name, id]) => name === tab && (tab !== 'favorites' || id === listId));
  const next = pages[at + direction];
  if (at < 0 || !next) return;
  listId = next[1];
  openTab(next[0]);
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
    const content = $('no-songs').hidden ? $('songs') : $('no-songs');
    content.animate([{ transform: 'translateX(' + direction * 24 + 'px)', opacity: 0 }, { transform: 'none', opacity: 1 }], 150);
  }
}

function watchSwipes() {
  let start;
  let locked = false;
  let blockClick = false;
  let sample;
  const cancel = () => { start = null; };
  document.addEventListener('pointerdown', (event) => {
    if (!event.isPrimary) return cancel();
    blockClick = false;
    cancel();
    if (event.pointerType !== 'touch' || !event.target.closest('#songs, #no-songs')) return;
    if (event.clientX < 24 || event.clientX > innerWidth - 24) return;
    start = sample = event;
    locked = false;
  });
  document.addEventListener('pointermove', (event) => {
    if (event.pointerId !== start?.pointerId) return;
    if (!locked) {
      const dx = Math.abs(event.clientX - start.clientX);
      const dy = Math.abs(event.clientY - start.clientY);
      if (Math.hypot(dx, dy) < 8) return;
      if (dx <= 1.5 * dy) return cancel();
      locked = blockClick = true;
      $('history').setPointerCapture(event.pointerId);
    }
    if (event.timeStamp - sample.timeStamp > 100) sample = event;
  });
  document.addEventListener('pointerup', (event) => {
    if (event.pointerId !== start?.pointerId) return;
    const dx = event.clientX - start.clientX;
    const elapsed = event.timeStamp - sample.timeStamp;
    const fling = elapsed > 0 && (event.clientX - sample.clientX) * Math.sign(dx) >= 0.6 * elapsed;
    cancel();
    if (locked && (Math.abs(dx) >= Math.max(48, $('songs').clientWidth * 0.2) || fling)) swipeSongs(-Math.sign(dx));
  });
  document.addEventListener('pointercancel', cancel);
  $('history').addEventListener('contextmenu', (event) => {
    if (start && locked) {
      event.preventDefault();
      event.stopPropagation();
    }
    cancel();
  }, true);
  $('history').addEventListener('click', (event) => {
    if (!blockClick || !event.detail) return;
    event.preventDefault();
    event.stopPropagation();
  }, true);
}

if (!tv) watchSwipes();

function openTab(name) {
  tab = name;
  if (name === 'on-air') askStation();
  renderSongs();
}

function renderSongs() {
  if ($('history').hidden || $('song-sheet').open) return;
  const kept = read('favorites', []);
  const all = lists();
  const list = all.find((l) => l.id === listId);
  // Wait for station results before restoring a position in the on-air list.
  const loading = tab === 'on-air' && played.songs?.length === 0;
  const page = loading ? '' : tab === 'favorites' ? 'favorites/' + (list?.id ?? '') : tab;
  if (page !== songPage && songPage) songPositions.set(songPage, $('songs').scrollTop);
  const likedSongs = new Set(kept.map((f) => normalize(f.song)));
  const favorites = tab === 'favorites';
  const onAir = tab === 'on-air';
  const heardHere = () => read('history', []).filter((h) => h.station === played.station?.name).toReversed();
  // A list keeps the lines of lists.txt, which have no cover.
  const covers = read('listCovers', {});
  const mine = () => (list ? list.songs.map((s) => ({ ...s, cover: covers[s.song] })) : kept);
  const shown = onAir ? played.songs ?? heardHere() : (favorites ? mine() : read('history', [])).toReversed();
  const at = [...$('songs').children].findIndex((li) => li.contains(document.activeElement));
  const focusedSong = $('songs').children[at]?.firstChild.song;
  const column = at < 0 ? 0 : [...$('songs').children[at].children].indexOf(document.activeElement);
  for (const id of ['all', 'favorites', 'on-air']) $(id).setAttribute('aria-pressed', id === tab);
  // Pressed once more, it opens the lists.
  if (tv) $('favorites').replaceChildren(element('span', {}, list?.name ?? t('Favoriler')), element('span', { ariaHidden: 'true' }, '▾'));
  else {
    $('favorites').textContent = t('Listeler');
    if (listId && !list) {
      listId = '';
      toast(gone());
    }
    $('list-bar').hidden = !favorites;
    $('add-songs').hidden = !favorites || !list;
    if (favorites) listBar(kept, list, all);
  }
  if (tv && favorites) $('favorites').setAttribute('aria-haspopup', 'menu');
  else $('favorites').removeAttribute('aria-haspopup');
  $('songs-note').hidden = !onAir;
  if (onAir) {
    const page = played.page && !tv ? [' · ', element('a', { href: played.page, target: '_blank', rel: 'noopener' }, t('Radyonun sayfası'))] : [];
    $('songs-note').replaceChildren(played.note, ...page);
  }
  $('no-songs').hidden = shown.length > 0;
  // An empty list of the station is one still asked for.
  $('no-songs').textContent = onAir && played.songs ? '' : favorites ? (list ? t('Bu listede henüz şarkı yok.') : t('Henüz favori yok.')) : settings.keep || onAir ? t('Henüz şarkı yok.') : t('Şarkı geçmişi kapalı.');
  $('songs').replaceChildren(
    ...shown.map((h) => {
      const detail = [h.station, h.facts, h.when.slice(5)].filter(Boolean).join(' · ');
      const mark = element('span', { className: 'mark' }, h.station[0]?.toUpperCase() ?? '');
      if (h.cover) {
        const picture = element('img', { src: h.cover.replace('300x300', '100x100'), alt: '', loading: 'lazy' });
        picture.onerror = () => mark.replaceChildren(h.station[0]?.toUpperCase() ?? '');
        mark.replaceChildren(picture);
      }
      const row = element('button', { className: 'row', type: 'button' }, mark, element('span', {}, h.song, element('small', {}, detail)));
      row.song = h.song;
      // A television has nothing to search with.
      row.onclick = () => (tv ? like(h.station, h.song) : look(h.song));
      const on = likedSongs.has(normalize(h.song));
      const star = element('button', { className: `icon${on ? ' liked' : ''}`, type: 'button' }, icon(on ? 'hearted' : 'heart'));
      star.setAttribute('aria-label', on ? t('{}: favorilerden çıkar', h.song) : t('{}: favorilere ekle', h.song));
      star.onclick = () => like(h.station, h.song);
      const send = () => share(h.song, h.station, h.cover);
      if (!tv) star.oncontextmenu = (event) => {
        event.preventDefault();
        star.focus();
        send();
      };
      const more = element('button', { className: 'icon more', type: 'button' }, icon('more'));
      more.setAttribute('aria-label', t('{}: seçenekler', h.song));
      more.setAttribute('aria-haspopup', 'menu');
      const options = (anchor) => songMenu(anchor, h, favorites && list);
      more.onclick = () => options(more);
      row.oncontextmenu = (event) => {
        event.preventDefault();
        options(row);
      };
      const li = element('li', {}, row, star, more);
      if (tv) star.before(element('button', { className: 'icon', ariaLabel: t('{} paylaş', h.song), onclick: send }, icon('share')));
      return li;
    }),
  );
  if (page !== songPage) {
    songPage = page;
    $('songs').scrollTop = songPositions.get(page) ?? 0;
    if (at >= 0) $(tab).focus();
  } else if (at >= 0) {
    const same = shown[at]?.song === focusedSong ? at : shown.findIndex((h) => h.song === focusedSong);
    const row = $('songs').children[same < 0 ? Math.min(at, shown.length - 1) : same];
    (row?.children[column] ?? $(tab)).focus();
  }
}

// --- song lists ---

function listBar(kept, list, all) {
  const chips = $('chips');
  const focused = chips.contains(document.activeElement);
  const active = document.activeElement.value;
  const name = list?.name ?? t('Favoriler');
  $('list-more').ariaLabel = t('{}: seçenekler', name);
  $('list-more').disabled = !list && !kept.length;
  $('add-songs').onclick = () => addSongs(list);
  chips.replaceChildren(...[{ id: '', name: t('Favoriler'), songs: kept }, ...all].map(({ id, name, songs }) => {
    const chip = element('button', { value: id, ariaPressed: String(listId === id) }, name + ' · ' + songs.length);
    chip.onclick = () => {
      listId = id;
      renderSongs();
    };
    return chip;
  }));
  const selected = chips.querySelector('[aria-pressed=true]');
  if (focused) ([...chips.children].find((b) => b.value === active) ?? selected).focus();
  selected.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

function saveEntries(all, list, entries) {
  const covers = read('listCovers', {});
  for (const entry of entries) {
    put(list, entry);
    if (entry.cover) covers[entry.song] = entry.cover;
  }
  if (entries.some((s) => s.cover)) write('listCovers', covers);
  saveLists(all);
}

async function addSongs(list, quiet = false) {
  const choices = candidates(list, read('history', []), read('favorites', []));
  if (!choices.length) {
    if (!quiet) toast(t('Eklenecek başka şarkı yok. Dinledikçe burada çıkar.'));
    return;
  }
  const picked = await choose(t('{}: şarkı ekle', list.name), choices.map((s) => [s, s.song]), [], Infinity, t('Ekle'));
  if (!picked?.length) return;
  const all = lists();
  const current = all.find((l) => l.id === list.id);
  if (!current) return toast(gone());
  saveEntries(all, current, picked.reverse());
}

function songMenu(anchor, heard, list) {
  const { station, song, cover } = heard;
  if (tv) return menu(anchor, [{ text: t('Listeye ekle…'), run: () => listChoice(anchor, station, song) }]);
  const copy = (text, message) => {
    if (text) navigator.clipboard.writeText(text).then(() => toast(message), () => {});
  };
  menu(anchor, [
    { text: t('Listeye ekle…'), run: () => songSheet(heard) },
    ...(list ? [{ text: t('Bu listeden çıkar'), run: () => {
      const all = lists();
      const current = all.find((l) => l.id === list.id);
      if (!current) return toast(gone());
      take(current, song);
      saveLists(all);
    } }] : []),
    { text: t('Şarkı adını kopyala'), run: () => copy(song, t('Şarkı adı kopyalandı')) },
    { text: t('Paylaş'), run: () => share(song, station, cover) },
    { text: t('Bağlantıyı kopyala'), run: () => copy(shareLink(location.href, 'song', song, false), t('Bağlantı kopyalandı')) },
  ]);
}

function songSheet(heard) {
  const sheet = $('song-sheet');
  const { song } = heard;
  const known = read('history', []).findLast((s) => s.song === song) ?? read('favorites', []).find((s) => s.song === song);
  const entry = { ...known, ...heard, cover: heard.cover || known?.cover || read('listCovers', {})[song] };
  const refresh = (focus) => {
    const favorites = { id: '', name: t('Favoriler'), songs: read('favorites', []) };
    $('memberships').replaceChildren(...[favorites, ...lists()].map((list) => {
      const box = element('input', { type: 'checkbox', value: list.id, checked: has(list, song) });
      box.onchange = () => {
        const wanted = box.checked;
        const all = lists();
        const own = all.find((l) => l.id === list.id);
        $('sheet-alert').textContent = '';
        if (!list.id) {
          const fresh = { songs: read('favorites', []) };
          if (wanted) put(fresh, entry);
          else take(fresh, song);
          write('favorites', fresh.songs);
          showPlayer();
        } else if (!own) $('sheet-alert').textContent = gone();
        else if (wanted) saveEntries(all, own, [entry]);
        else {
          take(own, song);
          saveLists(all);
        }
        refresh(list.id);
      };
      return element('label', {}, box, list.name + ' · ' + list.songs.length);
    }));
    if (focus !== undefined) ([...$('memberships').querySelectorAll('input')].find((box) => box.value === focus) ?? $('done')).focus();
  };
  $('sheet-song').textContent = song;
  $('sheet-alert').textContent = '';
  $('sheet-new').onclick = () => newList((all) => {
    saveEntries(all, all.at(-1), [entry]);
    refresh(all.at(-1).id);
  });
  $('done').onclick = () => sheet.close();
  sheet.onclick = (event) => {
    if (event.target === sheet) {
      const r = sheet.getBoundingClientRect();
      if (event.clientX < r.left || event.clientX > r.right || event.clientY < r.top || event.clientY > r.bottom) sheet.close();
    }
  };
  sheet.onclose = renderSongs;
  refresh();
  sheet.showModal();
}

/** Puts the song into a list, or takes it out of one that has it. */
function listChoice(anchor, station, song) {
  const known = read('history', []).findLast((h) => h.song === song) ?? read('favorites', []).find((f) => f.song === song);
  const change = (all, list) => {
    if (has(list, song)) take(list, song);
    else {
      put(list, { when: now(), station, song, facts: known?.facts });
      if (known?.cover) write('listCovers', { ...read('listCovers', {}), [song]: known.cover });
    }
    saveLists(all);
  };
  menu(anchor, [
    ...lists().map(({ id, name, songs }) => ({
      text: name,
      checked: has({ songs }, song),
      // Read again: another tab may have changed them.
      run: () => {
        const all = lists();
        const list = all.find((l) => l.id === id);
        if (list) change(all, list);
      },
    })),
    { text: t('Yeni liste…'), run: () => newList((all) => change(all, all.at(-1))) },
  ]);
}

/** Asks for a name and opens a list under it; `then` gets all of them, the new one last. */
async function newList(then) {
  const full = () => {
    if (lists().length < MOST_LISTS) return false;
    const message = t('En çok 12 liste olabilir.');
    if ($('song-sheet').open) $('sheet-alert').textContent = message;
    else toast(message);
    return true;
  };
  if (full()) return;
  const name = await askText(t('Liste adı'));
  if (name === null || full()) return;
  const all = lists();
  if (create(all, newId(), name)) then(all);
}

function listMenu() {
  const show = (id) => {
    listId = id;
    renderSongs();
    $('favorites').focus();
  };
  const list = shownList();
  const edit = (change) => {
    const all = lists();
    change(all, all.findIndex((l) => l.id === list.id));
    saveLists(all);
    (tv || $('list-more').disabled ? $('favorites') : $('list-more')).focus();
  };
  const songs = list?.songs ?? read('favorites', []);
  menu(tv ? $('favorites') : $('list-more'), [
    ...(tv ? [
      { text: t('Favoriler'), checked: !list, run: () => show('') },
      ...lists().map(({ id, name }) => ({ text: name, checked: id === list?.id, run: () => show(id) })),
      {
        text: t('Yeni liste…'),
        run: () => newList((all) => {
          listId = all.at(-1).id;
          saveLists(all);
          $('favorites').focus();
        }),
      },
    ] : songs.length ? [{ text: t('Spotify’a aktar'), run: () => toSpotify(songs.toReversed()) }] : []),
    ...(list ? [
      {
        text: t('Listenin adını değiştir'),
        run: async () => {
          const name = await askText(t('Liste adı'), list.name);
          if (name !== null) edit((all, at) => at >= 0 && rename(all[at], name));
        },
      },
      {
        text: t('Listeyi sil'),
        run: async () => {
          if (shownList()?.songs.length) {
            const question = tv ? t('{} silinsin mi?', list.name) : t('“{}” silinsin mi? Şarkılar favorilerde, geçmişte ve öteki listelerde kalır.', list.name);
            if (await ask(question, [t('Vazgeç'), t('Sil')]) !== t('Sil')) return;
          }
          listId = '';
          edit((all, at) => at >= 0 && all.splice(at, 1));
        },
      },
    ] : []),
  ]);
}

// --- screens: the address says which one, so the browser's back button works ---

function share(song, station = '', cover) {
  const dialog = $('share');
  const web = element('input', { type: 'checkbox', checked: new URLSearchParams(location.search).get('web') === '1' });
  const field = element('input', { readOnly: true, ariaLabel: t('Paylaşım bağlantısı') });
  const copy = element('button', {}, t('Kopyala'));
  // The card as a file: made before the click, which a browser forgets while it waits.
  let card = null;
  const sends = Boolean(navigator.canShare?.({ files: [new File(['a'], 'radiolet.jpg', { type: 'image/jpeg' })] }));
  const send = element('button', { hidden: !navigator.share }, t('Cihazda paylaş'));
  // Where a finger works the page, sending does the same.
  const copyCard = element('button', { hidden: !window.ClipboardItem || (sends && matchMedia('(pointer: coarse)').matches) }, t('Resmi kopyala'));
  const canvas = element('canvas', { role: 'img', dir: 'auto' });
  const note = element('p', { role: 'status' });
  const kind = element('select', { ariaLabel: t('Paylaş') });
  if (song) kind.add(new Option(t('Şarkı'), 'song'));
  if (station) kind.add(new Option(t('İstasyon'), 'station'));
  const update = () => {
    const name = kind.value === 'song' ? song : station;
    field.value = shareLink(location.href, kind.value, name, web.checked);
    copy.disabled = send.disabled = copyCard.disabled = !field.value;
    note.textContent = !field.value ? t('Bağlantı oluşturulamadı.') :
      ['127.0.0.1', 'localhost', '[::1]'].includes(location.hostname) ? t('Yerel bağlantı yalnızca bu cihazda çalışır.') : '';
  };
  const words = () => caption(kind.value, kind.value === 'song' ? song : station, station, field.value);
  const draw = async () => {
    card = null;
    const asSong = kind.value === 'song';
    const url = [current(), ...stations()].find((s) => s?.name === station)?.url;
    const wanted = () => dialog.contains(canvas) && (kind.value === 'song') === asSong;
    canvas.ariaLabel = asSong ? song : station;
    const keep = () => canvas.toBlob((blob) => { if (wanted()) card = blob; }, 'image/jpeg', 0.9);
    const drawn = drawCard(canvas, { song: asSong ? song : '', station }, [asSong && cover, logos[url]], wanted);
    keep();
    await drawn;
    if (wanted()) keep();
  };
  web.onchange = update;
  kind.onchange = () => { update(); draw(); };
  field.onclick = () => field.select();
  copy.onclick = async () => {
    try {
      await navigator.clipboard.writeText(field.value);
      note.textContent = t('Bağlantı kopyalandı.');
    } catch {
      field.select();
      note.textContent = t('Bağlantıyı elle kopyala.');
    }
  };
  send.onclick = async () => {
    try {
      await navigator.share(sends && card ?
        { files: [new File([card], 'radiolet.jpg', { type: 'image/jpeg' })], text: words() } :
        { title: canvas.ariaLabel, url: field.value });
    } catch (error) {
      if (error.name !== 'AbortError') note.textContent = t('Bağlantıyı elle kopyala.');
    }
  };
  copyCard.onclick = async () => {
    try {
      await navigator.clipboard.write([new ClipboardItem({
        'image/png': new Promise((done) => canvas.toBlob(done)),
        'text/plain': new Blob([words()], { type: 'text/plain' }),
      })]);
      note.textContent = t('Resim kopyalandı.');
    } catch {
      note.textContent = t('Resim kopyalanamadı.');
    }
  };
  dialog.replaceChildren(element('h2', { id: 'share-title' }, t('Paylaş')), kind, canvas,
    element('label', {}, web, ' ', t('Yalnızca web sürümünde aç')), field, note,
    element('div', { className: 'actions' }, element('button', { onclick: () => dialog.close() }, t('Kapat')), copy, copyCard, send));
  update();
  dialog.showModal();
  draw();
}

/** The address of the app itself. */
async function shareApp() {
  const url = location.origin + location.pathname;
  try {
    if (navigator.share) return await navigator.share({ title: 'RadioLet', url });
    await navigator.clipboard.writeText(url);
    toast(t('Bağlantı kopyalandı.'));
  } catch (error) {
    if (error.name !== 'AbortError') toast(url);
  }
}

function toSpotify(songs) {
  exportFavorites($('playlist'), songs, read('spotifyClientId', ''), (id) => write('spotifyClientId', id));
}

async function preview({ kind, text }) {
  const song = kind === 'song';
  const local = song ? [] : stations().filter((s) => s.name === text);
  // A television has nothing to search with.
  const action = song ? !tv && t('Şarkıyı ara') + ' · ' + SERVICES[settings.service][0] :
    local.length === 1 ? t('Çal') : t('İstasyon ara');
  const label = song ? t('Paylaşılan şarkı · {}', text) : t('Paylaşılan istasyon · {}', text);
  const { platform } = navigator.userAgentData ?? {}; // Chromium's alone; others show an error where the app is missing
  const inApp = new URLSearchParams(location.search).get('web') === '1' ? '' : appLink(platform, kind, text);
  // Windows asks for the app and stays silent without it; Android wants a press.
  if (inApp && platform === 'Windows') location.href = inApp;
  const press = inApp && platform === 'Android' && t('Uygulamada aç');
  const answer = await ask(label, [t('Kapat'), press, action].filter(Boolean));
  if (press && answer === press) location.href = inApp;
  if (answer !== action) return;
  if (song) look(text);
  else if (local.length === 1) play(local[0]);
  else {
    sharedSearch = text;
    open('search');
  }
}

let sharedSearch = '';
const SCREENS = ['search', 'history', 'settings', 'about', 'guide'];
/** What each screen was opened with; it gets the focus back. */
const openers = {};
let shown = 'main';

function open(screen) {
  openers[screen] = document.activeElement;
  location.hash = screen;
}

function close() {
  // Opened by a link from outside there is nothing to go back to.
  if (history.state?.inside) history.back();
  else location.hash = location.hash.startsWith('#settings/') ? 'settings' : '';
}

function route(event) {
  const inside = event !== undefined;
  const screen = location.hash.startsWith('#settings/') ? 'settings' :
    SCREENS.find((s) => location.hash === `#${s}`) ?? 'main';
  if (screen !== 'main' && inside) history.replaceState({ inside: true }, '');
  for (const id of ['main', ...SCREENS]) $(id).hidden = id !== screen;
  const opener = openers[shown];
  shown = screen;
  document.querySelector('dialog[open]:not([aria-busy=true])')?.close();
  if (screen === 'search') {
    $('query').value = sharedSearch;
    submitted = '';
    popular = homeOnly = false;
    show([]);
    search(false, !!sharedSearch);
    sharedSearch = '';
    $('query').focus();
  } else if (screen === 'history') {
    renderSongs();
    ($('songs').querySelector('.row') ?? $(tab)).focus();
  } else if (screen === 'settings') {
    renderSettings();
    $('options').scrollTop = 0;
    const previous = event?.oldURL?.split('#settings/')[1];
    const row = [...$('options').querySelectorAll('button')].find((b) => b.dataset.section === previous);
    const back = opener?.isConnected && opener.checkVisibility() ? opener : row;
    (back ?? $('options').querySelector('button')).focus();
  } else if (screen === 'about') {
    (opener?.isConnected && opener.checkVisibility() ? opener : $('about').querySelector('a')).focus();
  } else if (screen === 'guide') {
    $('guide').querySelector('.back').focus();
  } else {
    clearTimeout(typed);
    searching.abort();
    showPlayer();
    if (opener?.isConnected) opener.focus();
    if (location.hash.startsWith('#favorites=')) {
      const songs = sharedFavorites(location.hash);
      history.replaceState(null, '', location.pathname + location.search);
      if (!songs.length) toast(t('Geçersiz paylaşım bağlantısı.'));
      else if (!document.querySelector('dialog[open]')) toSpotify(songs.map((song) => ({ song })));
    } else if (/^#(station|song)=/.test(location.hash)) {
      const item = sharedItem(location.hash);
      history.replaceState(null, '', location.pathname + location.search);
      if (!item) toast(t('Geçersiz paylaşım bağlantısı.'));
      else if (!document.querySelector('dialog[open]')) preview(item);
    }
  }
}

// --- menus ---

function sleepMenu() {
  menu(
    $('sleep'),
    [15, 30, 60, 0].map((minutes) => ({ text: minutes ? t('{} dakika', minutes) : t('Kapalı'), run: () => player.sleep(minutes) })),
  );
}

/** It has little to go by without the listening history. */
function setSmartNext(on) {
  if (on && !settings.listening) setListening(true);
  settings.smartNext = on;
  cancelDiscovery();
}

function applySettings() {
  const smart = settings.smartNext && settings.listening;
  $('next').classList.toggle('smart', smart);
  setIcon($('next'), 'next', smart ? t('Sonraki öneri') : t('Sonraki istasyon'));
  $('next').title = $('next').getAttribute('aria-label');
  $('smart').setAttribute('aria-pressed', smart);
  $('smart').title = t('Akıllı Next');
  $('discover').title = t('İstasyon keşfet');
  document.documentElement.dataset.theme = settings.theme;
  write('settings', settings);
}

// --- settings: the page of the Android app ---

const optionRow = (name, end, run) => element('button', { className: 'option', type: 'button', onclick: run }, element('span', {}, name), end);

/** A row that opens a list to pick from. */
function choiceRow(name, options, now, pick) {
  const row = optionRow(name, element('b', {}, options.find(([value]) => value === now)?.[1] ?? ''), async () => {
    const chosen = await choose(name, options, now);
    if (chosen === null || chosen === now) return;
    pick(chosen);
    applySettings();
    renderSettings();
  });
  row.setAttribute('aria-haspopup', 'dialog');
  return row;
}

function switchRow(name, on, run) {
  const row = optionRow(name, element('i'), async () => {
    await run(!on);
    applySettings();
    renderSettings();
  });
  row.setAttribute('role', 'switch');
  row.setAttribute('aria-checked', on);
  return row;
}

/** Turning suggestions off also deletes the minutes; Smart Next cannot do without them. */
function setListening(on) {
  settings.listening = on;
  player.resetListening();
  if (on) return;
  cancelDiscovery();
  lastPicks = null;
  recentPicks.length = 0;
  pickCount = 0;
  settings.smartNext = false;
  forget('listened');
  forget('shown');
}

async function pickStyles() {
  const options = STYLES.map((tag, i) => [tag, STYLE_NAMES[i]]).sort(([, a], [, b]) => a.localeCompare(b, document.documentElement.lang));
  const chosen = await choose(t('Sevdiğin tarzlar (en çok {})', MOST_STYLES), options, settings.styles, MOST_STYLES);
  if (!chosen) return false;
  settings.styles = chosen;
  if (chosen.length) settings.priority = 'preferences';
  else if (settings.priority === 'preferences') settings.priority = 'smart';
  cancelDiscovery();
  applySettings();
  renderSettings();
  return true;
}

/** Those whose mark is taken away may be suggested again. */
async function pickUnwanted() {
  const all = read('unwanted', []);
  const still = await choose(t('Önerilmeyenler'), all.map((s) => [s.url, s.name]), all.map((s) => s.url));
  if (!still) return;
  write('unwanted', all.filter((s) => still.includes(s.url)));
  renderSettings();
}

function renderSettings() {
  if ($('settings').hidden) return;
  const flip = (key, name) => switchRow(name, settings[key], (on) => {
    settings[key] = on;
    cancelDiscovery();
  });
  const note = (words) => element('p', { className: 'caption' }, words);
  const listRow = (name, value, run) => {
    const row = optionRow(name, element('b', {}, value), run);
    row.setAttribute('aria-haspopup', 'dialog');
    return row;
  };
  const unwanted = read('unwanted', []).length;
  const groups = [
    ['look', t('Görünüm ve dil'), [
      choiceRow(t('Tema'), [['', t('Sistem')], ['dark', t('Koyu')], ['light', t('Açık')]], settings.theme === 'amoled' ? 'dark' : settings.theme, (value) => (settings.theme = value)),
      // In both languages, so that a wrong choice can be undone.
      choiceRow(t('Dil / Language'), [['', t('Otomatik')], ['tr', 'Türkçe'], ['en', 'English']], settings.lang, (value) => {
        settings.lang = value;
        write('settings', settings);
        // Every text is put in place at the start.
        location.reload();
      }),
      switchRow('AMOLED', settings.theme === 'amoled', (on) => (settings.theme = on ? 'amoled' : 'dark')),
      ...(document.documentElement.requestFullscreen
        ? [switchRow(t('Tam ekran'), Boolean(document.fullscreenElement), (on) => (on ? document.documentElement.requestFullscreen() : document.exitFullscreen()).catch(() => {}))]
        : []),
    ]],
    ['play', t('Çalma'), [
      ...($('volume-row').hidden ? [] : [
        switchRow(t('Ses düzeyini dengele'), settings.even, (on) => {
          settings.even = on;
          evenOut();
          measuring = '';
          measure(player.state);
        }),
        note(t('İzin veren istasyonlar çalarken bir kez ölçülür; yüksek olanlar ötekilerin düzeyine kısılır.')),
      ]),
    ]],
    ['stations', t('İstasyon listesi'), [
      optionRow(t('Listeyi dosyaya kaydet'), element('b', {}, 'stations.txt'), exportList),
      optionRow(t('Liste dosyası aç'), element('b', {}, 'stations.txt'), () => $('file').click()),
    ]],
    ['songs', t('Şarkılar ve geçmiş'), [
      // A television has nothing to search with.
      ...(tv ? [] : [choiceRow(t('Şarkı arama servisi'), SERVICES.map(([name], i) => [i, name]), settings.service, (value) => (settings.service = value))]),
      flip('cover', t('Kapak, şarkı ve sanatçı bilgisi')),
      note(t('Tarz, yıl ve kapak (Cover Art Archive) için şarkı adını MusicBrainz’e; sanatçının türü için Enter ile aradığını iTunes ve MusicBrainz’e gönderir.')),
      switchRow(t('Şarkı bildirimi'), settings.notify, async (on) => {
        settings.notify = on && (await globalThis.Notification?.requestPermission()) === 'granted';
        if (on && !settings.notify) toast(t('Tarayıcı bildirime izin vermiyor.'));
      }),
      switchRow(t('Şarkı geçmişi tut'), settings.keep, (on) => {
        settings.keep = on;
        if (!on && account.history) account.setHistory(false);
      }),
      optionRow(t('Şarkı geçmişini sil'), '', clearHistory),
    ]],
    ['picks', t('Öneriler ve Akıllı Next'), [
      switchRow(t('Akıllı Next'), settings.smartNext, setSmartNext),
      note(t('Sonraki, listedeki istasyon yerine bir öneriye geçer; bildirimde, kulaklıkta ve kumandada da. Önceki listede kalır.')),
      choiceRow(t('Öneri önceliği'), [['smart', t('Akıllı')], ['artist', t('Sanatçı')], ['style', t('Tarz')], ['preferences', t('Tercihlerim')]], settings.priority, (value) => {
        settings.priority = value;
        cancelDiscovery();
        if (value === 'preferences' && !settings.styles.length) pickStyles();
      }),
      listRow(t('Sevdiğin tarzlar'), styleNames() || t('Seçilmedi'), pickStyles),
      flip('boostFavorites', t('Favori sanatçıları öne çıkar')),
      flip('reduceRepeats', t('Tekrarı azalt')),
      ...(unwanted ? [listRow(t('Önerilmeyenler'), String(unwanted), pickUnwanted)] : []),
      switchRow(t('Öneri için geçmiş tut'), settings.listening, setListening),
      flip('artists', t('Dinlediğin sanatçıların türü')),
      note(t('Öneriler geçmişindeki sanatçıların türüne de bakar; bunun için bir yere bir şey gönderilmez.')),
    ]],
    // A television has no way to type a password in a second window.
    ...(tv ? [] : [['account', t('Hesap ve eşitleme'), [
      optionRow(t('Google ile eşitle'), element('b', {}, !account.email ? t('Kapalı') : account.asleep ? t('Yeniden bağlan') : t(SYNC_STATUS[account.status] ?? 'Şimdi eşitle')), accountMenu),
      note(t('Favorilerin ve şarkı listelerin bütün cihazlarında aynı olur. Kendi Drive’ında, RadioLet klasöründe dururlar; uygulama başka dosyanı göremez.')),
    ]]]),
  ].filter(([, , rows]) => rows.length);
  const at = [...$('options').querySelectorAll('button')].indexOf(document.activeElement);
  const section = !tv && groups.find(([id]) => location.hash === '#settings/' + id);
  document.querySelector('#settings h1').textContent = section ? section[1] : t('Ayarlar');
  $('open-about').hidden = Boolean(section);
  const group = (rows) => element('div', { className: 'group' }, ...rows);
  if (tv) $('options').replaceChildren(...groups.flatMap(([, title, rows]) => [element('h2', {}, title), group(rows)]));
  else if (section) $('options').replaceChildren(group(section[2]));
  else $('options').replaceChildren(group(groups.map(([id, title]) => {
    const row = optionRow(title, element('b', { ariaHidden: 'true' }, '›'), () => open('settings/' + id));
    row.dataset.section = id;
    return row;
  })));
  $('options').querySelectorAll('button')[at]?.focus();
}

// --- stations.txt ---

async function importList(file) {
  if (!file) return;
  let content;
  try {
    if (file.size > 1_000_000) throw new Error('too large');
    content = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
  } catch {
    return ask(t('Dosya okunamadı veya yazılamadı. Liste, küçük bir UTF-8 metin dosyasıdır.'), [t('Tamam')]);
  }
  const found = core.parse(content);
  if (!found.length) return ask(t('Sonuç yok.'), [t('Tamam')]);
  const answer = await ask(t('Dosyadaki istasyon: {}', found.length), [t('Vazgeç'), t('Listeyi değiştir'), t('Sona ekle')]);
  if (answer === t('Listeyi değiştir')) setList(content);
  else if (answer === t('Sona ekle')) setList(core.groups(content).reduce((all, g) => g.stations.reduce((more, s) => core.add(more, s.name, s.url, g.name) ?? more, all), text));
  else return;
  toast(t('Liste güncellendi.'));
}

function exportList() {
  const link = element('a', { href: URL.createObjectURL(new Blob([text], { type: 'text/plain' })), download: 'stations.txt' });
  link.click();
  // Some browsers start the download later.
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
}

// --- wiring ---

$('toggle').onclick = () => {
  if (playing()) return player.stop();
  const station = current();
  if (station) play(station);
};
$('previous').onclick = () => step(-1);
$('discover').onclick = () => discover();
$('next').onclick = () => step(1);
$('volume').oninput = () => setVolume(Number($('volume').value));
$('open-search').onclick = () => open('search');
$('open-history').onclick = () => {
  tab = 'all';
  open('history');
};
for (const back of document.querySelectorAll('.back')) back.onclick = close;
$('by-address').onclick = () => edit(null);
$('cancel').onclick = () => $('form').close();
$('smart').onclick = () => {
  setSmartNext(!(settings.smartNext && settings.listening));
  applySettings();
  // With suggestions on, a station can be refused.
  showPlayer();
  toast(settings.smartNext ? t('Sonraki artık bir öneri çalar. Bunun için dinleme süresi bu cihazda tutulur.') : t('Sonraki artık listende ilerler.'));
};
$('menu').onclick = () => open('settings');
$('open-about').onclick = () => open('about');
$('open-guide').onclick = () => open('guide');
$('guide-done').onclick = close;
$('share-app').hidden = tv;
$('share-app').onclick = shareApp;
$('feedback').href = `feedback#${tv ? 'tv' : 'web'}/${$('version').textContent}`;
document.addEventListener('fullscreenchange', renderSettings);
$('sleep').onclick = sleepMenu;
const currentSongMenu = (anchor) => songMenu(anchor, { station: current().name, song: player.state.song, cover: player.state.cover, when: now() });
const shareCurrent = () => share(player.state.song, current()?.name, player.state.cover);
$('share-current').onclick = shareCurrent;
if (!tv) $('like').oncontextmenu = (event) => {
  event.preventDefault();
  $('like').focus();
  shareCurrent();
};
$('like').onclick = () => like(player.state.station.name, player.state.song);
$('song').onclick = () => player.state.song && !tv && look(player.state.song);
// A long press or a right click.
$('song').oncontextmenu = (event) => {
  if (!player.state.song || tv) return;
  event.preventDefault();
  currentSongMenu($('song'));
};
$('song').onkeydown = (event) => event.key === 'Enter' && $('song').click();
$('logo').onerror = () => ($('logo').hidden = true);
$('keep').onclick = () => {
  const station = unlisted();
  if (!station || !setList(core.add(text, station.name, station.url))) return;
  saved.last = station.url;
  write('state', saved);
  showPlayer();
  focusStation(station.url);
};
/** Goes on to another suggestion, and this one does not come back until the settings say so. */
$('never').onclick = () => {
  const { name, url } = unlisted();
  write('unwanted', [...read('unwanted', []), { name, url }]);
  toast(t('{} bir daha önerilmeyecek. Ayarlar > Öneriler ve Akıllı Next bunu geri alır.', name));
  showPlayer();
  discover();
};
$('styles').onclick = async () => (await pickStyles()) && search();
$('first').onclick = () => chooseTab(false);
$('second').onclick = () => chooseTab(true);
$('allow').onclick = () => {
  setListening(true);
  applySettings();
  search();
};
$('query').onkeydown = (event) => event.key === 'Enter' && search(true);
// Emptying the box brings the two lists back.
$('query').oninput = () => {
  submitted = '';
  searching.abort();
  $('results').classList.remove('waiting');
  clearTimeout(typed);
  typed = setTimeout(search, $('query').value ? 400 : 0);
};
$('all').onclick = () => {
  openTab('all');
};
$('new-list').onclick = () => newList((all) => {
  const list = all.at(-1);
  listId = list.id;
  saveLists(all);
  addSongs(list, true);
});
$('list-more').onclick = listMenu;
$('favorites').onclick = () => (tv && tab === 'favorites' ? listMenu() : openTab('favorites'));
$('song-more').onclick = () => currentSongMenu($('song-more'));
$('on-air').onclick = () => openTab('on-air');
$('file').onchange = async () => {
  await importList($('file').files[0]);
  $('file').value = '';
};

addEventListener('hashchange', route);

document.addEventListener('keydown', (event) => {
  if (arrows(event)) return;
  const leave = event.key === 'GoBack' || (event.key === 'Escape' && !event.target.value);
  if (leave && event.target.id === 'query') return close();
  if (event.target.matches('input, select') || event.ctrlKey || event.altKey || event.metaKey) return;
  const onScreen = !document.querySelector('dialog[open]');
  if (event.key === 'ChannelUp') step(1);
  else if (event.key === 'ChannelDown') step(-1);
  else if (event.key === 'Escape' && onScreen && !$('main').hidden) return;
  else if ((event.key === 'Escape' || event.key === 'Backspace' || event.key === 'GoBack') && onScreen && $('main').hidden) close();
  else if (event.key === 'm') audio.muted = !audio.muted;
  else if (event.key === ' ' && event.target === document.body) $('toggle').click();
  else return;
  event.preventDefault();
});

// Touch browsers do not all dispatch contextmenu on a button.
if (!tv) document.addEventListener('pointerdown', (event) => {
  const target = event.target.closest('#songs .row, #songs .icon:not(.more), #like, #song.opens');
  if (!target || event.pointerType !== 'touch') return;
  const listeners = new AbortController();
  const cancel = () => {
    clearTimeout(timer);
    listeners.abort();
  };
  const timer = setTimeout(() => {
    cancel();
    if (target.isConnected && !document.querySelector('dialog[open]')) {
      target.dispatchEvent(new MouseEvent('contextmenu', { cancelable: true }));
    }
  }, 550);
  for (const name of ['pointerup', 'pointercancel', 'contextmenu']) {
    document.addEventListener(name, cancel, { capture: true, signal: listeners.signal });
  }
});

// OK held down on a station or a song opens its menu, as on the television app.
let held = null;
let opened = false;
document.addEventListener(
  'keydown',
  (event) => {
    if (event.key !== 'Enter') return;
    if (event.repeat && held) event.preventDefault();
    const row = event.target.closest?.('#list .row, #songs .row') ?? (event.repeat ? held : null);
    if (!row) return;
    event.preventDefault();
    if (!event.repeat) held = row;
    else if (held === row && event.target === row) {
      opened = true;
      row.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    }
  },
  true,
);
document.addEventListener('keyup', (event) => {
  if (event.key !== 'Enter') return;
  if (held && !opened && event.target === held) held.click();
  held = null;
  opened = false;
});

// Another tab of the app changed the list.
addEventListener('storage', (event) => {
  if (event.key === 'radiolet.favorites') showPlayer();
  if (['radiolet.lists', 'radiolet.favorites', 'radiolet.history'].includes(event.key)) return renderSongs();
  if (event.key === 'radiolet.closedGroups') return renderList();
  if (event.key !== 'radiolet.list') return;
  text = read('list', text);
  renderList();
});

navigator.serviceWorker?.register('sw.js');
navigator.serviceWorker?.addEventListener('message', ({ data }) => like(data.station, data.song));
navigator.storage?.persist?.();

applySettings();
// Where the page cannot set the volume, as on iPhone, the slider would do nothing.
audio.volume = 0.5;
$('volume-row').hidden = audio.volume !== 0.5;
setVolume(ownVolume(saved.last), false);
renderList();
const cameTo = location.hash; // `route` takes a shared link out of the address
route();
// Nothing is new to who has just come.
if (read('state', null) === null) $('guide-new').before($('guide-how'));
// One more whenever its texts tell about something new: then the page opens by itself, once. A shared link has its own question.
const GUIDE = 3;
if (!cameTo && read('guide', 0) < GUIDE) {
  write('guide', GUIDE);
  open('guide');
}
if (current()) logo(current());
learnCountries();
account.start();
// With a remote one press then plays the last station.
if (tv && !$('main').hidden) focusStation(current()?.url);
