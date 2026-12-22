import { saves } from '../app/browser/saves.mjs';
import { setTimeout as wait } from 'node:timers/promises';
// Run against the preview build, like browser-check.mjs. Use a fresh profile
// so the benchmark can save its town without touching the player's game.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createRequire } from 'node:module';
import { openHamletPage, launchOptions, baseURL } from '../app/browser/browser.mjs';

const { chromium } = createRequire(new URL('../app/package.json', import.meta.url))('@playwright/test');

const output = resolve(process.argv[2] ?? 'target/benchmark');
mkdirSync(output, { recursive: true });
const save = readFileSync(new URL('../app/src/towns/playtests/level-100.json', import.meta.url), 'utf8');
const results = {};

function report(name, intervals) {
  const sorted = intervals.slice().sort((a, b) => a - b);
  const percentile = n => sorted[Math.ceil(sorted.length * n / 100) - 1].toFixed(1);
  const fps = 1000 * intervals.length / intervals.reduce((sum, ms) => sum + ms, 0);
  console.log(name, fps.toFixed(2), 'FPS, p95/p99/max ms', percentile(95), percentile(99),
    percentile(100), 'over 50 ms', intervals.filter(ms => ms > 50).length, 'of', intervals.length);
}

const browser = await chromium.launch(launchOptions);
try {
  const page = await browser.newPage({
    baseURL, viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2,
  });
  const game = await openHamletPage(page, process.argv.includes('shots') ? output : null);
  const { frames, shot } = game;
  async function measure(name, ms, pace) {
    await page.evaluate(value => {
      window.roadwrightPace = value;
      window.samples = [];
    }, pace);
    await wait(ms);
    const data = await page.evaluate(() => ({
      samples: window.samples, clock: document.querySelector('#clock-time').textContent,
      town: document.querySelector('#stats-summary').textContent,
      dialog: document.querySelector('dialog[open]')?.id
    }));
    if (data.samples.length < 2 || data.dialog) throw Error('Interrupted run ' + name);
    results[name] = data;
    const intervals = data.samples.slice(1).map((value, i) => value - data.samples[i]);
    report(name, intervals);
    console.log(' ', data.clock, data.town);
    return intervals;
  }

  await page.evaluate(town => {
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.town', town);
  }, save);
  await page.addInitScript(() => {
    window.roadwrightPace = 0;
    window.samples = [];
    requestAnimationFrame(function tick(t) {
      window.samples.push(t);
      requestAnimationFrame(tick);
    });
  });
  await page.goto('/?play');
  await page.locator('#mission-card').filter({ hasText: 'City Level 100' }).waitFor({ timeout: 40_000 });
  await frames(25);
  const pause = page.locator('#pause');
  if (await pause.getAttribute('aria-pressed') !== 'true') await pause.click();
  await measure('paused', 3500, 0);
  await pause.click();
  const normal = [];
  for (let i = 1; i <= 5; i++) normal.push(...await measure('normal' + i, 10000, 2));
  report('normal combined', normal);
  if (JSON.parse(await saves(page).read()).game === JSON.parse(save).game)
    throw Error('No autosave during normal play');
  await shot('city');

  // At double density this wheel movement reaches street scale. A four
  // second pan east ends in a neighbourhood on the far side of the ring.
  const wheel = deltaY => game.wheelAt({ x: 720, y: 450 }, deltaY);
  await wheel(-4100);
  await frames(5);
  await page.keyboard.down('ArrowRight');
  await measure('pan', 4000, 2);
  await page.keyboard.up('ArrowRight');
  await measure('fastest', 15500, 8);
  await shot('rush');
  for (const type of ['traffic', 'access', 'logistics', 'none', 'usage', 'congestion', 'mood', 'noise', 'air']) {
    await page.locator(`input[name="overlay"][value="${type}"]`).dispatchEvent('click');
    await frames(5);
    await measure(type, 3900, 2);
    await shot(type);
  }
  await page.locator('input[name="overlay"][value="traffic"]').dispatchEvent('click');
  await frames(5);
  // Wait for the last wheel event before closing the page.
  const zoomDuration = 1850;
  async function zoomTraffic() {
    const start = performance.now();
    for (let elapsed = 65; elapsed < zoomDuration; elapsed += 65) {
      await wait(Math.max(0, start + elapsed - performance.now()));
      if (performance.now() - start >= zoomDuration) break;
      await wheel(145);
    }
  }
  await Promise.all([measure('traffic zoom', zoomDuration, 2), zoomTraffic()]);
  await shot('zoom');
  if (game.problems.length) throw Error(game.problems.join('\n'));
} finally {
  await browser.close();
  writeFileSync(output + '/frames.json', JSON.stringify(results));
}
