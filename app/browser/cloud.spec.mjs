import { createHash } from 'node:crypto';
import { saves } from './saves.mjs';
import { Sim, hamletSave } from '../test/hamlet.mjs';
import { test, expect } from '@playwright/test';

async function seedPlayer(page) {
  await page.addInitScript(legacy => {
    if (!localStorage.getItem('seeded')) {
      localStorage.setItem('roadwright.town', legacy);
      localStorage.setItem('seeded', '1');
    }
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('sb-roadwright-test-auth-token', JSON.stringify({
      access_token: 'test', refresh_token: 'test', expires_at: Math.floor(Date.now()/1000) + 3600,
      user: { id: 'player', email: 'player@example.com' },
    }));
  }, hamletSave('west'));
}

test('cloud backup and restore preserve the original town', async ({ page }) => {
  test.skip(process.env.VITE_SUPABASE_URL !== 'https://roadwright-test.supabase.co', 'Needs the test cloud build');
  await seedPlayer(page);
  const rows = [];
  let town;
  await page.route('https://roadwright-test.supabase.co/**', async route => {
    const request = route.request();
    if (request.url().endsWith('/rpc/town_backups')) return route.fulfill({ json: rows });
    if (request.method() === 'POST') {
      // Supabase sends the town in a field with no name, which Bun leaves out.
      const form = await new Response(request.postDataBuffer().toString().replace('name=""', 'name="town"'), {
        headers: { 'content-type': request.headers()['content-type'] },
      }).formData();
      town = await form.get('town').text();
      rows.unshift({ path: request.url().split('/towns/')[1], saved_at: new Date().toISOString(),
        details: JSON.parse(form.get('metadata')) });
      return route.fulfill({ json: { Key: rows[0].path } });
    }
    return route.fulfill({ body: town, contentType: 'application/json' });
  });
  await page.goto('/?map=hamlet&new');
  await expect.poll(() => rows.length).toBe(1);
  expect(rows[0].details.title).toBe('The first hamlet');
  await page.locator('#towns').click();
  await page.locator('#return-menu').click();
  await page.locator('#load-game').click();
  const list = page.locator('#town-list');
  await expect(list.getByText('Local + cloud')).toHaveCount(1);
  await expect(list.getByText('Local only')).toHaveCount(1);
  const old = list.locator('li').filter({ hasText: 'Local only' });
  await old.getByRole('button', { name: /^Upload / }).click();
  await expect(list.getByText('Local + cloud')).toHaveCount(2);
  await expect(page.getByRole('button', { name: 'Upload save' })).toBeVisible();
  await page.locator('#town-file').setInputFiles({
    name: 'Harbour.json', mimeType: 'application/json', buffer: Buffer.from(town),
  });
  await page.locator('#town-name').fill('Harbour');
  await page.locator('#town-confirm').click();
  await expect(list.getByText('Local + cloud')).toHaveCount(3);
  await expect.poll(() => rows.some(row => row.details.title === 'Harbour')).toBe(true);
  if (process.env.CLOUD_SHOT) await page.screenshot({path: process.env.CLOUD_SHOT + '.library.png'});
  await page.setViewportSize({ width: 390, height: 800 });
  expect(await page.locator('#library').evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true);
  if (process.env.CLOUD_SHOT) await page.screenshot({path: process.env.CLOUD_SHOT});
  await expect(page.locator('#backup-history summary')).toContainText('Earlier versions');
  const count = rows.length;
  await page.getByRole('button', { name: 'Restore Harbour' }).click();
  await page.locator('#town-confirm').click();
  await expect(list.locator('li')).toHaveCount(4);
  await expect(list.getByText('Local only')).toHaveCount(1);
  expect(rows).toHaveLength(count);
  await page.getByRole('button', { name: 'Stop backup Harbour', exact: true }).click();
  await expect(list.getByText('Local only')).toHaveCount(2);
  await page.reload();
  await page.locator('#load-game').click();
  await expect(list.getByText('Local only')).toHaveCount(2);
});

test('guests can start Google sign-in with PKCE and return to the same menu', async ({ page }) => {
  test.skip(process.env.VITE_SUPABASE_URL !== 'https://roadwright-test.supabase.co', 'Needs the test cloud build');
  let challenge;
  await page.route('https://roadwright-test.supabase.co/**', async route => {
    const request = route.request();
    const url = new URL(request.url());
    if (url.pathname === '/auth/v1/authorize') {
      challenge = url.searchParams.get('code_challenge');
      return route.fulfill({ status: 302, headers: { location: menu + '?code=test-code' } });
    }
    if (url.pathname === '/auth/v1/token') {
      expect(url.searchParams.get('grant_type')).toBe('pkce');
      const { auth_code, code_verifier } = request.postDataJSON();
      expect(auth_code).toBe('test-code');
      expect(createHash('sha256').update(code_verifier).digest('base64url')).toBe(challenge);
      return route.fulfill({ json: {
        access_token: 'test', refresh_token: 'test', expires_in: 3600, token_type: 'bearer',
        user: { id: 'player', email: 'player@example.com' },
      } });
    }
    return route.fulfill({ json: [] });
  });
  await page.goto('/');
  const menu = page.url();
  const main = page.locator('#main-menu');
  const google = main.getByRole('button', { name: 'Sign in with Google' });
  await expect(google).toBeInViewport({ ratio: 1 });
  if (process.env.CLOUD_SHOT) await page.screenshot({ path: process.env.CLOUD_SHOT + '.desktop.png' });
  await page.setViewportSize({ width: 320, height: 568 });
  await expect(google).toBeInViewport({ ratio: 1 });
  await page.locator('#load-game').click();
  await expect(page.locator('#cloud').getByText('Continue with Google')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Continue with Apple' })).toHaveCount(0);
  await page.locator('#town-close').click();
  if (process.env.CLOUD_SHOT) await page.screenshot({ path: process.env.CLOUD_SHOT + '.google.png' });
  const started = page.waitForRequest('https://roadwright-test.supabase.co/auth/v1/authorize?*');
  await google.click();
  const params = new URL((await started).url()).searchParams;
  expect(params.get('provider')).toBe('google');
  expect(params.get('redirect_to')).toBe(menu);
  expect(params.get('code_challenge_method')).toMatch(/^s256$/i);
  expect(params.get('code_challenge')).toBeTruthy();
  await expect(page.locator('#cloud')).toContainText('player@example.com');
  await expect(page.locator('#cloud')).toBeVisible();
  await expect(page).toHaveURL(menu);
  await page.locator('#town-close').click();
  await expect(google).toBeHidden();
  const saves = main.getByRole('button', { name: 'Cloud saves' });
  if (process.env.CLOUD_SHOT) await page.screenshot({ path: process.env.CLOUD_SHOT + '.signed-in.png' });
  await saves.click();
  await expect(page.locator('#cloud')).toBeInViewport();
  await page.getByRole('button', { name: 'Sign out' }).click();
  await page.locator('#town-close').click();
  await expect(google).toBeVisible();
});

test('offline new saves retry only for the original signed-in player', async ({ page }) => {
  test.skip(process.env.VITE_SUPABASE_URL !== 'https://roadwright-test.supabase.co', 'Needs the test cloud build');
  const uploads = [];
  await page.route('https://roadwright-test.supabase.co/**', route => {
    const url = new URL(route.request().url());
    if (url.pathname.includes('/object/towns/')) {
      uploads.push(url.pathname);
      return route.fulfill({ json: { Key: url.pathname } });
    }
    return route.fulfill({ json: [] });
  });
  await page.addInitScript(() => {
    const owner = sessionStorage.getItem('player') ?? 'first';
    Object.defineProperty(navigator, 'onLine', { value: !!sessionStorage.getItem('player') });
    localStorage.setItem('sb-roadwright-test-auth-token', JSON.stringify({
      access_token: 'test', refresh_token: 'test', expires_at: Math.floor(Date.now()/1000) + 3600,
      user: { id: owner, email: owner + '@example.com' },
    }));
  });
  await page.goto('/?map=hamlet&new');
  await page.locator('#towns').click();
  await page.locator('#town-copy').click();
  await page.locator('#town-name').fill('Offline copy');
  await page.locator('#town-save').click();
  await expect(page.locator('#town-list')).toContainText('Upload pending');
  await page.locator('#return-menu').click();
  await page.locator('#load-game').click();
  await expect(page.getByText('Upload pending')).toHaveCount(2);
  await page.evaluate(() => sessionStorage.setItem('player', 'second'));
  await page.reload();
  await page.locator('#load-game').click();
  await expect(page.locator('#cloud')).toContainText('second@example.com');
  await expect(page.locator('#backup-history')).toContainText('No cloud backups');
  expect(uploads).toEqual([]);
  await page.evaluate(() => sessionStorage.setItem('player', 'first'));
  await page.reload();
  await page.locator('#load-game').click();
  await expect(page.getByText('Local + cloud')).toHaveCount(2);
  expect(uploads).toHaveLength(2);
  expect(uploads.every(path => path.includes('/towns/first/'))).toBe(true);
});

test('restoring seed zero opens a separate generated town without replacing the active save', async ({ page }) => {
  test.skip(process.env.VITE_SUPABASE_URL !== 'https://roadwright-test.supabase.co', 'Needs the test cloud build');
  const sim = Sim.generated(0);
  sim.set_generated_play(true);
  const backup = JSON.stringify({ map: 0, name: 'Zero', people: sim.glance()[0], camera: null,
    game: Buffer.from(sim.save()).toString('base64') });
  sim.free();
  await seedPlayer(page);
  const unexpected = [];
  await page.route('https://roadwright-test.supabase.co/**', route => {
    const path = new URL(route.request().url()).pathname;
    if (path.endsWith('/rpc/town_backups')) return route.fulfill({ json: [{
      path: 'player/zero.json', saved_at: new Date().toISOString(), details: { title: 'Zero', id: 'zero' },
    }] });
    if (route.request().method() === 'GET' && path.endsWith('/towns/player/zero.json'))
      return route.fulfill({ body: backup, contentType: 'application/json' });
    unexpected.push(path);
    return route.abort();
  });
  await page.goto('/');
  await page.locator('#load-game').click();
  const restore = page.getByRole('button', { name: 'Restore Zero' });
  await expect(restore).toBeVisible();
  const storage = saves(page);
  const original = await storage.read();
  expect(original).toBeTruthy();
  await restore.click();
  await page.getByRole('button', { name: 'Restore copy' }).click();
  await page.getByRole('button', { name: 'Open Zero' }).click();
  await expect(page.locator('#map-link')).toHaveText('Map 0');
  await expect(page.locator('#mission-card')).toContainText('Draw a two-way street near farmland');
  expect(await storage.read()).toEqual(original);
  expect(unexpected).toEqual([]);
});
