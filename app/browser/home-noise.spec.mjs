import { test, expect } from './fixtures.mjs';
import { saves } from './saves.mjs';
import { Sim } from '../test/hamlet.mjs';
import { builder } from '../../tools/landscape/layout.mjs';

test('a generated home shows observed traffic after reloading the opening street', async ({ game, page }) => {
  const map = 3733755443;
  const sim = Sim.generated(map);
  let snapshot;
  try {
    sim.set_generated_play(true);
    builder(sim, map, { roads: 0, buildings: 0 }).develop(1);
    for (let i = 0; i < 600; i++) sim.step();
    const camera = { x: -35, y: 16, zoom: 3 };
    snapshot = JSON.stringify({ map, camera, people: sim.glance()[0], game: Buffer.from(sim.save()).toString('base64') });
  } finally {
    sim.free();
  }
  await saves(page).clear();
  await page.evaluate(value => localStorage.setItem('roadwright.town', value), snapshot);
  await game.reloads(() => page.goto('/?play'));
  const { width, height } = page.viewportSize();
  await page.mouse.click(width / 2, height / 2);
  const noise = page.locator('#bp-needs .bp-why').filter({ hasText: 'weighted passes' });
  await expect(noise).toContainText('Last minute');
  await noise.scrollIntoViewIfNeeded();
  await game.shot('home-noise');
});
