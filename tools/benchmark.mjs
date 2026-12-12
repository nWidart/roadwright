import { saves } from './saves.mjs';
// Run against the preview build, like browser-check.mjs. Use a fresh profile
// so the benchmark can save its town without touching the player's game.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createRequire } from 'node:module';
import { openHamletPage, launchOptions, baseURL } from './browser.mjs';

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
  const browserPage = await browser.newPage({
    baseURL, viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2,
  });
  const page = await openHamletPage(browserPage, process.argv.includes('shots') ? output : null);
  const { evaluate, frames, press, shot, wait } = page;
  async function measure(name, ms, pace) {
    await evaluate(`window.roadwrightPace = ${pace}; window.samples = []; true`);
    await wait(ms);
    const data = await evaluate(`({
      samples, clock: document.querySelector('#clock-time').textContent,
      town: document.querySelector('#town').textContent,
      dialog: document.querySelector('dialog[open]')?.id
    })`);
    if (data.samples.length < 2 || data.dialog) throw Error('Interrupted run ' + name);
    results[name] = data;
    const intervals = data.samples.slice(1).map((value, i) => value - data.samples[i]);
    report(name, intervals);
    console.log(' ', data.clock, data.town);
    return intervals;
  }

  await evaluate(`localStorage.setItem("roadwright-muted", "1");
    localStorage.setItem("roadwright.town", ${JSON.stringify(save)}); window.previousPage = true`);
  await browserPage.addInitScript(`
    window.roadwrightPace = 0;
    window.samples = [];
    requestAnimationFrame(function tick(t) { samples.push(t); requestAnimationFrame(tick); });
  `);
  await browserPage.goto('/');
  if (!await page.until(`!window.previousPage && document.querySelector('#mission-card')?.textContent.includes('City Level 100')`))
    throw Error('Playtest 100 did not open');
  await frames(25);
  if (!await page.pressed('#pause')) await press('#pause');
  await measure('paused', 3500, 0);
  await press('#pause');
  const normal = [];
  for (let i = 1; i <= 5; i++) normal.push(...await measure('normal' + i, 10000, 2));
  report('normal combined', normal);
  if (JSON.parse(await saves(browserPage).read()).game === JSON.parse(save).game)
    throw Error('No autosave during normal play');
  await shot('city');

  // At double density this wheel movement reaches street scale. A four
  // second pan east ends in a neighbourhood on the far side of the ring.
  const wheel = deltaY => page.wheelAt({ x: 720, y: 450 }, deltaY);
  await wheel(-4100);
  await frames(5);
  await browserPage.keyboard.down('ArrowRight');
  await measure('pan', 4000, 2);
  await browserPage.keyboard.up('ArrowRight');
  await measure('fastest', 15500, 8);
  await shot('rush');
  for (const type of ['traffic', 'access', 'logistics', 'none', 'usage', 'congestion', 'mood', 'noise', 'air']) {
    await press(`input[name="overlay"][value="${type}"]`);
    await frames(5);
    await measure(type, 3900, 2);
    await shot(type);
  }
  await press('input[name="overlay"][value="traffic"]');
  await frames(5);
  const zoom = setInterval(() => wheel(145), 65);
  try {
    await measure('traffic zoom', 1850, 2);
  } finally {
    clearInterval(zoom);
  }
  await shot('zoom');
  if (page.problems.length) throw Error(page.problems.join('\n'));
} finally {
  await browser.close();
  writeFileSync(output + '/frames.json', JSON.stringify(results));
}
