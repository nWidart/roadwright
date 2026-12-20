import { test, expect } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import { setTimeout as wait } from 'node:timers/promises';

const game = 'https://playroadwright.com/';
const home = '/about/';
const site = { tag: '@site' };

test('Rush hour tour from the street to the regional network', site, async ({ page }) => {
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
  await expect(link('Play River crossing')).toHaveAttribute('href', game + '?scenario=river');
  await shot('region');
  for (const name of ['Street', 'Junction', 'Region']) {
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
  await page.locator('.invitation').scrollIntoViewIfNeeded();
  await shot('valley');
  await page.getByRole('link', { name: /view gallery/i }).click();
  await expect(page).toHaveURL(/\/about\/gallery\/$/);
  const photo = page.locator('figure img:visible');
  const first = await photo.getAttribute('src');
  await button('Previous screenshot').click();
  await expect(photo).not.toHaveAttribute('src', first);
  await photo.evaluate(img => img.decode());
  await expect(button('Previous screenshot')).toBeInViewport({ ratio: 1 });
  await shot('gallery');
  await page.keyboard.press('ArrowRight');
  await expect(photo).toHaveAttribute('src', first);
  await link('Challenges').click();
  await expect(page).toHaveURL(/\/about\/challenges\/$/);
  for (const id of ['river', 'freight', 'peak']) {
    await expect(page.locator('a[href="' + game + '?scenario=' + id + '"]')).toBeVisible();
  }
  await expect(page.locator('.challenge').last()).toBeInViewport({ ratio: 1 });
  await shot('challenges');
  await link('Home').click();
  await expect(page).toHaveURL(/\/about\/$/);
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
  for (const path of ['', 'gallery/', 'challenges/']) {
    await page.goto(home + path);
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
  expect(await (await request.get('/sw.js')).text()).not.toContain('about/');
});
