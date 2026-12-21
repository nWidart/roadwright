import { test, expect } from './fixtures.mjs';

test('a generated map lets players scout without a token', { tag: '@desktop' }, async ({ page, game }) => {
  await game.reloads(() => page.goto('/?seed=2'));
  await page.locator('#tiles-button').click();
  const pin = page.getByRole('button', { name: 'Scout map tile (1, 1)' });
  await pin.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Tile (1, 1)' });
  await expect(dialog).toContainText('Water');
  await expect(dialog).toContainText('Fertile land');
  await expect(dialog).toContainText('Mountain');
  await expect(dialog).toContainText('Copper mine');
  await expect(dialog).toContainText('needs a street');
  await expect(dialog.getByRole('button', { name: /Unlock/ })).toHaveCount(0);
  await game.shot('scout-tile');
  await page.keyboard.press('Escape');
  await expect(pin).toBeFocused();
});

test('the last purchase offers a focused alternative and a way back', { tag: '@desktop' }, async ({ page, game }) => {
  const { Sim, initSync, steps_per_day } = await import('../src/pkg/sim_wasm.js');
  const { readFileSync } = await import('node:fs');
  const { recover } = await import('../../tools/landscape/recovery.mjs');
  const { saves } = await import('./saves.mjs');
  initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
  const bytes = recover(Sim, steps_per_day(), false, false, true);
  await saves(page).clear();
  await page.evaluate(game => {
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.town', JSON.stringify({ map: 2, camera: null, game }));
  }, Buffer.from(bytes).toString('base64'));
  await game.reloads(() => page.goto('/?play'));
  const tiles = page.locator('#tiles-button');
  await tiles.click();
  const pin = page.getByRole('button', { name: 'Scout map tile (-1, 1)' });
  await pin.press('Enter');
  const dialog = page.locator('.land-survey');
  await expect(dialog).toContainText('copper mine');
  await game.shot('last-token');
  await dialog.getByRole('button', { name: 'Show tile (-1, -1)' }).click();
  await expect(page.getByRole('button', { name: 'Scout map tile (-1, -1)' })).toBeFocused();
  await pin.press('Enter');
  await dialog.getByRole('button', { name: /Unlock anyway/ }).click();
  await expect(page.locator('#tiles-badge')).toBeHidden();
  await expect(dialog).toContainText('Repay 1 token');
  await game.shot('land-advance');
  await dialog.getByRole('button', { name: 'Take land advance' }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('button', { name: 'Scout map tile (-1, -1)' })).toHaveCount(0);
  await expect(page.locator('.land-label')).toContainText('Copper mine');
  await game.shot('mine-site');
});
