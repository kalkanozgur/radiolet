// Keeps the app's own files for opening without a network, and answers notification buttons.
// Streams and other sites are never touched.
const CACHE = 'radiolet';
const SHELL = ['./', 'style.css', 'app.js', 'spotify.js', 'spotify-ui.js', 'spotify-callback.js', 'google.js', 'google-callback.js', 'account.js', 'sync.js', 'i18n.js', 'ui.js', 'player.js', 'logic.js', 'lists.js', 'loudness.js', 'net.js', 'suggest.js', 'card.js', 'core.js', 'core.wasm', 'icon.svg', 'manifest.webmanifest', 'tv.html', 'feedback.html', 'feedback.js', 'privacy.html'];

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(SHELL)));
});

// The network first, so a new version is never held back.
self.addEventListener('fetch', (event) => {
  const { request } = event;
  if (request.method !== 'GET' || !request.url.startsWith(self.registration.scope)) return;
  if (/\/((spotify|google)-callback\.html|(tv|radiolet)\.apk)$/.test(new URL(request.url).pathname)) return;
  event.respondWith(
    // Past the HTTP cache, or old and new files get mixed.
    fetch(request, { cache: 'no-cache' })
      .then((response) => {
        if (response.ok) {
          const copy = response.clone();
          event.waitUntil(caches.open(CACHE).then((cache) => cache.put(request, copy)));
        }
        return response;
      })
      .catch(async () => (await caches.match(request, { ignoreSearch: true })) ?? Response.error()),
  );
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const { data } = event.notification;
  if (event.action === 'search') return event.waitUntil(clients.openWindow(data.search));
  event.waitUntil(
    clients.matchAll({ type: 'window', includeUncontrolled: true }).then((open) => {
      if (event.action === 'like') return open[0]?.postMessage(data);
      return open[0]?.focus() ?? clients.openWindow('./');
    }),
  );
});
