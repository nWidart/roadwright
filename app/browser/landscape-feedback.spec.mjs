import { join } from 'node:path';
import { test, expect } from '@playwright/test';
import { Sim, speed } from '../test/hamlet.mjs';
import { marketTown, marketSave } from './market-town.mjs';

test.use({ viewport: { width: 1440, height: 900 }, reducedMotion: 'reduce' });

async function openTown(page, save) {
  await page.addInitScript(value => {
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.town', value);
  }, save);
  await page.goto('/?play');
}

async function shot(page, name) {
  if (process.env.ROADWRIGHT_SHOTS) {
    if (process.env.ROADWRIGHT_VIDEO) await page.waitForTimeout(1400);
    await page.screenshot({ path: join(process.env.ROADWRIGHT_OUTPUT, name + '.png') });
  }
}

test('Inspect letters, deliveries and services in a developed landscape', { tag: '@landscape' }, async ({ page }) => {
  const town = marketTown();
  const save = marketSave(town);
  const { operating } = JSON.parse(town.city_finances()).days.at(-1);
  town.free();
  await openTown(page, save);
  // This level has no new trips yet, but satisfaction already meets its target.
  const card = page.locator('#mission-card');
  await expect(card).toContainText('Waiting for trips');
  await expect(card).toContainText('each new building');
  await expect(card.locator('.m-row').filter({ hasText: 'building satisfaction' })).toContainText('Complete');
  await expect(page.locator('#budget')).toContainText('Operating result +$' + operating);
  const pin = page.locator('.letter-pin').first();
  await expect(pin).toBeVisible();
  await page.keyboard.press('KeyX');
  const canvas = page.locator('canvas[data-tool]');
  await expect(canvas).toHaveAttribute('data-tool', 'bulldoze');
  const { x, y, width, height } = await pin.boundingBox();
  await page.mouse.click(x + width / 2, y + height - 2);
  await expect(canvas).toHaveAttribute('data-tool', 'look');
  await expect(pin).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#inspector')).toBeVisible();
  await shot(page, 'landscape-letter');
  await page.keyboard.press('Escape');
  await page.locator('#view-mode').click();
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-choices').getByText('Logistics', { exact: true }).click();
  await page.locator('#overlay-button').click();
  const total = page.locator('#overlay-total');
  const allLinks = parseInt(await total.textContent());
  await page.mouse.click(830, 476);
  const panel = page.locator('#building-panel');
  await expect(page.locator('#overlay-title')).toContainText('Selected building');
  expect(parseInt(await total.textContent())).toBeLessThan(allLinks);
  await expect(panel).toContainText('Local shoppers');
  await expect(panel).toContainText('Food market open');
  const box = await panel.boundingBox();
  const legend = await page.locator('#overlay-panel').boundingBox();
  expect(box.y).toBeGreaterThanOrEqual(legend.y + legend.height - 1);
  expect(box.y + box.height).toBeLessThanOrEqual((await page.locator('#dock').boundingBox()).y);
  await shot(page, 'landscape-shop');
  await page.keyboard.press('Escape');
  await page.locator('#view-mode').click();
  await page.keyboard.press('KeyR');
  await page.locator('input[name="road-group"][value="2"]').locator('..').click();
  await expect(page.getByRole('button', { name: 'Exit', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Add exit' })).toBeVisible();
  await shot(page, 'landscape-highways');
  await page.locator('button[data-tool="bus"]').click();
  await page.getByRole('button', { name: 'Edit line' }).click();
  const estimate = page.locator('.bus-tip').filter({ hasText: 'Estimated wait' });
  await expect(estimate).toContainText('Reach counts possible commuters');
  await estimate.scrollIntoViewIfNeeded();
  await shot(page, 'landscape-buses');
});

test('Build stays open without silently choosing the next stack', { tag: '@landscape' }, async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('roadwright-muted', '1'));
  await page.goto('/?seed=3733755443');
  await page.locator('button[data-tool="road"]').click();
  await expect(page.locator('#road-levels')).toBeHidden();
  const busLane = page.locator('#road-modes label:has(input[value="buslane"])');
  await expect(busLane).toBeHidden();
  await page.mouse.click(660, 350);
  await page.mouse.click(840, 440);
  await expect(busLane).toBeVisible();
  await page.keyboard.press('KeyB');
  await page.locator('.deck-card[data-model="6"]').click();
  await page.mouse.click(742, 383);
  await expect(page.locator('#build-badge')).toHaveText('8');
  await expect(page.locator('#deck-tray')).toBeVisible();
  await expect(page.locator('.deck-card[aria-pressed=true]')).toHaveCount(0);
  await page.mouse.click(790, 406);
  await expect(page.locator('#build-badge')).toHaveText('8');
  await page.locator('.deck-card').first().click();
  await expect(page.locator('.deck-card[aria-pressed=true]')).toHaveCount(1);
});

test('A sharp junction explains the missing turn and lets the player connect it', { tag: '@landscape' }, async ({ page }) => {
  const town = Sim.generated(3733755443);
  town.set_generated_play(true);
  town.set_road_lanes(1, 1);
  for (const [x, y, a, b] of [[-90, 0, 180, 0], [-60, -49, 45, 0]]) {
    town.road_click(x, y, 4, false, true, speed);
    expect(town.road_click(a, b, 4, false, true, speed)).toBeTruthy();
    town.road_stop();
  }
  const [entry, exit] = town.junction_cut_off(town.junction_at(45, 0, 4));
  const save = marketSave(town);
  town.free();
  await openTown(page, save);
  await page.locator('button[data-tool="junction"]').click();
  await page.mouse.click(720, 450);
  const panel = page.locator('#junction-panel');
  await expect(panel.locator('.state')).toContainText('No automatic turn at 25°');
  await panel.locator(`[data-key="dot-${entry}"]`).click();
  const way = panel.locator(`[data-key="exit-${exit}"]`);
  await expect(way).toHaveAttribute('aria-checked', 'false');
  await shot(page, 'landscape-turn');
  await way.locator('.ring').click();
  await expect(way).toHaveAttribute('aria-checked', 'true');
  await expect(panel.locator('.state')).toContainText('Changed by you');
});
