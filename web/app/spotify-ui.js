import { t } from './i18n.js';
import { element as el } from './ui.js';
import { authorization, exchange, spotify } from './spotify.js';

const redirect = new URL('spotify-callback.html', location.href).href;

async function connect(clientId, signal) {
  const popup = window.open('about:blank', '_blank', 'popup,width=520,height=720');
  if (!popup) throw new Error('popup');
  let channel;
  let timer;
  try {
    popup.opener = null;
    const auth = await authorization(clientId, redirect);
    signal.throwIfAborted();
    channel = new BroadcastChannel('radiolet-' + auth.state);
    const reply = await new Promise((resolve, reject) => {
      channel.onmessage = (event) => resolve(event.data);
      signal.addEventListener('abort', () => reject(signal.reason), { once: true });
      timer = setTimeout(() => reject(new Error('denied')), 300000);
      popup.location.replace(auth.url);
    });
    return spotify(await exchange(auth, reply, signal), signal);
  } finally {
    clearTimeout(timer);
    channel?.close();
    popup.close();
  }
}

function failure(error) {
  if (error.wait) return t('{} saniye bekle.', error.wait);
  switch (error.message) {
    case 'client': return t('32 karakterli Client ID gir.');
    case 'origin': return t('HTTPS veya 127.0.0.1 kullan.');
    case 'popup': return t('Açılır pencereye izin ver.');
    case '401':
    case 'denied': return t('Spotify izni alınamadı. Yeniden bağlan.');
    case '403': return t('Dashboard’da hesap erişimini kontrol et.');
    default: return t('Spotify bağlantısı başarısız.');
  }
}

export function exportFavorites(dialog, favorites, clientId, saveId) {
  const songs = [...new Set(favorites.map((f) => f.song?.trim()).filter(Boolean))];
  const controller = new AbortController();
  const { signal } = controller;
  const client = el('input', { value: clientId, autocomplete: 'off', spellcheck: false });
  const name = el('input', { value: t('Radiolet Favorilerim'), maxLength: 100 });
  const status = el('p', { role: 'status' });
  const link = el('a', { target: '_blank', rel: 'noreferrer', hidden: true }, t('Spotify’da aç'));
  const rows = songs.map((song) => el('label', {}, song));
  const close = el('button', { onclick: () => dialog.close() }, t('Kapat'));
  const action = el('button', { disabled: !songs.length }, t('Bağlan ve eşleştir'));
  const setup = el('div', {}, el('label', {}, 'Spotify Client ID', client),
    el('p', {}, 'Redirect URI', el('code', {}, redirect)),
    el('p', {}, t('Bağlanınca favori şarkı adları arama için Spotify’a gönderilir.')));
  dialog.replaceChildren(el('h2', { id: 'playlist-title' }, t('Spotify’a aktar')), setup,
    el('label', {}, t('Liste adı'), name), el('div', { className: 'matches' }, ...rows),
    status, link, el('div', { className: 'actions' }, close, action));
  dialog.oncancel = (event) => { if (close.disabled) event.preventDefault(); };
  dialog.onclose = () => {
    // A list being written is finished even if the browser forces the dialog shut.
    if (!close.disabled) controller.abort();
    dialog.replaceChildren();
    dialog.oncancel = dialog.onclose = null;
  };
  dialog.showModal();
  status.textContent = songs.length ? t('Favori sayısı: {}', songs.length) : t('Henüz favori yok.');

  let api;
  const choices = [];
  const selection = () => [...new Set(choices.map((choice) => choice.value).filter(Boolean))];
  function review() {
    const count = selection().length;
    status.textContent = t('Seçilen benzersiz şarkı: {}', count);
    action.disabled = !count || !name.value.trim();
  }

  action.onclick = pair;

  async function pair() {
    action.disabled = true;
    client.disabled = true;
    status.textContent = t('Spotify bekleniyor…');
    try {
      api ??= await connect(client.value.trim(), signal);
      saveId(client.value.trim());
      setup.hidden = true;
      while (choices.length < songs.length) {
        const i = choices.length;
        status.textContent = t('Aranıyor: {}', (i + 1) + '/' + songs.length);
        const { tracks, selected } = await api.search(songs[i]);
        const choice = el('select', {}, new Option(tracks.length ? t('Atla') : t('Bulunamadı'), ''));
        for (const track of tracks) {
          const artists = track.artists.map((a) => a.name).join(', ');
          choice.add(new Option([artists, track.name, track.album?.name].filter(Boolean).join(' · '), track.uri));
        }
        choice.value = selected;
        choices.push(choice);
        rows[i].append(choice);
      }
      for (const choice of choices) choice.onchange = review;
      name.oninput = review;
      action.textContent = t('Özel liste oluştur');
      action.onclick = create;
      review();
    } catch (error) {
      if (signal.aborted) return;
      if (error.message === '401') api = null;
      status.textContent = failure(error);
      setup.hidden = !!api;
      client.disabled = false;
      action.textContent = api ? t('Devam et') : t('Bağlan ve eşleştir');
      if (!error.wait) action.disabled = false;
      else setTimeout(() => { action.disabled = false; }, error.wait * 1000);
    }
  }

  async function create() {
    const uris = selection();
    action.hidden = close.disabled = name.disabled = true;
    dialog.setAttribute('aria-busy', 'true');
    for (const choice of choices) choice.disabled = true;
    let added = -1;
    status.textContent = t('Liste oluşturuluyor…');
    try {
      await api.create(name.value, uris, (id, count) => {
        link.href = 'https://open.spotify.com/playlist/' + id;
        link.hidden = false;
        added = count;
        status.textContent = t('Eklenen: {}', count + '/' + uris.length);
      });
    } catch (error) {
      status.textContent = failure(error);
      // Spotify answered no to the list itself, so nothing was made and it can be tried again.
      if (added < 0 && /^\d+$/.test(error.message) && error.message < 500) {
        action.hidden = name.disabled = false;
        for (const choice of choices) choice.disabled = false;
        if (error.message === '401') {
          api = null;
          setup.hidden = client.disabled = false;
          action.textContent = t('Bağlan ve eşleştir');
          action.onclick = pair;
        }
        if (error.wait) {
          action.disabled = true;
          setTimeout(review, error.wait * 1000);
        }
      } else status.textContent += ' ' + t('Doğrulanan: {}. Tekrar denemeden Spotify’ı kontrol et.', Math.max(0, added));
    } finally {
      dialog.removeAttribute('aria-busy');
      close.disabled = false;
      close.focus();
    }
  }
}
