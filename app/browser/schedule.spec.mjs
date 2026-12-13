import { readFileSync } from 'node:fs';
import { test, expect } from './fixtures.mjs';
import { Sim, street } from '../test/hamlet.mjs';
import { steps_per_day } from '../src/pkg/sim_wasm.js';

async function open(game, page, sim, town) {
  town.game = Buffer.from(sim.save()).toString('base64');
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), JSON.stringify(town));
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#pause').click();
  await page.keyboard.press('KeyY');
  const panel = page.locator('#bus-panel');
  const dialog = page.locator('#bus-schedule');
  const launch = panel.getByRole('button', { name: 'Schedule', exact: true });
  await launch.click({ timeout: 3500 });
  const button = name => dialog.getByRole('button', { name, exact: true });
  return { panel, dialog, launch, button };
}

test('Service periods quote the peak fleet, save only on request and carry over to a copy', { tag: '@town' }, async ({ game, page }) => {
  const sim = new Sim();
  sim.unlock_everything();
  sim.set_free_build(true);
  street(sim, 75, 520);
  sim.set_bus_line(0, new Float32Array([150, 425, 300, 425, 450, 425]), 2, 5);
  sim.set_free_build(false);
  sim.add_budget(2500 - sim.budget());
  const { panel, dialog, launch, button } = await open(game, page, sim,
    { map: 'hamlet', camera: { x: 300, y: 430, zoom: 1.5 }, people: 0 });
  const cash = page.locator('#glance-budget');
  const before = Number((await cash.textContent()).replace(/[^0-9]/g, ''));
  const balance = spent => expect(cash).toHaveText('$' + (before - spent).toLocaleString('en-US'));
  const rows = dialog.locator('.period-row');
  await expect(rows).toHaveCount(4);
  await expect(rows.first()).toContainText(/4 h \d+ min/);
  await button('Add morning bus').click();
  await expect(rows.first()).toContainText(/2 h \d+ min/);
  await expect(dialog).toContainText('$800 now');
  await button('Gap').click();
  await button('Increase morning gap').click();
  await expect(rows.first().locator(':scope > strong')).toHaveText('2');
  await button('Reduce morning gap').click();
  await button('Buses').click();
  await button('4 h').click();
  await expect(rows.first()).toContainText('4 h');
  await expect(button('Add morning bus')).toBeDisabled();
  await page.keyboard.press('Escape');
  await balance(0);
  await launch.click();
  await button('5 periods').click();
  await expect(rows).toHaveCount(5);
  await button('4 periods').click();
  await button('Add morning bus').click();
  await button('Remove night bus').click();
  await button('Remove night bus').click();
  await expect(rows.last()).toContainText('Off');
  await expect(dialog).toContainText('$80/day');
  await dialog.getByLabel('Start of night').selectOption('21');
  await expect(dialog).toContainText('$85/day');
  await game.shot('schedule-edit');
  await button('Save schedule').click();
  await expect(dialog).not.toBeVisible();
  await balance(800);
  await expect(panel).toContainText('$85/day');
  await panel.getByRole('button', { name: 'Copy line' }).click();
  await expect(panel.locator('.compact-period')).toHaveCount(4);
  await expect(panel.locator('.compact-period').last()).toContainText('21:00');
  await expect(panel.getByRole('button', { name: 'Start line' })).toBeDisabled();
  await launch.click();
  await button('All day').click();
  await button('Remove all day bus').click();
  await button('Use schedule').click();
  await panel.getByRole('button', { name: 'Start line' }).click();
  await balance(2400);
  await launch.click();
  await button('Remove morning bus').click();
  await button('Remove morning bus').click();
  await button('Save schedule').click();
  await expect(panel).toContainText('Off until 10:00');
  await expect(panel.locator('.bus-vehicle').first()).toBeDisabled();
});

test('The schedule plots hourly riders and previews both directions on small screens', { tag: '@town' }, async ({ game, page }) => {
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-5.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  const stops = new Float32Array([...sim.bus_stop(51, -182, 35), ...sim.bus_stop(51, 75, 35)]);
  sim.set_bus_line(0, stops, 3, 10);
  for (let i = 0; i < steps_per_day() * 2; i++) sim.step();
  const { dialog, button } = await open(game, page, sim, town);
  await expect(dialog).toContainText('Boardings');
  await button('Match demand').click();
  await dialog.locator('.hourly-chart button').first().hover();
  await expect(dialog.locator('.demand-reading')).toContainText('Peak load');
  await expect(dialog.locator('.hourly-chart button')).toHaveCount(24);
  const first = dialog.locator('tbody th').first();
  const origin = await first.textContent();
  await dialog.getByLabel('Direction').selectOption('1');
  await expect(first).not.toHaveText(origin);
  for (const width of [1440, 1024, 390, 320]) {
    await page.setViewportSize({ width, height: width < 400 ? 844 : 768 });
    await game.settle();
    expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    await game.shot('schedule-' + width);
  }
});
