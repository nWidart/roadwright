import { test, expect } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import { setTimeout as wait } from 'node:timers/promises';
import { preview } from 'vite';
import { hamletSave } from '../test/hamlet.mjs';
import { baseURL, port } from './browser.mjs';

const game = 'https://play.playroadwright.com/';

// Exercise the two release directories on separate origins, as in production.
test.describe.configure({ mode: 'default' });
let server, home;
test.beforeAll(async () => {
  server = await preview({
    configFile: false, appType: 'mpa', build: { outDir: 'dist-site' },
    preview: { host: 'localhost', port: port + 1 },
  });
  home = server.resolvedUrls.local[0];
});
test.afterAll(async () => { await server?.close(); });

const site = { tag: '@site' };

test('Rush hour tour from the region to the street and mobile previews', site, async ({ page }) => {
  const problems = [];
  page.on('pageerror', error => problems.push(error.message));
  page.on('requestfailed', request => problems.push(request.failure().errorText + ' ' + request.url()));
  page.on('response', response => {
    if (response.status() >= 400 || response.url().includes('.wasm')) problems.push(response.status() + ' ' + response.url());
  });
  const shot = async name => {
    if (!process.env.ROADWRIGHT_SHOTS) return;
    const dir = process.env.ROADWRIGHT_OUTPUT ?? test.info().outputDir;
    await mkdir(dir, { recursive: true });
    const options = { path: dir + '/' + name + '.png' };
    if (name === 'story') await page.locator('#story').screenshot(options);
    else await page.screenshot(options);
    if (process.env.ROADWRIGHT_VIDEO) await wait(1350);
  };
  const button = name => page.getByRole('button', { name, exact: true });
  const link = name => page.getByRole('link', { name, exact: true });
  await page.goto(home);
  await expect(button('Region')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(/a thousand ways home/i);
  await expect(link('Play now')).toHaveAttribute('href', game);
  await expect(button('Region')).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole('link', { name: 'Build in Sandbox' })).toHaveAttribute('href', game + '?sandbox');
  await expect(page.getByRole('group', { name: 'Map view' }).getByRole('button')).toHaveText(['Region', 'Junction', 'Street']);
  await expect(page.locator('#mobile')).toContainText(/beta open/i);
  for (const platform of ['ios', 'android']) {
    await expect(page.locator('#mobile a[href="./' + platform + '/"]')).toBeVisible();
  }
  await shot('region');
  for (const name of ['Junction', 'Street', 'Region']) {
    await button(name).click();
    await expect(button(name)).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('.scene')).toHaveAttribute('data-view', name);
    if (name !== 'Region') await shot(name.toLowerCase());
  }
  await button('Pause traffic').click();
  await expect(button('Resume traffic')).toBeVisible();
  const pixels = () => page.locator('#flow').evaluate(canvas => canvas.toDataURL());
  const paused = await pixels();
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
  expect(await pixels() === paused).toBe(true);
  await button('Resume traffic').click();
  await expect.poll(async () => await pixels() !== paused).toBe(true);
  await page.locator('#story').evaluate(section => section.scrollIntoView());
  await page.locator('#story img').evaluateAll(imgs => Promise.all(imgs.map(img => img.decode())));
  await shot('story');
  await page.locator('#mobile').scrollIntoViewIfNeeded();
  await page.locator('#mobile img').evaluateAll(imgs => Promise.all(imgs.map(img => img.decode())));
  await shot('mobile');
  await page.getByRole('link', { name: /view gallery/i }).click();
  await expect(page).toHaveURL(home + 'gallery/');
  const photo = page.locator('figure img:visible');
  const first = await photo.getAttribute('src');
  await button('Previous screenshot').click();
  await expect(photo).not.toHaveAttribute('src', first);
  await photo.evaluate(img => img.decode());
  await expect(button('Previous screenshot')).toBeInViewport({ ratio: 1 });
  await shot('gallery');
  await page.keyboard.press('ArrowRight');
  await expect(photo).toHaveAttribute('src', first);
  const checkFilter = async platform => {
    const path = platform.toLowerCase();
    await expect(page).toHaveURL(home + 'development/#' + path);
    await expect(page.locator('.switch [aria-current]')).toHaveText(platform);
    await expect(page.locator('article:visible').first()).toContainText(platform);
    await expect(page.locator('article:visible:not([data-platform="' + path + '"])')).toHaveCount(0);
    await expect(page.locator('article[hidden][data-platform="' + path + '"]')).toHaveCount(0);
  };
  for (const [platform, name, beta] of [
    ['iOS', 'Join the beta', 'https://testflight.apple.com/join/fzmTHhSr'],
    ['Android', 'Join the testers', 'https://groups.google.com/g/roadwright-testers'],
  ]) {
    const path = platform.toLowerCase();
    await page.getByRole('navigation').getByRole('link', { name: platform }).click();
    await expect(page).toHaveURL(home + path + '/');
    await expect(page.locator('h1')).toContainText(platform);
    await expect(link(name)).toHaveAttribute('href', beta);
    await expect(link('Play in browser')).toHaveAttribute('href', game);
    const screens = page.locator('main img');
    expect(await screens.count()).toBeGreaterThanOrEqual(2);
    for (const screen of await screens.all()) {
      await expect(screen).toBeVisible();
      await expect(screen).toHaveAttribute('src', new RegExp('/' + path + '-'));
      await screen.evaluate(img => img.decode());
    }
    await shot(path);
    await link(platform + ' updates').click();
    await checkFilter(platform);
  }
  await link('Web').click();
  await checkFilter('Web');
  await page.goBack();
  await checkFilter('Android');
  await link('All').click();
  await expect(page.locator('article[hidden]')).toHaveCount(0);
  await shot('development');
  await link('Web').click();
  await page.locator('article:visible h2 a').first().click();
  await expect(page.locator('.post-body')).toBeVisible();
  await page.locator('.post-body img').evaluateAll(imgs => Promise.all(imgs.map(img => img.decode())));
  await shot('article');
  await page.locator('.back').click();
  await checkFilter('Web');
  await link('Privacy').click();
  await expect(page.locator('h1')).toHaveText('Privacy policy');
  await shot('privacy');
  await link('Saves').click();
  await expect(link('Open old saves')).toHaveAttribute('href', '../previous/');
  await shot('saves');
  await link('Home').click();
  await expect(page).toHaveURL(home);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(button('Region')).toBeInViewport({ ratio: 1 });
  await shot('phone');
  expect(problems).toEqual([]);
});

test('phone layouts, reduced motion and keyboard controls', site, async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(home);
  await expect(page.getByRole('button', { name: 'Resume traffic' })).toBeVisible();
  const pixels = () => page.locator('#flow').evaluate(canvas => canvas.toDataURL());
  const still = await pixels();
  expect(await pixels() === still).toBe(true);
  await page.getByRole('button', { name: 'Street', exact: true }).press('Enter');
  await expect(page.locator('.scene')).toHaveAttribute('data-view', 'Street');
  expect(await pixels() === still).toBe(false);
  for (const path of ['', 'gallery/', 'ios/', 'android/', 'development/', 'privacy/', 'terms/', 'saves/', 'delete-account/']) {
    await page.goto(home + path);
    await expect(page.locator('a[href*="scenario"], a[href*="challenges"]')).toHaveCount(0);
    await expect(page.locator('body')).not.toContainText(/six commuters|challenge/i);
    for (const width of [320, 390, 768]) {
      await page.setViewportSize({ width, height: 844 });
      await page.evaluate(() => document.fonts.ready);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    }
  }
});

test('the game keeps its offline start page and cache', site, async ({ request }) => {
  expect(await (await request.get('/')).text()).toContain('id="main-menu"');
  expect(await (await request.get('/sw.js')).text()).not.toContain('previous/');
  expect((await request.get(home + 'challenges/')).status()).toBe(404);
});

test('site policies match the offline game and link to each other', site, async ({ page }) => {
  for (const [label, other] of [['Privacy', 'Terms'], ['Terms', 'Privacy']]) {
    const path = label.toLowerCase() + '/';
    await page.goto('/' + path);
    const policy = await page.locator('main h1, main h2, main p, main small').allTextContents();
    await page.goto(home);
    await page.locator('body > footer').getByText(label, { exact: true }).click();
    await expect(page).toHaveURL(home + path);
    await expect(page.locator('main h1, main h2, main p, main small')).toHaveText(policy);
    await page.locator('main').getByRole('link', { name: new RegExp(other, 'i') }).last().click();
    await expect(page).toHaveURL(home + other.toLowerCase() + '/');
  }
});

test('the privacy policy leads to account deletion', site, async ({ page }) => {
  await page.goto(home + 'privacy/');
  const link = page.getByRole('link', { name: 'how to delete your account' });
  await expect(link).toHaveAttribute('href', 'https://playroadwright.com/delete-account/');
  await page.goto(home + 'delete-account/');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Delete your account.');
  await expect(page.locator('a[href^="mailto:"]')).toBeVisible();
});

test('players can still open a town on the original origin', site, async ({ page }) => {
  await page.goto(home);
  await page.evaluate(async save => {
    localStorage.setItem('roadwright.town', save);
    // Returning players receive this script at the old root scope.
    await navigator.serviceWorker.register('./sw.js');
  }, hamletSave('west'));
  await expect.poll(() => page.evaluate(async () => !(await navigator.serviceWorker.getRegistration('/')))).toBe(true);
  await page.getByRole('link', { name: 'Move a saved town' }).click();
  await page.getByRole('link', { name: 'Open old saves' }).click();
  await expect(page).toHaveURL(home + 'previous/');
  await expect(page.locator('#continue')).toBeVisible();
  await expect(page.locator('#offline-ready')).toBeVisible();
  await page.goto(baseURL);
  await expect(page.locator('#main-menu')).toBeVisible();
  await expect(page.locator('#continue')).toBeHidden();
  await page.goto(home + '?play');
  await expect(page).toHaveURL(home + 'previous/?play');
  await expect(page.locator('#towns')).toBeVisible();
});

test('shared map links move to the game without unrelated parameters', site, async ({ page }) => {
  await page.route(game + '**', route => route.fulfill({ contentType: 'text/html', body: 'Game' }));
  await page.goto(home + '?seed=42&simple&campaign=test#private');
  await expect(page).toHaveURL(game + '?seed=42&simple=');
  await page.goto(home + '?campaign=test');
  await expect(page.locator('.scene')).toBeVisible();
});

test('every development note opens a full article without JavaScript', site, async ({ browser }) => {
  const page = await browser.newPage({ javaScriptEnabled: false });
  try {
    await page.goto(home + 'development/');
    const notes = await page.locator('article').evaluateAll(rows => rows.map(row => ({
      title: row.querySelector('h2').textContent.trim(),
      link: row.querySelector('h2 a')?.href,
      platform: row.dataset.platform,
      date: row.querySelector('time').dateTime,
    })));
    expect(notes.length).toBeGreaterThanOrEqual(6);
    expect(new Set(notes.map(note => note.link)).size).toBe(notes.length);
    for (const note of notes) {
      expect(note.link).toMatch(/\/development\/[a-z0-9-]+\/$/);
      expect((await page.goto(note.link)).status()).toBe(200);
      await expect(page.locator('h1')).toHaveText(note.title);
      await expect(page.locator('time')).toHaveAttribute('datetime', note.date);
      await expect(page.locator('nav [aria-current]')).toHaveText('Development');
      await expect(page.locator('.post-body')).not.toBeEmpty();
      await page.locator('.post-body img').evaluateAll(imgs => Promise.all(imgs.map(img => img.decode())));
      await expect(page.locator('.back')).toHaveAttribute('href', '../#' + note.platform);
      for (const width of [320, 1280]) {
        await page.setViewportSize({ width, height: 800 });
        await page.evaluate(() => document.fonts.ready);
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      }
    }
  } finally {
    await page.close();
  }
});
