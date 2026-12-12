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

test('compare readings at the same time and return to the live map', async ({ game, page }) => {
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

test('empty map and narrow screens keep the overlay controls reachable', async ({ game, page }) => {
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
    await expect(dialog).toContainText('No completed trips');
    await expect(dialog).toContainText('No residents');
    expect(await dialog.evaluate(fits)).toBe(true);
    await game.shot('empty-statistics-' + width);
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
