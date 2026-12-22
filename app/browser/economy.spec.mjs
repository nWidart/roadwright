import { marketTown, marketSave } from './market-town.mjs';
import { readFileSync } from 'node:fs';
import { test, expect } from './fixtures.mjs';
import { Sim } from '../test/hamlet.mjs';
import { steps_per_day } from '../src/pkg/sim_wasm.js';

test('City finances reconcile daily cash, show the next budget and preserve the clock', { tag: '@town' }, async ({ game, page }) => {
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-5.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  const stops = [...sim.bus_stop(51, -163, 35), ...sim.bus_stop(81, 47, 35)];
  sim.set_bus_service(0, stops, [6, 3, 10, 1, 16, 3, 20, 0], 5);
  for (let i = 0; i < steps_per_day() * 7; i++) sim.step();
  const report = JSON.parse(sim.city_finances());
  expect(report.days).toHaveLength(7);
  expect(report.forecast.service).toBe(75);
  town.game = Buffer.from(sim.save()).toString('base64');
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), JSON.stringify(town));
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#stats-button').click();
  const launch = page.getByRole('button', { name: 'City finances', exact: true });
  await launch.click({ timeout: 3500 });
  const dialog = page.getByRole('dialog', { name: 'City finances' });
  const clock = page.locator('#clock-time');
  const at = await clock.textContent();
  await expect(dialog).toContainText('Road upkeep');
  await expect(dialog).toContainText('Residential tax');
  await expect(dialog).toContainText('Commercial tax');
  await expect(dialog).toContainText('−$75');
  const bars = dialog.locator('.cash-chart button');
  await expect(bars).toHaveCount(7);
  await dialog.getByRole('button', { name: 'Cash change' }).click();
  await bars.first().click();
  await expect(dialog.locator('.statement')).toContainText('Day ' + report.days[0].day);
  await expect(dialog.locator('.statement')).toContainText('−$2,400');
  await expect(bars.first()).toHaveAccessibleName(/−\$/);
  await expect(bars.first()).toHaveAttribute('aria-pressed', 'true');
  await game.settle();
  await game.shot('city-finances-purchase');
  await dialog.getByRole('button', { name: 'Operating' }).click();
  await bars.last().click();
  await expect(dialog.locator('.statement')).toContainText('Day ' + report.days.at(-1).day);
  const today = dialog.getByRole('button', { name: 'Today', exact: true });
  await today.click();
  await expect(today).toHaveAttribute('aria-pressed', 'true');
  await expect(dialog.locator('.cash-chart [aria-pressed=true]')).toHaveCount(0);
  await expect(dialog.locator('.statement')).toContainText('Cash change so far');
  await game.shot('city-finances-today');
  await bars.last().click();
  for (const width of [1440, 1280, 1024, 390, 320]) {
    await page.setViewportSize({ width, height: width < 400 ? 844 : 768 });
    await game.settle();
    expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    await game.shot('city-finances-' + width);
  }
  await expect(clock).toHaveText(at);
  await page.keyboard.press('Escape');
  await expect(dialog).not.toBeVisible();
  await expect(launch).toBeFocused();
});

test('A new town shows known expenses before it has a financial history', { tag: '@town' }, async ({ page, game }) => {
  await page.locator('#stats-button').click();
  await page.getByRole('button', { name: 'City finances', exact: true }).click({ timeout: 3500 });
  const dialog = page.locator('#city-finances');
  await expect(dialog).toContainText('First statement at midnight');
  await expect(dialog).toContainText('Cash change so far');
  await expect(dialog).toContainText('$80');
  await game.shot('city-finances-new');
});

test('missed shifts explain the latest payment without changing the books', async ({ game, page }) => {
  const sim = marketTown();
  let workers, onTime, statement, snapshot;
  try {
    [, workers, onTime] = sim.last_day();
    expect(onTime).toBeGreaterThan(50);
    expect(workers).toBeGreaterThan(onTime);
    statement = JSON.parse(sim.city_finances()).days.at(-1);
    snapshot = marketSave(sim);
  } finally { sim.free(); }
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), snapshot);
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#stats-button').click();
  await page.locator('#open-finances').click();
  const panel = page.locator('#city-finances .statement');
  await expect(panel).toContainText('+$' + statement.workers);
  await expect(panel).toContainText('$' + (workers - onTime) + ' more');
  await expect(panel).toContainText('Bus fares');
  await expect(panel).toContainText('Since Day 8');
  await expect(panel).toContainText('road upkeep');
  await expect(panel).toContainText('bus service');
  await game.shot('missed-pay');
  await page.locator('.cash-chart button').first().click();
  await expect(panel).not.toContainText('more for');
});
