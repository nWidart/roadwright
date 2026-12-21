import { test, expect } from './fixtures.mjs';
import { saves } from './saves.mjs';
import { Sim } from '../test/hamlet.mjs';
import { builder } from '../../tools/landscape/layout.mjs';

for (const [site, model, text] of [
  ['farm', 9, 'Waiting for workers'],
  ['shop', 3, 'Current capacity'],
]) {
  test(`opening ${site} explains on-site staffing after reload`, async ({ game, page }) => {
    const map = 3733755443;
    const sim = Sim.generated(map);
    let snapshot;
    try {
      sim.set_generated_play(true);
      builder(sim, map, { roads: 0, buildings: 0 }).develop(1);
      const plots = sim.buildings();
      const start = plots.findIndex((v, i) => i % 6 === 3 && v === model) - 3;
      expect(start).toBeGreaterThanOrEqual(0);
      const camera = { x: plots[start], y: plots[start + 1], zoom: 3 };
      snapshot = JSON.stringify({ map, camera, people: sim.glance()[0], game: Buffer.from(sim.save()).toString('base64') });
    } finally {
      sim.free();
    }
    await saves(page).clear();
    await page.evaluate(value => localStorage.setItem('roadwright.town', value), snapshot);
    await game.reloads(() => page.goto('/?play'));
    const { width, height } = page.viewportSize();
    await page.mouse.click(width / 2, height / 2);
    const stock = page.locator('#building-panel .bp-stock').filter({ hasText: text });
    await expect(stock).toContainText('0 on site');
    await stock.scrollIntoViewIfNeeded();
    await game.shot('staff-' + site);
    await page.setViewportSize({ width: 390, height: 780 });
    await stock.scrollIntoViewIfNeeded();
    await expect(stock).toBeInViewport();
    expect(await stock.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    await game.shot('staff-' + site + '-phone');
  });
}
