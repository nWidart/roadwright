import { readFileSync } from 'node:fs';
import { test, expect } from './fixtures.mjs';
import { hamletSave, Sim, street } from '../test/hamlet.mjs';

test('switch layers in one click and explore the live key', async ({ game, page }) => {
  await game.reloads(() => page.goto('/?scenario=peak'));
  const toggle = page.locator('#overlay-button');
  const menu = page.locator('#overlay-choices');
  const key = page.locator('#overlay-key');
  const layer = name => menu.getByText(name, { exact: true });
  await toggle.click();
  await layer('Lane delay').click();
  await expect(toggle).toHaveAttribute('aria-expanded', 'true');
  await expect(key.locator('button strong')).toHaveCount(6);
  await layer('Road use').click();
  await expect(key.locator('#overlay-total')).toHaveText('6 lanes');
  await page.locator('#pause').click();
  const empty = key.getByRole('button', { name: /Empty/ });
  await empty.click();
  await expect(empty).toHaveAttribute('aria-pressed', 'true');
  await game.settle();
  const centre = { x: 490, y: 200, width: 300, height: 300 };
  const before = await page.screenshot({ clip: centre });
  await key.getByText('Find next').click();
  await game.settle();
  expect(before.equals(await page.screenshot({ clip: centre }))).toBe(false);
  await game.shot('filtered-lanes');
  await toggle.click();
  await expect(menu).toBeHidden();
  await expect(empty).toHaveAttribute('aria-pressed', 'true');
  await key.getByText('Show all').click();
  await expect(empty).toHaveAttribute('aria-pressed', 'false');
  await toggle.click();
  for (const name of ['Logistics', 'Road speed', 'Trip access', 'Noise', 'Air pollution', 'Happiness']) {
    await layer(name).click();
    await expect(key.locator('[aria-pressed=true]')).toHaveCount(0);
    await key.locator('button:has(strong)').first().click();
  }
  await page.keyboard.press('Escape');
  await expect(toggle).toBeFocused();
  await expect(menu).toBeHidden();
  await page.keyboard.press('KeyO');
  await expect(key).toBeHidden();
});

async function expectStatsWindow(page, dialog) {
  const box = await dialog.boundingBox();
  const { width, height } = page.viewportSize();
  expect(Math.abs(box.x + box.width / 2 - width / 2)).toBeLessThan(2);
  expect(Math.abs(box.y + box.height / 2 - height / 2)).toBeLessThan(2);
  expect(box.width).toBeGreaterThanOrEqual(Math.min(1060, width * 0.9));
  expect(box.height).toBeLessThanOrEqual(height * 0.96);
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
}

test('compare readings at the same time and return to the live map', { tag: '@town' }, async ({ game, page }) => {
  const save = hamletSave('two');
  const sim = Sim.load(Buffer.from(JSON.parse(save).game, 'base64'));
  const vehicles = sim.vehicle_count();
  const tripTime = Math.round(sim.glance()[4] * 10) / 10;
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), save);
  await game.reloads(() => page.goto('/?play'));
  await expect(page.locator('#clock-day')).toHaveText('Day 6');
  expect(await game.playUntil(() => document.querySelector('#clock-day').textContent === 'Day 7', 12000)).toBe(true);
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-panel').getByText('Statistics').click();
  const dialog = page.getByRole('dialog', { name: 'Town statistics' });
  await expect(dialog).toBeVisible();
  await game.rewritten();
  const clock = page.locator('#clock');
  const frozen = await clock.textContent();
  const cursor = dialog.getByRole('slider');
  expect(Number(await cursor.getAttribute('max'))).toBeGreaterThan(24);
  await expect(dialog.locator('article')).toHaveCount(6);
  await expectStatsWindow(page, dialog);
  expect((await dialog.locator('.queues svg').boundingBox()).height).toBeGreaterThanOrEqual(90);
  const end = await cursor.getAttribute('aria-valuetext');
  await cursor.press('Home');
  await expect(cursor).not.toHaveAttribute('aria-valuetext', end);
  await expect(dialog.locator('.vehicles strong')).toHaveText(String(vehicles));
  await expect(dialog.locator('.trips strong')).toHaveText(`${tripTime} s`);
  await expect(dialog.locator('.people strong')).toHaveText('15');
  await cursor.press('End');
  await expect(cursor).toHaveAttribute('aria-valuetext', end);
  await dialog.getByText('12 h', { exact: true }).click();
  await expect(cursor).toHaveAttribute('max', '24');
  await dialog.locator('.queues svg').hover({ position: { x: 5, y: 10 } });
  await expect(cursor).toHaveValue('0');
  await game.settle();
  await game.shot('statistics');
  await dialog.getByText('6 h', { exact: true }).click();
  await expect(cursor).toHaveAttribute('max', '12');
  await game.rewritten();
  await expect(clock).toHaveText(frozen);
  await dialog.getByText('Lane delay', { exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(clock).not.toHaveText(frozen);
  await expect(page.locator('input[value=traffic]')).toBeChecked();
  await expect(page.locator('#overlay-key')).toBeVisible();
  await page.locator('#stats-button').click();
  await page.locator('#stats').getByText('Statistics').click();
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#stats').getByText('Statistics')).toBeFocused();
});

test('empty map and narrow screens keep the overlay controls reachable', { tag: '@town' }, async ({ game, page }) => {
  for (const width of [320, 400, 768, 1024, 1440]) {
    await page.setViewportSize({ width, height: 740 });
    await page.locator('#overlay-button').click();
    await page.locator('#overlay-choices').getByText('Road speed').click();
    const panel = page.locator('#overlay-panel');
    await expect(panel).toContainText('0 roads');
    await panel.locator('#overlay-bands button').last().click();
    await expect(panel.getByText('No matches')).toBeDisabled();
    await game.settle();
    await game.shot('overlays-' + width);
    const fits = el => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().left >= 0 &&
      el.getBoundingClientRect().right <= innerWidth;
    expect(await panel.evaluate(fits)).toBe(true);
    const box = await panel.boundingBox();
    expect(box.y + box.height).toBeLessThan((await page.locator('#tools').boundingBox()).y);
    await panel.getByText('Statistics').click();
    const dialog = page.locator('#statistics');
    await expectStatsWindow(page, dialog);
    await expect(dialog).toContainText('No completed trips');
    await expect(dialog).toContainText('No residents');
    expect(await dialog.evaluate(fits)).toBe(true);
    await game.shot('empty-statistics-' + width);
    const buses = dialog.getByRole('button', { name: 'Bus performance' });
    await buses.click();
    const performance = page.locator('#bus-performance');
    await expect(performance).toBeVisible();
    await expectStatsWindow(page, performance);
    await expect(performance).toContainText('Start a bus line');
    await page.keyboard.press('Escape');
    await expect(buses).toBeFocused();
    if (width === 320) {
      await dialog.locator('footer').scrollIntoViewIfNeeded();
      await page.keyboard.press('Escape');
      await panel.getByText('Statistics').click();
      expect(await dialog.evaluate(el => el.scrollTop)).toBe(0);
    }
    await page.keyboard.press('Escape');
    await page.locator('#overlay-choices').getByText('Off', { exact: true }).click();
    await page.locator('#overlay-button').click();
  }
});

async function loadProductionTown({ game, page }, buildings) {
  const sim = new Sim();
  sim.unlock_everything();
  sim.set_free_build(true);
  street(sim, 75, 520);
  for (const [model, x, y] of buildings) {
    expect(sim.build_place(x, y, model)).toBe(true);
    sim.build_end();
  }
  sim.set_deck_enabled(true);
  for (let i = 0; i < 4800; i++) sim.step();
  const save = JSON.stringify({
    map: 'hamlet', camera: { x: 300, y: 430, zoom: 1.5 },
    people: sim.progress()[0], game: Buffer.from(sim.save()).toString('base64'),
  });
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), save);
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#pause').click();
}

test('a saved full factory explains why deliveries stopped', { tag: '@town' }, async ({ game, page }) => {
  await loadProductionTown({ game, page }, [
    [13, 240, 395], [9, 440, 410], [1, 160, 452], [1, 110, 452],
  ]);
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-choices').getByText('Logistics').click();
  const full = page.locator('#overlay-key').getByRole('button', { name: /Buyers full/ });
  await expect(full.locator('strong')).toHaveText('1');
  await page.locator('#overlay-button').click();
  await page.mouse.click(550, 310);
  await expect(page.locator('.bp-stock')).toContainText('2 of 2 loads. No buyer for food yet.');
  await game.shot('factory-full');
});

test('a large shop shows which products have arrived after reload', { tag: '@town' }, async ({ game, page }) => {
  await loadProductionTown({ game, page }, [
    [13, 240, 395], [5, 332, 452], [9, 440, 410],
    [1, 160, 452], [1, 110, 452], [1, 200, 452], [0, 476, 441],
  ]);
  await page.mouse.click(688, 393);
  await expect(page.locator('.bp-flow')).toContainText('1 of 3 products supplied');
  await expect(page.locator('.bp-products .supplied')).toHaveText('✓ Food');
  await expect(page.locator('.bp-need').filter({ hasText: 'Steel' })).toContainText('steel mill');
  await expect(page.locator('.bp-need').filter({ hasText: 'Copper goods' })).toContainText('copper factory');
  await expect(page.locator('.bp-need').filter({ hasText: 'Food' })).toContainText('last load');
  await game.shot('shop-orders');
});

test('plan a bus line, adjust service and remove it', { tag: '@town' }, async ({ game, page }) => {
  await loadProductionTown({ game, page }, [[0, 155, 411], [6, 410, 411]]);
  const panel = page.locator('#bus-panel');
  const press = name => panel.getByRole('button', { name, exact: true }).click();
  await page.locator('button[data-tool="bus"]').click();
  await expect(panel.getByText('Start line')).toBeDisabled();
  await page.mouse.click(420, 351);
  await page.mouse.move(805, 351);
  await expect(page.locator('#note')).toContainText('3 commuters in reach');
  await page.mouse.click(805, 351);
  await expect(panel.getByText('Start line')).toBeEnabled();
  await page.keyboard.press('Escape');
  await expect(panel.getByText('Start line')).toBeDisabled();
  await page.mouse.click(805, 351);
  await expect(panel.locator('.bus-summary')).toContainText('3 gain access');
  await game.shot('bus-draft');
  await press('Start line');
  await expect(panel.getByText('Bus 3', {exact: true})).toBeVisible();
  await game.shot('bus-line');
  await press('Edit line');
  await press('Remove stop 2');
  await page.mouse.click(615, 351);
  await expect(panel.locator('.bus-change')).toContainText('3 lose access');
  await game.settle();
  await game.shot('bus-draft-access');
  await press('Cancel');
  await press('Edit line');
  await press('Remove bus');
  await press('Save changes');
  await expect(panel.getByText('Bus 3', {exact: true})).toHaveCount(0);
  await page.setViewportSize({ width: 390, height: 844 });
  await press('Stops');
  await press('Go to stop 1');
  await game.shot('bus-mobile');
  await press('Delete line');
  await press('Confirm deletion');
  await expect(panel.getByText('Start line')).toBeDisabled();
  await press('Close buses');
  await expect(panel).toBeHidden();
});

test('a bus line in Millbrook shows real riders after loading', { tag: '@town' }, async ({ game, page }) => {
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-5.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  const stops = new Float32Array([...sim.bus_stop(51, -182, 35), ...sim.bus_stop(51, 75, 35)]);
  sim.set_bus_line(0, stops, 3, 10);
  for (let i = 0; i < 2400; i++) sim.step();
  sim.label_bus_line(1, 'Copper Works', 0);
  const addLine = (name, colour, points) => {
    const stops = points.flatMap(([x, y]) => [...sim.bus_stop(x, y, 35)]);
    const id = sim.set_bus_line(0, new Float32Array(stops), 2, 10);
    sim.label_bus_line(id, name, colour);
  };
  addLine('Westside', 1, [[-150, -163], [-130, 47]]);
  addLine('Market Street', 2, [[-40, -220], [-40, 0], [-40, 130]]);
  // Save during an actual ride. Spacing departures across the round
  // trip changes which bus has passengers at any particular tick.
  for (let i = 0; i < 2400; i++) {
    sim.step();
    if (i % 10) continue;
    const line = JSON.parse(sim.bus_lines())[0];
    if (line.completed && line.buses.some(bus => bus.moving && bus.load)) break;
  }
  town.game = Buffer.from(sim.save()).toString('base64');
  town.camera = { x: 0, y: -55, zoom: 1.4 };
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), JSON.stringify(town));
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#pause').click();
  await page.keyboard.press('KeyY');
  const metrics = page.locator('#bus-panel .ui-metrics b');
  await expect(metrics.first()).not.toHaveText('0');
  await expect(metrics.last()).not.toHaveText('0');
  await game.settle();
  await game.shot('bus-millbrook');
  const panel = page.locator('#bus-panel');
  const solo = panel.getByLabel('Show only selected line');
  const selected = panel.locator('.line-pick[aria-pressed=true]');
  await solo.click();
  await page.mouse.click(585, 360);
  await expect(selected).toContainText('Copper Works');
  await solo.click();
  await page.mouse.click(585, 360);
  await expect(selected).toContainText('Market Street');
});

test('bus line manager compares routes and keeps copied settings independent', { tag: '@town' }, async ({ game, page }) => {
  await loadProductionTown({ game, page }, [[0, 155, 411], [6, 410, 411]]);
  const panel = page.locator('#bus-panel');
  const press = name => panel.getByRole('button', { name, exact: true }).click();
  await page.keyboard.press('KeyY');
  await panel.getByLabel('Line name').fill('West End');
  await press('Blue');
  await page.mouse.click(420, 351);
  await page.mouse.click(805, 351);
  await press('Start line');
  await press('Copy line');
  await expect(panel.locator('.bus-summary')).toContainText('All 3 already have access');
  await panel.getByLabel('Line name').fill('Central');
  await press('Remove bus');
  await press('Insert after stop 1');
  await page.mouse.click(630, 351);
  await expect(panel.getByLabel('Go to stop 3')).toBeVisible();
  await press('Start line');
  const rows = panel.locator('.line-pick');
  await expect(rows).toHaveCount(2);
  await press('Sort by fleet');
  await expect(rows.first()).toContainText('West End');
  await press('Sort by fleet');
  await expect(rows.first()).toContainText('Central');
  await press('Pause line');
  await press('Confirm pause');
  await expect(rows.first()).toContainText('Paused');
  await press('Resume line');
  await press('Stops');
  await expect(panel.getByLabel('Go to stop 2')).toBeVisible();
  await press('Show on map');
  await press('Performance');
  const performance = page.locator('#bus-performance');
  await expect(performance).toBeVisible();
  await expectStatsWindow(page, performance);
  await expect(performance).toContainText('Boardings');
  await expect(panel).toContainText('Round trip');
  await game.shot('line-manager');
  await performance.getByRole('button', { name: 'Close bus performance' }).click();
  await expect(panel.getByRole('button', { name: 'Performance' })).toBeFocused();
  await rows.filter({ hasText: 'West End' }).click();
  await press('Fleet');
  await expect(panel.getByText('Bus 3', {exact: true})).toBeVisible();
  await press('Edit line');
  await expect(panel.getByLabel('Line name')).toHaveValue('West End');
  await expect(panel.getByRole('button', { name: 'Blue' })).toHaveAttribute('aria-pressed', 'true');
  await press('Cancel');
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(panel.getByRole('heading', { name: 'Line manager' })).toBeVisible();
  await game.settle();
  await press('Show on map');
  await game.shot('line-manager-phone');
  await press('Delete line');
  await press('Confirm deletion');
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText('Central');
});

test('Look previews a roadside shelter and opens its stop, even off the road', { tag: '@town' }, async ({ game, page }) => {
  const sim = new Sim();
  sim.unlock_everything();
  sim.set_free_build(true);
  street(sim, 75, 520);
  sim.set_bus_line(0, new Float32Array([160, 425, 300, 425]), 1, 10);
  const stop = JSON.parse(sim.bus_stops())[1];
  sim.rename_bus_stop(stop.id, 'Orchard Lane');
  const save = JSON.stringify({
    map: 'hamlet', camera: { x: 300, y: 425, zoom: 18 },
    people: 0, game: Buffer.from(sim.save()).toString('base64'),
  });
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), save);
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#pause').click();
  const panel = page.locator('#bus-panel');
  const tip = page.locator('#map-tip');
  // The bench is on the pavement, well outside the line tool's snap radius.
  await page.mouse.move(640, 273);
  await expect(tip).toContainText('Orchard Lane');
  await expect(page.locator("canvas[data-tool='look']")).toHaveCSS('cursor', 'pointer');
  await expect(tip).toContainText('Line 1');
  await expect(tip).toContainText('0 waiting');
  await expect(panel).toBeHidden();
  await game.shot('shelter-hover');
  await page.mouse.move(640, 358);
  await expect(tip).toHaveAttribute('data-kind', 'road');
  await page.mouse.click(640, 273);
  await expect(panel.getByLabel('Stop name')).toHaveValue('Orchard Lane');
  await expect(panel.locator('.station-pick[aria-pressed=true]')).toContainText('Orchard Lane');
  await game.shot('shelter-selected');
  await panel.getByRole('button', { name: 'Done' }).click();
  await panel.getByRole('button', { name: '+ New line' }).click();
  await page.mouse.click(640, 273);
  await expect(panel.getByLabel('Go to stop 1')).toContainText('Orchard Lane');
});

test('bus lines share a named stop placed before either route', {tag: '@town'}, async ({game,page}) => {
  await loadProductionTown({ game, page }, [[0, 155, 411], [6, 410, 411]]);
  const panel = page.locator('#bus-panel');
  const press = name => panel.getByRole('button', { name, exact: true }).click();
  await page.keyboard.press('KeyY');
  await press('Bus stops');
  await page.mouse.click(615, 351);
  await panel.getByLabel('Stop name').fill('Central Square');
  await press('Rename');
  await press('New line');
  await page.mouse.click(420, 351);
  await page.mouse.click(618, 354);
  await press('Start line');
  await press('+ New line');
  await page.mouse.click(612, 350);
  await page.mouse.click(805, 351);
  await expect(panel).toContainText('3 via transfer');
  await expect(panel.locator('.bus-summary')).toContainText('3 gain access');
  await press('Start line');
  await press('Stops');
  await expect(panel.locator('.line-itinerary')).toContainText('Central Square');
  await expect(panel.locator('.line-itinerary')).toContainText('Line 1');
  await game.settle();
  await game.shot('bus-connection');
  await press('Bus stops');
  await expect(panel.locator('.station-pick')).toHaveCount(3);
  await page.mouse.click(615,351);
  await expect(panel.getByLabel('Stop name')).toHaveValue('Central Square');
  await expect(panel.getByText('Remove stop')).toBeDisabled();
  await game.settle();
  await game.shot('bus-stations');
  await page.setViewportSize({width:390,height:844});
  await game.settle();
  await panel.locator('.station-pick').filter({ hasText: 'Central Square' }).click();
  await game.settle();
  await game.shot('bus-stations-phone');
  await press('Done');
  await press('Delete line');
  await press('Confirm deletion');
  await press('Bus stops');
  await expect(panel.locator('.station-pick')).toHaveCount(3);
  await panel.locator('.station-pick').filter({ hasText: 'Stop 3' }).click();
  await press('Remove stop');
  await expect(panel.locator('.station-pick')).toHaveCount(2);
  await press('Start here');
  await expect(panel.getByLabel('Go to stop 1')).toContainText('Central Square');
  await press('Bus stops');
  await panel.locator('.station-pick').filter({hasText:'Stop 2'}).click();
  await press('Add to line');
  await expect(panel.getByLabel('Go to stop 2')).toContainText('Stop 2');
  await press('Cancel');
  await expect(panel.locator('.line-pick')).toHaveCount(1);
});
