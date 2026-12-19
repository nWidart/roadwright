import { readFileSync } from 'node:fs';
import { test, expect } from './fixtures.mjs';
import { Sim } from '../test/hamlet.mjs';
import { PHONE } from './browser.mjs';

test.use({ hasTouch: true });

test('review a traffic queue without editing the junction', async ({ game, page }) => {
  const overview = page.locator('#stats-button');
  const review = page.locator('#queue-review');
  await overview.click();
  await expect(review).toBeHidden();

  // Millbrook has a persistent queue on its third day in the progression study.
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-5.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  for (let step = 0; step < 4800; step++) sim.step();
  town.game = Buffer.from(sim.save()).toString('base64');
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), JSON.stringify(town));
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#pause').click();
  const budget = await game.budget();
  await overview.click();
  await expect(review).toContainText('waiting in one lane');
  await game.shot('traffic-queue');
  await review.getByText('Junction lanes').press('Enter');
  await expect(page.locator('#junction-panel .demand')).toContainText('Waiting');
  await expect(page.locator('#junction-name')).toBeFocused();
  await game.settle();
  await game.shot('traffic-lanes');
  await page.getByText('Improve junction').click();
  await expect(page.getByRole('button', { name: 'Add turn lanes' })).toBeVisible();
  await page.locator('#junction-panel').getByText('Add turn lanes').click();
  await expect(page.locator('#edit-preview')).toBeVisible();
  await game.shot('traffic-preview');
  await page.keyboard.press('Escape');
  await expect(page.locator('#edit-preview')).toBeHidden();
  await page.keyboard.press('Escape');
  await page.locator('button[data-tool=look]').click();
  await game.size(PHONE);
  await overview.tap();
  await expect(review).toBeVisible();
  await game.shot('traffic-phone');
  await review.getByRole('button', { name: 'Lane delay' }).tap();
  await expect(page.locator('input[name=overlay][value=traffic]')).toBeChecked();
  await expect(review).toBeHidden();
  await game.settle();
  await game.shot('traffic-delay');
  expect(await game.budget()).toBe(budget);
});
