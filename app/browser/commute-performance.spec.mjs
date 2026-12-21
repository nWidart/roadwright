import { test, expect } from '@playwright/test';
import { Sim } from '../test/hamlet.mjs';
import { builder } from '../../tools/landscape/layout.mjs';

test('a generated town explains funding and door arrivals after reload', async ({ page }, info) => {
  const map = 3733755443;
  const sim = Sim.generated(map);
  sim.set_generated_play(true);
  builder(sim, map, { roads: 0, buildings: 0 }).develop(1);
  const stops = new Float32Array([...sim.bus_stop(-115, 0, 30), ...sim.bus_stop(150, 0, 30)]);
  sim.set_bus_line(0, stops, 1, 10);
  sim.step();
  const game = Buffer.from(sim.save()).toString('base64');
  sim.free();
  await page.addInitScript(json => {
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.town', json);
  }, JSON.stringify({ map, game, camera: null, people: 1 }));
  await page.goto('/?play');
  await expect(page.locator('#mission-card')).toBeVisible();
  await page.keyboard.press('KeyY');
  await page.locator('#bus-panel').getByRole('button', { name: 'Performance' }).click();
  const dialog = page.getByRole('dialog', { name: 'Bus performance' });
  await expect(dialog).toContainText('Shift attendance');
  await expect(dialog).toContainText('shopping boardings');
  await expect(dialog).toContainText('Only commutes earn funding');
  await expect(dialog).toContainText('both walks, waits and transfers');
  for (const width of [1280, 390]) {
    await page.setViewportSize({ width, height: 780 });
    expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    if (process.env.ROADWRIGHT_SHOTS) await page.screenshot({ path: info.outputPath('commute-' + width + '.png') });
  }
});
