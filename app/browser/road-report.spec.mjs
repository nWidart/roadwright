import { test, expect } from './fixtures.mjs';
import { saves } from './saves.mjs';
import { builder } from '../../tools/landscape/layout.mjs';
import '../test/hamlet.mjs';
import { Sim, steps_per_day } from '../src/pkg/sim_wasm.js';

// Start the morning before the control split. The browser must observe
// the queue itself, since rush history does not survive a reload.
function morning() {
  const map = 3733755443;
  const sim = Sim.generated(map);
  try {
    sim.set_generated_play(true);
    const layout = builder(sim, map, { roads: 0, buildings: 0, tiles: 0, refusedSites: 0 });
    let built = 0;
    const steps = steps_per_day();
    for (let day = 1; day <= 12; day++) {
      if (sim.city_level() > built) layout.develop(built = sim.city_level());
      if (day < 12) for (let i = 0; i < steps; i++) sim.step();
    }
    return JSON.stringify({ map, people: sim.glance()[0], game: Buffer.from(sim.save()).toString('base64') });
  } finally {
    sim.free();
  }
}

test('the daily queue opens the observed junction even after the rush', async ({ page, game }) => {
  test.setTimeout(100_000);
  await saves(page).clear();
  await page.evaluate(value => localStorage.setItem('roadwright.town', value), morning());
  await game.reloads(() => page.goto('/?play'));
  expect(await game.nextCard()).toBe(true);
  await page.locator('#pause').click();
  await page.getByRole('button', { name: /Show road report/ }).click();
  const report = page.locator('#road-report');
  const rush = report.getByRole('button', { name: /Last rush.*queued.*Open lanes/ });
  await expect(rush).toBeVisible();
  await game.shot('daily-queue');
  await page.setViewportSize({ width: 390, height: 780 });
  await rush.scrollIntoViewIfNeeded();
  await expect(rush).toBeInViewport();
  await game.shot('daily-queue-narrow');
  await rush.click();
  await expect(page.locator('#junction-panel')).toBeVisible();
  await expect(page.locator('#junction-name')).toBeFocused();
});
