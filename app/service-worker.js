// The build supplies VERSION and FILES. Keep a complete release together,
// including the WASM and the chunks that only load after choosing a town.
const prefix = 'roadwright:' + self.registration.scope + ':';
const release = prefix + VERSION;
const build = VERSION.slice(0, 8);
const home = new URL('./', self.location).href;
const index = new URL('index.html', home).href;
// Cloudflare redirects index.html to the directory. Browsers reject a
// redirected response when a service worker uses it for navigation.
const urls = new Set(FILES.map(file => new URL(file.replace(/(^|\/)index\.html$/, '$1'), home).href));

self.addEventListener('install', event => {
  event.waitUntil((async () => {
    const existed = await caches.has(release);
    const cache = await caches.open(release);
    try {
      await cache.addAll([...urls].map(url => new Request(url, { cache: 'reload' })));
      // During a deploy the unversioned page might still name older chunks.
      const page = await cache.match(home);
      if (!page || page.redirected || !(await page.text()).includes(`id="build-id">${build}</span>`)) {
        throw new Error('The menu belongs to another build');
      }
    } catch (error) {
      if (!existed) await caches.delete(release);
      throw error;
    }
    // A Home Screen app can stay open between launches. Switch only after
    // the whole update is offline, without navigating an open town.
    await self.skipWaiting();
  })());
});

self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    await self.clients.claim();
    // A running game may still need a chunk from the previous release.
    const older = (await caches.keys()).filter(key => key.startsWith(prefix) && key !== release);
    for (const key of older.slice(0, -1)) await caches.delete(key);
  })());
});

self.addEventListener('message', event => {
  if (event.data === 'build') event.source?.postMessage({ build });
});

async function previousAsset(url) {
  for (const key of await caches.keys()) {
    if (!key.startsWith(prefix) || key === release) continue;
    const asset = await (await caches.open(key)).match(url);
    if (asset) return asset;
  }
}

self.addEventListener('fetch', event => {
  const request = event.request;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  // Map seeds, scenarios and save links all use the same page.
  if (request.mode === 'navigate') url.search = '';
  const key = url.href === index ? home : url.href;
  if (urls.has(key)) {
    event.respondWith(caches.open(release).then(async cache => await cache.match(key) || fetch(request)));
  } else if (key.startsWith(home + 'assets/')) {
    event.respondWith(previousAsset(key).then(asset => asset || fetch(request)));
  }
});
