// Keeps the app's own files for opening without a network, and answers notification buttons.
// Streams and other sites are never touched.
const CACHE = 'radiolet';
const SHELL = ['./', 'style.css', 'app.js', 'ui.js', 'player.js', 'logic.js', 'net.js', 'suggest.js', 'core.js', 'core.wasm', 'icon.svg', 'manifest.webmanifest'];

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(SHELL)));
});

// The network first, so a new version is never held back.
self.addEventListener('fetch', (event) => {
  const { request } = event;
  if (request.method !== 'GET' || !request.url.startsWith(self.registration.scope)) return;
  event.respondWith(
    fetch(request)
      .then((response) => {
        if (response.ok) {
          const copy = response.clone();
          event.waitUntil(caches.open(CACHE).then((cache) => cache.put(request, copy)));
        }
        return response;
      })
      .catch(async () => (await caches.match(request)) ?? Response.error()),
  );
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const { data } = event.notification;
  if (event.action === 'search') return event.waitUntil(clients.openWindow(data.search));
  event.waitUntil(
    clients.matchAll({ type: 'window' }).then((open) => {
      if (event.action === 'like') return open[0]?.postMessage(data);
      return open[0]?.focus() ?? clients.openWindow('./');
    }),
  );
});
