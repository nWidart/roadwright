// The build supplies VERSION and FILES. Keep a complete release together,
// including the WASM and the chunks that only load after choosing a town.
const prefix = 'roadwright:' + self.registration.scope + ':';
const release = prefix + VERSION;
const home = new URL('./', self.location);
const index = new URL('index.html', home).href;
const urls = new Set(FILES.map(file => new URL(file, home).href));

self.addEventListener('install', event => {
  event.waitUntil(caches.open(release).then(cache =>
    cache.addAll([...urls].map(url => new Request(url, { cache: 'reload' })))));
});

// Let the previous worker serve any open games until their tabs close.
self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    for (const key of await caches.keys()) {
      if (key.startsWith(prefix) && key !== release) await caches.delete(key);
    }
    await self.clients.claim();
  })());
});

self.addEventListener('fetch', event => {
  const request = event.request;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  // Map seeds, scenarios and save links all use the same page.
  if (request.mode === 'navigate') url.search = '';
  const key = url.href === home.href ? index : url.href;
  if (!urls.has(key)) return;
  event.respondWith(caches.open(release).then(async cache => await cache.match(key) || fetch(request)));
});
