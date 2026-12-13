import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const worker = readFileSync(new URL('../service-worker.js', import.meta.url), 'utf8');
const scope = 'https://example.org/roadwright/';
const prefix = 'roadwright:' + scope + ':';

function release(download, build = 'new', redirected = false) {
  const events = {};
  const actions = [];
  const files = new Map([
    [prefix + 'old', new Map([[scope + 'assets/old.js', 'open game']])],
    ['other-app', new Map()],
  ]);
  const caches = {
    has: async key => files.has(key),
    keys: async () => [...files.keys()],
    delete: async key => files.delete(key),
    open: async key => {
      if (!files.has(key)) files.set(key, new Map());
      const cache = files.get(key);
      return {
        addAll: async requests => {
          await download();
          for (const request of requests) cache.set(request.url, {
            redirected,
            text: async () => `<span id="build-id">${build}</span>`,
          });
        },
        match: async url => cache.get(url),
      };
    },
  };
  const self = {
    location: new URL('sw.js', scope),
    registration: { scope },
    addEventListener(name, fn) { events[name] = fn; },
    skipWaiting: async () => actions.push('switch'),
    clients: { claim: async () => actions.push('claim') },
  };
  runInNewContext(worker, { self, caches, URL, Request, VERSION: 'new', FILES: ['index.html', 'assets/new.js'] });
  function fire(name, request) {
    let result;
    const capture = promise => { result = promise; };
    events[name]({ request, waitUntil: capture, respondWith: capture });
    return result;
  }
  return { actions, fire, files };
}

test('a complete update takes over with a town still open and keeps its lazy files available', async () => {
  const { actions, fire, files } = release(async () => {});
  await fire('install');
  assert.deepEqual(actions, ['switch']);
  await fire('activate');
  assert.deepEqual(actions, ['switch', 'claim']);
  const page = await fire('fetch', { method: 'GET', mode: 'navigate', url: scope + '?play' });
  assert.match(await page.text(), />new</);
  assert.equal(await fire('fetch', { method: 'GET', url: scope + 'assets/old.js' }), 'open game');
  assert.ok(files.has('other-app'));
});

test('a failed download leaves the working release in charge', async () => {
  const { actions, fire, files } = release(async () => { throw Error('offline'); });
  await assert.rejects(fire('install'), /offline/);
  assert.deepEqual(actions, []);
  assert.ok(!files.has(prefix + 'new'));
  assert.ok(files.has(prefix + 'old'));
});

test('an old menu served alongside new assets cannot replace the installed game', async () => {
  const { actions, fire, files } = release(async () => {}, 'old');
  await assert.rejects(fire('install'), /build/);
  assert.deepEqual(actions, []);
  assert.ok(files.has(prefix + 'old'));
});

test('seeded navigation uses the directory page without following the Pages index.html redirect', async () => {
  const { fire, files } = release(async () => {});
  await fire('install');
  const cache = files.get(prefix + 'new');
  assert.ok(cache.has(scope));
  assert.ok(!cache.has(scope + 'index.html'));
  for (const path of ['?seed=4013786941&new', 'index.html?play', '?play']) {
    assert.equal(await fire('fetch', { method: 'GET', mode: 'navigate', url: scope + path }), cache.get(scope));
  }
});

test('a redirect at the directory itself cannot replace the last usable build', async () => {
  const { fire, actions } = release(async () => {}, 'new', true);
  await assert.rejects(fire('install'), /build/);
  assert.deepEqual(actions, []);
});
