import { test, expect } from './fixtures.mjs';
import { saves } from './saves.mjs';
import { builder } from '../../tools/landscape/layout.mjs';
import '../test/hamlet.mjs';
import { Sim, steps_per_day } from '../src/pkg/sim_wasm.js';

// Start the morning before the control split. The browser must observe
// the queue itself, since rush history does not survive a reload.
function morning(camera = null) {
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
    const bytes = Buffer.from(sim.save());
    expect(bytes.readUInt32LE()).toBeGreaterThanOrEqual(26);
    return JSON.stringify({ map, camera, people: sim.glance()[0], game: bytes.toString('base64') });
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
  const note = page.getByRole('button', { name: /Show road report/ });
  await expect(note).toBeInViewport({ ratio: 1 });
  await game.shot('daily-note');
  await note.click();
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

test('a second crossing earns a daily comparison before opening any panels', async ({ page, game }) => {
  test.setTimeout(120_000);
  await saves(page).clear();
  const camera = { x: -325, y: 290, zoom: 1 };
  await page.evaluate(value => localStorage.setItem('roadwright.town', value), morning(camera));
  await game.reloads(() => page.goto('/?play'));
  expect(await game.nextCard()).toBe(true);
  const pause = page.locator('#pause');
  await pause.click();
  const note = page.getByRole('button', { name: /Show road report/ });
  await expect(note).toContainText('queued');
  await game.shot('before-crossing');
  await expect(note).toBeInViewport({ ratio: 1 });
  const original = await note.textContent();
  await page.locator('#day-title').click();
  await page.keyboard.press('r');
  expect(await game.toolInHand()).toBe('road');
  const cash = await game.budget();
  const { width, height } = page.viewportSize();
  // North up, one pixel per metre. Join the west road to the street stub.
  for (const x of [-470, -180]) await page.mouse.click(width / 2 + x - camera.x, height / 2);
  await page.keyboard.press('Escape');
  await game.rewritten();
  expect(await game.budget()).toBe(cash - 290);
  await game.speed(8);
  // Changes in supply can move promotion to a different day or level.
  const promotion = page.locator('#level-up-modal');
  await expect(promotion.or(page.locator('#day-card')).filter({ visible: true }).first())
    .toBeVisible({ timeout: 45000 });
  if (await promotion.isVisible()) await promotion.getByText('Continue').click();
  expect(await game.nextCard()).toBe(true);
  await pause.click();
  await expect(note).toContainText(/\d+ repeat commutes · \d+ faster · average/);
  await expect(note).toContainText('Townwide');
  await expect(note).toContainText('drove on the edited roads');
  await game.shot('after-crossing');
  await note.press('Enter');
  const report = page.locator('#road-report');
  await expect(report.locator('summary')).toBeFocused();
  await expect(report).toContainText('Before edit · ' + original);
  await expect(report).toContainText('Last rush');
  await expect(report).toContainText('repeat commuters drove on the edited roads');
  await game.shot('crossing-details');
});
