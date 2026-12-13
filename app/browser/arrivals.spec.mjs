import { readFileSync } from 'node:fs';
import { test, expect } from './fixtures.mjs';
import { Sim, street } from '../test/hamlet.mjs';

async function openStop(game, page, sim, x) {
  const save = JSON.stringify({
    map: 'hamlet', camera: { x, y: 425, zoom: 18 },
    people: 0, game: Buffer.from(sim.save()).toString('base64'),
  });
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), save);
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#pause').click();
}

test('a shared shelter shows both directions, live seats and suspended service', { tag: '@town' }, async ({ game, page }) => {
  const sim = new Sim();
  sim.unlock_everything();
  sim.set_free_build(true);
  street(sim, 75, 520);
  sim.set_bus_line(0, [160, 425, 300, 425, 450, 425], 2, 10);
  sim.label_bus_line(1, 'Cross Town', 0);
  sim.set_bus_line(0, [300, 425, 450, 425], 1, 10);
  sim.label_bus_line(2, 'Museum Express', 1);
  sim.pause_bus_line(2, true);
  sim.rename_bus_stop(1, 'West End');
  sim.rename_bus_stop(2, 'Central Square');
  sim.rename_bus_stop(3, 'Museum');
  await openStop(game, page, sim, 300);
  await page.mouse.move(640, 273);
  const tip = page.locator('#map-tip');
  await expect(tip).toContainText('Cross Town → Museum');
  await expect(tip).toContainText('0/16');
  await game.shot('arrivals-hover');
  await page.mouse.click(640, 273);
  const panel = page.locator('#bus-panel');
  const board = panel.getByRole('table', { name: 'Next arrivals' });
  const rows = board.locator('tbody tr');
  await expect(rows).toHaveCount(3);
  await expect(rows.nth(0)).toContainText('Museum');
  await expect(rows.nth(1)).toContainText('West End');
  await expect(rows.nth(2)).toContainText('Paused');
  await expect(rows.nth(2)).not.toContainText('/16');
  await expect(panel).toContainText('Nobody waiting');
  const eta = rows.first().locator('.arrival-time');
  const paused = await eta.textContent();
  await game.rewritten();
  await expect(eta).toHaveText(paused);
  await expect(page.locator('#note')).toBeHidden();
  await game.shot('arrivals');
  await page.locator('#pause').click();
  await expect(eta).not.toHaveText(paused);
  await page.setViewportSize({ width: 390, height: 844 });
  await game.settle();
  await expect(rows.first()).toBeInViewport();
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await game.shot('arrivals-phone');
  await panel.getByRole('button', { name: 'Stop list' }).click();
  await expect(panel.locator('.station-pick').last()).toBeInViewport();
  await panel.getByLabel('Stop name').fill('Town Hall');
  await game.rewritten();
  await panel.getByRole('button', { name: 'Rename' }).click();
  await expect(panel.locator('.station-pick[aria-pressed=true]')).toContainText('Town Hall');
});

test('the timetable follows real Millbrook commuters from queue to bus', { tag: '@town' }, async ({ game, page }) => {
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-5.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  const north = sim.bus_stop(51, -182, 35);
  const works = sim.bus_stop(51, 75, 35);
  sim.set_bus_line(0, [...north, ...works], 3, 10);
  sim.rename_bus_stop(1, 'Orchard Lane');
  sim.rename_bus_stop(2, 'Copper Works');
  const panel = page.locator('#bus-panel');
  for (let i = 0; i < 3000 && JSON.parse(sim.bus_lines())[0].waiting[0] < 2; i++) sim.step();
  town.game = Buffer.from(sim.save()).toString('base64');
  town.camera = { x: north[0], y: north[1], zoom: 6 };
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), JSON.stringify(town));
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#pause').click();
  await page.keyboard.press('KeyY');
  await panel.getByRole('button', { name: 'Bus stops' }).click();
  await expect(panel.locator('.station-queue')).toContainText('To Copper Works');
  await game.shot('arrivals-waiting');
  await panel.locator('.station-pick').filter({ hasText: 'Copper Works' }).click();
  await page.locator('#pause').click();
  await game.speed(4);
  await expect(panel.locator('.station-board')).toContainText(/[1-9]\d*\/16/, { timeout: 10000 });
  await page.locator('#pause').click();
  await expect(panel.locator('.station-queue')).toContainText('Nobody waiting');
  await game.shot('arrivals-loaded');
});

test('broken and unassigned shelters have no predictions or phantom buses', { tag: '@town' }, async ({ game, page }) => {
  const sim = new Sim();
  sim.unlock_everything();
  sim.set_free_build(true);
  street(sim, 75, 300);
  street(sim, 300, 520);
  sim.set_bus_line(0, [160, 425, 450, 425], 1, 10);
  sim.place_bus_stop(240, 425);
  sim.demolish(sim.road_at(450, 425, 1));
  await openStop(game, page, sim, 160);
  await page.mouse.move(640, 273);
  await expect(page.locator('#map-tip')).toContainText('No route');
  await page.mouse.click(640, 273);
  const panel = page.locator('#bus-panel');
  const board = panel.locator('.station-board');
  await expect(board).toContainText('No route');
  await expect(board).not.toContainText('/16');
  await panel.locator('.station-pick').filter({ hasText: 'Unassigned' }).click();
  await expect(board).toHaveCount(0);
  await expect(panel).toContainText('Unassigned stop');
  await expect(panel.getByRole('button', { name: 'Remove stop' })).toBeEnabled();
  await expect(panel.getByRole('button', { name: 'Start here' })).toBeEnabled();
});
