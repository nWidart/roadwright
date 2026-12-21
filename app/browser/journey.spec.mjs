import { join } from 'node:path';
import { test, expect } from '@playwright/test';
import { builder } from '../../tools/landscape/layout.mjs';
import '../test/hamlet.mjs';
import { Sim } from '../src/pkg/sim_wasm.js';

const seed = 3733755443;
for (const [width, height, touch] of [[1440, 900, false], [1024, 700, false], [390, 780, true]]) {
  async function shot(page, info, name) {
    if (!process.env.ROADWRIGHT_SHOTS) return;
    const dir = process.env.ROADWRIGHT_OUTPUT;
    await page.screenshot({ path: dir ? join(dir, name + '-' + width + '.png') : info.outputPath(name + '.png') });
  }
  test.describe(`First journey at ${width}px`, () => {
    test.use({ viewport: { width, height }, hasTouch: touch, isMobile: touch, reducedMotion: 'reduce' });
    test('street help is optional and the mission details stay available', async ({ page }, info) => {
      await page.addInitScript(() => localStorage.setItem('roadwright-muted', '1'));
      await page.goto('/?seed=' + seed);
      const card = page.locator('#mission-card');
      const preview = card.getByRole('button', { name: 'Preview a street' });
      await expect(preview).toBeInViewport();
      const budget = page.locator('#glance-budget');
      const cash = await budget.textContent();
      if (touch) await preview.tap();
      else await preview.click();
      const hide = card.getByRole('button', { name: /350 m · \$350/ });
      await expect(hide).toBeInViewport();
      if (touch) await expect(page.locator('#road-snap')).toHaveText('Start a road here');
      await expect(budget).toHaveText(cash);
      await shot(page, info, 'street');
      await expect(page.locator('canvas[data-tool]')).toHaveAttribute('data-tool', 'road');
      if (width === 1440) {
        await page.mouse.click(660, 350);
        await page.mouse.click(840, 440);
        await expect(card).toContainText('Place a home');
        await expect(hide).toHaveCount(0);
        await page.keyboard.press('Escape');
      } else await hide.click();
      if (!await page.locator('#mission-goals').isVisible()) await page.locator('#mission-toggle').click();
      await card.locator('summary').click();
      await expect(card.getByText(/Satisfaction measures/)).toBeVisible();
    });

    test('a scheduled worker can be followed before the drive', async ({ page }, info) => {
      const sim = Sim.generated(seed);
      sim.set_generated_play(true);
      builder(sim, seed, { roads: 0, buildings: 0 }).develop(1);
      sim.step();
      const game = Buffer.from(sim.save()).toString('base64');
      sim.free();
      await page.addInitScript(json => {
        localStorage.setItem('roadwright-muted', '1');
        localStorage.setItem('roadwright.town', json);
      }, JSON.stringify({ map: seed, camera: null, people: 1, game }));
      await page.goto('/?play');
      const card = page.locator('#mission-card');
      await expect(card).toContainText('Shift starts');
      await expect(card.getByText('Run fast')).toBeInViewport();
      await shot(page, info, 'shift');
      const follow = card.getByRole('button', { name: 'Follow worker' });
      if (touch) await follow.tap();
      else await follow.click();
      await expect(page.locator('#follow')).toHaveAttribute('aria-pressed', 'true');
      if (width === 1440) {
        await page.locator('#inspector-close').click();
        await card.getByText('Run fast').click();
        await expect(page.locator('#pause')).toHaveAttribute('aria-pressed', 'false');
        await expect(card).toContainText('Arrived at work across two blocks', { timeout: 15000 });
        await expect(card.getByRole('button', { name: /Other buildings/ })).toBeVisible();
        await shot(page, info, 'arrival');
      }
    });
  });
}

test('the text hint alone leads to a first street without opening the preview', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.addInitScript(() => localStorage.setItem('roadwright-muted', '1'));
  await page.goto('/?seed=' + seed);
  const card = page.locator('#mission-card');
  await card.getByRole('button', { name: 'Draw a two-way street near striped soil' }).press('Enter');
  await expect(card.getByText('Preview a street')).toBeVisible();
  await page.mouse.click(660, 350);
  await page.mouse.click(840, 440);
  await expect(card).toContainText('Place a home beside the street');
  await expect(card.getByText('Preview a street')).toHaveCount(0);
});

test('seed 2 keeps the street hint when the proposed layout cannot fit', async ({ page }, info) => {
  await page.addInitScript(() => localStorage.setItem('roadwright-muted', '1'));
  await page.goto('/?seed=2');
  const card = page.locator('#mission-card');
  const preview = card.getByRole('button', { name: 'Preview a street' });
  await expect(preview).toBeVisible();
  const budget = page.locator('#glance-budget');
  const cash = await budget.textContent();
  await preview.click();
  await expect(card.getByText('No preview here.', { exact: false })).toBeVisible();
  await expect(card.getByText('Draw a two-way street near striped soil')).toBeInViewport();
  await expect(budget).toHaveText(cash);
  if (process.env.ROADWRIGHT_SHOTS) await page.screenshot({ path: info.outputPath('fallback.png') });
});
