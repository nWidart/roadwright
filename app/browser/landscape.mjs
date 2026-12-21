// Run directly with Node. Keep these checks separate from the bundled game.
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import { createServer } from 'vite';
import { launchOptions, port } from './browser.mjs';

const server = await createServer({
  root: fileURLToPath(new URL('../', import.meta.url)),
  configFile: false,
  envDir: false,
  optimizeDeps: { entries: ['browser/landscape-session.mjs'] },
  server: {
    host: '127.0.0.1', port, strictPort: true, hmr: false,
    fs: { allow: [fileURLToPath(new URL('../../', import.meta.url))] },
  },
});
let browser;
try {
  await server.listen();
  browser = await chromium.launch(launchOptions);
  const origin = 'http://127.0.0.1:' + port;
  const page = await browser.newPage({ serviceWorkers: 'block', reducedMotion: 'reduce' });
  page.setDefaultTimeout(10000);
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  // Keep the game DOM and session modules. No renderer or wall-clock steps.
  await page.route('**/*', route => {
    const url = new URL(route.request().url());
    if (url.origin !== origin) return route.abort();
    if (url.pathname === '/src/start.ts') return route.fulfill({ contentType: 'text/javascript', body: '' });
    return route.continue();
  });
  await page.addInitScript(() => localStorage.setItem('roadwright-muted', '1'));

  async function check(query, generated, scenario = '', free = false, name = '') {
    if (query) await page.goto(origin + '/?' + query);
    const result = await page.evaluate(async () => {
      const { inspect } = await import('/browser/landscape-session.mjs');
      return inspect();
    });
    assert.deepEqual(result, { generated, scenario, free, name }, query || name);
    console.log(JSON.stringify({ query, ...result }));
  }

  await check('map=hamlet', false);
  for (const id of ['river', 'freight', 'peak']) await check('scenario=' + id, false, id);
  await check('seed=3733755443', true);
  const file = await page.evaluate(() => window.fixture);
  await check('seed=0&new', true, '', false, 'Map 0');
  const original = () => page.evaluate(async () => {
    const { slots } = await import('/src/towns/keep.ts');
    const { unpack } = await import('/src/towns/storage.ts');
    const slot = (await slots()).find(row => row.name === 'Map 0');
    const town = await unpack(slot);
    return { key: slot.key, map: town.map, game: Array.from(town.game) };
  });
  const protectedTown = await original();
  await check('sandbox&seed=0', false, '', true);
  await check('play', true, '', false, 'Map 0');

  const menu = async () => page.evaluate(() => document.querySelector('#towns').click());
  async function navigate(selector) {
    await Promise.all([page.waitForEvent('domcontentloaded'), page.locator(selector).click()]);
  }
  for (const free of [false, true]) {
    await menu();
    await page.locator('#town-practice').click();
    await page.locator('#practice-free').setChecked(free);
    const name = free ? 'Free practice' : 'Paid practice';
    await page.locator('#town-name').fill(name);
    await navigate('#town-save');
    await check('', false, '', free, name);
    await menu();
    await navigate('[aria-label="Open Map 0"]');
    await check('', true, '', false, 'Map 0');
  }
  await menu();
  await page.locator('#town-file').setInputFiles({
    name: 'opening.json', mimeType: 'application/json', buffer: Buffer.from(file),
  });
  await page.locator('#town-confirm').click();
  await navigate('[aria-label="Open Opening"]');
  await check('', true, '', false, 'Opening');
  await page.evaluate(async value => {
    const { readFile } = await import('/src/towns/file.ts');
    const { addTown } = await import('/src/towns/keep.ts');
    await addTown(readFile(value).town, 'Restored', false, 'restore');
  }, file);
  await menu();
  await navigate('[aria-label="Open Restored"]');
  await check('', true, '', false, 'Restored');
  assert.deepEqual(await original(), protectedTown);
  assert.deepEqual(errors, []);
} finally {
  await browser?.close();
  await server.close();
}
