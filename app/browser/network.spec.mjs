import { test, expect } from './fixtures.mjs';
import { saves } from './saves.mjs';
import { Sim } from '../test/hamlet.mjs';
import { steps_per_day } from '../src/pkg/sim_wasm.js';
import { developNetwork, seed } from '../../tools/landscape/network-start.mjs';

test('a saved market town shows the freight journey behind a noise letter', async ({ game, page }) => {
  const town = Sim.generated(seed);
  test.setTimeout(80000);
  let snapshot, loads, attendance;
  try {
    town.set_generated_play(true);
    const day = steps_per_day();
    developNetwork(town, true, sim => {
      for (let tick = 0; tick < day; tick++) sim.step();
    });
    const bytes = town.save();
    snapshot = JSON.stringify({ map: seed, camera: { x: 45, y: 0, zoom: 1.5 },
      people: town.glance()[0], game: Buffer.from(bytes).toString('base64') });
    // Compare the first complete calendar day after reload with independent counters.
    const reference = Sim.load(bytes);
    try {
      reference.set_generated_play(true);
      for (let tick = 0; tick < day * 3 / 4; tick++) reference.step();
      const initial = reference.delivery_count();
      for (let tick = 0; tick < day; tick++) reference.step();
      loads = reference.delivery_count() - initial;
      const [, scheduled, onTime] = reference.last_day();
      attendance = onTime + ' of ' + scheduled;
    } finally {
      reference.free();
    }
  } finally {
    town.free();
  }
  await saves(page).clear();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), snapshot);
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#letters-button').press('Enter');
  const inspector = page.locator('#inspector');
  await expect(inspector).toContainText('Reported peak');
  await expect(inspector).toContainText('Observed freight from Farm to Small commercial');
  const key = page.locator('#inspector-way');
  await expect(key).toHaveText('observed freight route');
  await expect(key).toBeInViewport();
  await game.shot('market-freight');
  await page.setViewportSize({ width: 390, height: 780 });
  await key.scrollIntoViewIfNeeded();
  await expect(key).toBeInViewport();
  await game.shot('market-freight-narrow');
  const route = inspector.getByRole('button', { name: 'Show freight route' });
  await expect(route).toBeVisible({ timeout: 2000 });
  await route.click();
  await expect(page.locator('#inspector-text')).toBeHidden();
  await expect.poll(() => page.evaluate(() => document.querySelector('#dock').getBoundingClientRect().top
    - document.querySelector('#inspector').getBoundingClientRect().bottom)).toBeGreaterThan(150);
  await game.shot('market-freight-map');
  await inspector.getByRole('button', { name: 'Show letter' }).click();
  await expect(page.locator('#inspector-text')).toContainText('Observed freight');
  await page.setViewportSize({ width: 1280, height: 717 });
  await page.locator('#inspector-close').click();
  expect(await game.nextCard()).toBe(true);
  await page.locator('#day-title').click();
  expect(await game.nextCard()).toBe(true);
  await page.locator('#pause').click();
  await expect(page.locator('#day-card')).toContainText(attendance);
  const note = page.getByRole('button', { name: /Show road report/ });
  await expect(note).toBeInViewport();
  await note.press('Enter');
  const report = page.locator('#road-report');
  await expect(report.locator('summary')).toBeFocused();
  await expect(report).toContainText(loads + ' loads delivered last day');
  await game.shot('market-day');
});
