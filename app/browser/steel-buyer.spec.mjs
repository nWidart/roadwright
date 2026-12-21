import { test, expect } from './fixtures.mjs';
import { saves } from './saves.mjs';
import { builder } from '../../tools/landscape/layout.mjs';
import '../test/hamlet.mjs';
import { Sim, model_name, steps_per_day } from '../src/pkg/sim_wasm.js';

test('a Level 5 mill explains when its first steel buyer arrives', async ({ game, page }) => {
  const map = 3733755443;
  const sim = Sim.generated(map);
  let snapshot;
  try {
    sim.set_generated_play(true);
    const layout = builder(sim, map, { roads: 0, buildings: 0, tiles: 0, refusedSites: 0 });
    const steps = steps_per_day();
    let built = 0;
    for (let day = 0; day < 12; day++) {
      if (sim.city_level() > built) {
        built = sim.city_level();
        layout.develop(built);
      }
      if (built === 5) break;
      for (let i = 0; i < steps; i++) sim.step();
    }
    expect(built).toBe(5);
    const plots = sim.buildings();
    for (let i = 0; i < plots.length; i += 6) {
      if (model_name(plots[i + 3]) !== 'Steel mill') continue;
      const camera = { x: plots[i], y: plots[i + 1], zoom: 3 };
      snapshot = JSON.stringify({ map, camera, people: sim.glance()[0], game: Buffer.from(sim.save()).toString('base64') });
      break;
    }
  } finally {
    sim.free();
  }
  expect(snapshot).toBeDefined();
  await saves(page).clear();
  await page.evaluate(value => localStorage.setItem('roadwright.town', value), snapshot);
  await game.reloads(() => page.goto('/?play'));
  const { width, height } = page.viewportSize();
  await page.mouse.click(width / 2, height / 2);
  const stock = page.locator('#building-panel .bp-stock');
  await expect(stock).toContainText('Inputs in stock');
  await expect(stock).toContainText('Level 6 large shop');
  await expect(stock).toBeInViewport();
  await game.shot('steel-buyer');
});
