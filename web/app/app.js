// The page: station list, search, history, favorites and settings.
import { load as loadCore } from './core.js';
import { heard as addHeard, searchWords, toggled } from './logic.js';
import { createPlayer } from './player.js';

const API = 'https://all.api.radio-browser.info/json/stations/';
// Same order as the Windows app.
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

// Everything stays in this browser.
const read = (key, fallback) => {
  try {
    return JSON.parse(localStorage.getItem(`radiolet.${key}`)) ?? fallback;
  } catch {
    return fallback;
  }
};
const write = (key, value) => localStorage.setItem(`radiolet.${key}`, JSON.stringify(value));

const core = await loadCore(fetch('core.wasm').then((r) => r.arrayBuffer()));
let text = read('list', null) ?? core.defaults();
const settings = { theme: '', service: 0, cover: true, keep: true, notify: false, ...read('settings', {}) };
const saved = { last: '', volume: 50, volumes: {}, ...read('state', {}) };
const logos = read('logos', {});

const stations = () => core.parse(text);

function setList(changed) {
  if (changed === null) return false;
  text = changed;
  write('list', text);
  renderStations();
  return true;
}

function element(tag, properties = {}, ...children) {
  const made = Object.assign(document.createElement(tag), properties);
  made.append(...children);
  return made;
}

/** A list row: the main button, then small ones. */
function row(title, detail, open, ...extra) {
  const main = element('button', { className: 'main', onclick: open }, title);
  if (detail) main.append(element('small', {}, detail));
  return element('li', {}, main, ...extra);
}

function small(label, symbol, run, disabled = false) {
  const button = element('button', { onclick: run, title: label, disabled }, symbol);
  button.setAttribute('aria-label', label);
  return button;
}

// --- player ---

const player = createPlayer(audio, { changed: render, heard: newSong, isName: core.isName, step });

function play(station) {
  saved.last = station.url;
  write('state', saved);
  setVolume(saved.volumes[station.url] ?? saved.volume, false);
  player.play(station);
  logo(station);
}

function step(by) {
  const all = stations();
  if (!all.length) return;
  const at = all.findIndex((s) => s.url === player.state.station?.url);
  play(all[at < 0 ? 0 : (at + by + all.length) % all.length]);
}

function toggle() {
  const { station, status } = player.state;
  if (status !== 'stopped') return player.stop();
  const all = stations();
  const next = station ?? all.find((s) => s.url === saved.last) ?? all[0];
  if (next) play(next);
}

/** Every station keeps its own volume. */
function setVolume(volume, keep = true) {
  audio.volume = volume / 100;
  $('volume').value = volume;
  if (!keep) return;
  saved.volume = volume;
  const url = player.state.station?.url;
  if (url) saved.volumes[url] = volume;
  write('state', saved);
}

function render({ station, status, song, cover }) {
  const shown = station ?? stations().find((s) => s.url === saved.last);
  const picture = cover || logos[shown?.url] || 'icon.svg';
  if ($('art').getAttribute('src') !== picture) $('art').src = picture;
  $('song').textContent = song || shown?.name || 'Radiolet';
  $('station').textContent = song ? shown.name : '';
  $('status').textContent = { stopped: 'Durdu', connecting: 'Bağlanıyor', playing: 'Çalıyor', lost: 'Bağlantı yok, yeniden deneniyor' }[status];
  const on = status !== 'stopped';
  $('toggle').textContent = on ? '⏹' : '▶';
  $('toggle').setAttribute('aria-label', on ? 'Durdur' : 'Çal');
  $('look').disabled = !song;
  $('like').disabled = !song;
  const liked = read('favorites', []).some((f) => f.song === song);
  $('like').textContent = liked ? '★' : '☆';
  $('like').setAttribute('aria-pressed', liked);
  document.title = song ? `${song} · Radiolet` : 'Radiolet';
  for (const button of $('list').querySelectorAll('.main')) {
    button.setAttribute('aria-pressed', button.dataset.url === station?.url);
  }
}

// --- song: history, cover, notification ---

const now = () => new Date().toLocaleString('sv').slice(0, 16); // "2026-12-25 15:04"

async function facts(song) {
  const url = `https://itunes.apple.com/search?media=music&entity=song&limit=1&term=${encodeURIComponent(searchWords(song))}`;
  const [found] = (await (await fetch(url, { signal: AbortSignal.timeout(4000) })).json()).results;
  if (!found) return {};
  const year = found.releaseDate?.slice(0, 4);
  return {
    cover: found.artworkUrl100?.replace('100x100', '300x300'),
    facts: [found.primaryGenreName, year].filter(Boolean).join(' · '),
  };
}

async function newSong({ station, song, cover }) {
  if (settings.keep) write('history', addHeard(read('history', []), { when: now(), station: station.name, song }));
  renderSongs();
  const more = settings.cover ? await facts(song).catch(() => ({})) : {};
  if (more.cover) player.setCover(song, more.cover);
  if (more.facts && settings.keep) {
    const all = read('history', []);
    const last = all.findLast((h) => h.song === song);
    if (last) last.facts = more.facts;
    write('history', all);
    renderSongs();
  }
  if (player.state.song !== song || !settings.notify || globalThis.Notification?.permission !== 'granted') return;
  const worker = await navigator.serviceWorker.ready;
  await worker.showNotification(song, {
    body: station.name,
    icon: cover || more.cover || 'icon.svg',
    tag: 'song',
    silent: true,
    data: { song, station: station.name, search: searchUrl(song) },
    actions: [
      { action: 'search', title: 'Ara' },
      { action: 'like', title: 'Favorilere ekle' },
    ],
  });
}

const searchUrl = (song) => SERVICES[settings.service][1] + encodeURIComponent(searchWords(song));
const look = (song) => window.open(searchUrl(song), '_blank', 'noopener');

function like(station, song) {
  write('favorites', toggled(read('favorites', []), { when: now(), station, song }));
  renderSongs();
  render(player.state);
}

async function logo({ url }) {
  if (url in logos) return;
  try {
    const found = await (await fetch(`${API}byurl?url=${encodeURIComponent(url)}`)).json();
    logos[url] = found.map((s) => s.favicon).find((f) => f?.startsWith('https://')) ?? '';
    write('logos', logos);
    render(player.state);
  } catch {
    // Without a logo the app's own icon stays.
  }
}

// --- station list ---

function renderStations() {
  const editing = $('edit').getAttribute('aria-pressed') === 'true';
  const all = stations();
  $('list').replaceChildren(
    ...all.map((s, i) => {
      const extra = editing
        ? [
            small('Yukarı taşı', '↑', () => setList(core.up(text, s)), i === 0),
            small('Aşağı taşı', '↓', () => setList(core.down(text, s)), i === all.length - 1),
            small('Düzenle', '✎', () => openForm(s)),
            small('Sil', '🗑', () => confirm(`"${s.name}" silinsin mi?`) && setList(core.remove(text, s))),
          ]
        : [];
      const item = row(s.name, '', () => play(s), ...extra);
      item.firstChild.dataset.url = s.url;
      return item;
    }),
  );
  if (!all.length) $('list').append(element('li', {}, 'İstasyon yok. "Ara" sayfasından ekle.'));
  render(player.state);
}

function openForm(station) {
  $('name').value = station?.name ?? '';
  $('url').value = station?.url ?? '';
  $('form-error').textContent = '';
  $('save').onclick = (event) => {
    const name = $('name').value;
    const url = $('url').value;
    if (!$('name').checkValidity() || !$('url').checkValidity()) return;
    const changed = station ? core.replace(text, station, name, url) : core.add(text, name, url);
    if (setList(changed)) return;
    event.preventDefault();
    $('form-error').textContent = 'Kaydedilemedi: ad boş, adres geçersiz ya da listede zaten var.';
  };
  $('form').showModal();
}

// --- search ---

let searching = new AbortController();

async function search() {
  searching.abort();
  searching = new AbortController();
  const { signal } = searching;
  const query = $('query').value.trim();
  const country = new Intl.Locale(navigator.language).maximize().region ?? '';
  const filter = query ? `&name=${encodeURIComponent(query)}` : `&countrycode=${encodeURIComponent(country)}`;
  $('search-status').textContent = 'Aranıyor...';
  try {
    const answer = await fetch(`${API}search?hidebroken=true&order=clickcount&reverse=true&limit=40${filter}`, { signal });
    const found = (await answer.json()).filter((f) => f.name?.trim() && /^https?:\/\//.test(f.url_resolved));
    $('search-status').textContent = found.length ? (query ? 'Sonuçlar' : `Popüler: ${country}`) : 'Sonuç yok.';
    $('results').replaceChildren(
      ...found.map((f) => {
        const station = { name: f.name.trim(), url: f.url_resolved };
        const detail = [f.countrycode, f.tags?.split(',').slice(0, 5).join(', '), f.bitrate && `${f.bitrate} kbps`];
        const add = small('Listeye ekle', '+', () => {
          add.textContent = setList(core.add(text, station.name, station.url)) ? '✓' : '=';
        });
        return row(station.name, detail.filter(Boolean).join(' · '), () => play(station), add);
      }),
    );
  } catch {
    if (!signal.aborted) $('search-status').textContent = 'Yanıt yok. Enter ile yeniden dene.';
  }
}

// --- history and favorites ---

function songRows(all, ...extra) {
  if (!all.length) return [element('li', {}, 'Henüz bir şey yok.')];
  return all.toReversed().map((h) =>
    row(h.song, [h.when, h.station, h.facts].filter(Boolean).join(' · '), () => look(h.song), ...extra.map((f) => f(h))),
  );
}

function renderSongs() {
  const liked = read('favorites', []);
  const is = (song) => liked.some((f) => f.song === song);
  $('heard').replaceChildren(
    ...songRows(read('history', []), (h) => small('Favori', is(h.song) ? '★' : '☆', () => like(h.station, h.song))),
  );
  $('liked').replaceChildren(...songRows(liked, (h) => small('Favorilerden çıkar', '★', () => like(h.station, h.song))));
}

// --- stations.txt ---

async function importList(file) {
  if (!file) return;
  let content;
  try {
    if (file.size > 1_000_000) throw new Error('çok büyük');
    content = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
  } catch {
    return alert('Dosya okunamadı: UTF-8 bir stations.txt olmalı.');
  }
  const found = core.parse(content);
  if (!found.length) return alert('Dosyada istasyon bulunamadı.');
  if (confirm(`${found.length} istasyon. Tamam: listenin yerine geçsin. İptal: eksik olanlar sona eklensin.`)) {
    setList(content);
  } else {
    setList(found.reduce((all, s) => core.add(all, s.name, s.url) ?? all, text));
  }
}

function exportList() {
  const link = element('a', { href: URL.createObjectURL(new Blob([text], { type: 'text/plain' })), download: 'stations.txt' });
  link.click();
  URL.revokeObjectURL(link.href);
}

// --- wiring ---

function applySettings() {
  document.documentElement.dataset.theme = settings.theme;
  write('settings', settings);
}

SERVICES.forEach(([name], i) => $('service').append(element('option', { value: i }, name)));
for (const key of ['theme', 'service']) {
  $(key).value = settings[key];
  $(key).onchange = () => {
    settings[key] = key === 'service' ? Number($(key).value) : $(key).value;
    applySettings();
  };
}
for (const key of ['cover', 'keep', 'notify']) {
  $(key).checked = settings[key];
  $(key).onchange = async () => {
    settings[key] = $(key).checked;
    if (key === 'notify' && settings.notify) {
      settings.notify = (await globalThis.Notification?.requestPermission()) === 'granted';
      $(key).checked = settings.notify;
    }
    // Turning the history off deletes it, as on Windows.
    if (key === 'keep' && !settings.keep) localStorage.removeItem('radiolet.history');
    applySettings();
    renderSongs();
  };
}

for (const button of document.querySelectorAll('nav button')) {
  button.onclick = () => {
    for (const other of document.querySelectorAll('nav button')) other.removeAttribute('aria-current');
    button.setAttribute('aria-current', 'page');
    for (const page of document.querySelectorAll('main > section')) page.hidden = page.id !== button.dataset.page;
    if (button.dataset.page === 'search') {
      $('query').focus();
      if (!$('results').children.length) search();
    }
  };
}

let typing = 0;
$('query').oninput = () => {
  clearTimeout(typing);
  typing = setTimeout(search, 400);
};
$('query').onkeydown = (event) => event.key === 'Enter' && search();

$('toggle').onclick = toggle;
$('previous').onclick = () => step(-1);
$('next').onclick = () => step(1);
$('volume').oninput = () => setVolume(Number($('volume').value));
$('look').onclick = () => look(player.state.song);
$('like').onclick = () => like(player.state.station.name, player.state.song);
$('full').onclick = () => {
  if (document.fullscreenElement) return document.exitFullscreen();
  document.documentElement.requestFullscreen?.();
};
$('full').hidden = !document.documentElement.requestFullscreen;
$('edit').onclick = () => {
  $('edit').setAttribute('aria-pressed', $('edit').getAttribute('aria-pressed') !== 'true');
  renderStations();
};
$('new').onclick = () => openForm();
$('clear').onclick = () => {
  if (!confirm('Dinleme geçmişi silinsin mi?')) return;
  localStorage.removeItem('radiolet.history');
  renderSongs();
};
$('import').onclick = () => $('file').click();
$('file').onchange = async () => {
  await importList($('file').files[0]);
  $('file').value = '';
};
$('export').onclick = exportList;

document.addEventListener('keydown', (event) => {
  if (event.target !== document.body || event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.key === ' ') toggle();
  else if (event.key === 'm') audio.muted = !audio.muted;
  else return;
  event.preventDefault();
});

// Another tab of the app changed the list.
addEventListener('storage', (event) => {
  if (event.key !== 'radiolet.list') return;
  text = read('list', text);
  renderStations();
});

navigator.serviceWorker?.register('sw.js');
navigator.serviceWorker?.addEventListener('message', ({ data }) => like(data.station, data.song));
navigator.storage?.persist?.();

applySettings();
setVolume(saved.volumes[saved.last] ?? saved.volume, false);
renderStations();
renderSongs();
