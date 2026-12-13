import { test, expect } from './fixtures.mjs';
import { full } from './saves.mjs';

test('the menu starts separate towns and resumes the last save', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('#new-game')).toBeVisible();
  await expect(page.locator('#continue')).toBeHidden();
  await expect(page.locator('canvas')).toHaveCount(0);
  await page.locator('#menu-settings').click();
  await page.getByRole('tab', { name: 'Keybindings' }).click();
  await page.locator('[data-bind=turnLeft]').click();
  await page.keyboard.press('F4');
  await page.locator('[data-bind=road]').click();
  await page.keyboard.press('q');
  await page.locator('#settings-close').click();
  for (const map of ['The first hamlet', 'River crossing']) {
    await page.locator('#new-game').click();
    await page.getByRole('link', { name: new RegExp(map) }).click();
    await expect(page.locator('#map-link')).toHaveText(map);
    await expect(page.locator('button[data-tool=road]')).toHaveAttribute('data-key', 'Q');
    await page.locator('#towns').click();
    await page.locator('#return-menu').click();
    await expect(page.locator('#continue')).toContainText(map);
    await expect(page.locator('#continue img')).toHaveAttribute('src', /^data:image/);
  }
  await page.locator('#continue').click();
  await expect(page.locator('#map-link')).toHaveText('River crossing');
  await page.locator('#towns').click();
  await page.evaluate(full);
  await page.locator('#return-menu').click();
  await expect(page.locator('#town-status')).toContainText('Could not save');
  await page.locator('#leave-unsaved').click();
  await page.locator('#town-cancel').click();
  await expect(page.locator('#return-menu')).toBeVisible();
  await page.locator('#return-menu').click();
  await page.locator('#leave-unsaved').click();
  await page.locator('#town-confirm').click();
  await page.locator('#load-game').click();
  await expect(page.locator('#town-list li')).toHaveCount(2);
  await page.getByRole('button', { name: 'Open The first hamlet' }).click();
  await expect(page.locator('#map-link')).toHaveText('The first hamlet');
});

test('a phone can save a sandbox to the menu and resume it in this tab', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 720 });
  await page.goto('/');
  await page.locator('#menu-settings').click();
  await page.locator('#sandbox-button').click();
  await page.locator('#sandbox-dialog button[value=yes]').click();
  await expect(page.locator('#glance-budget')).toHaveText('Free build');
  await page.locator('#towns').click();
  await page.locator('#return-menu').click();
  await expect(page.locator('#continue')).toBeHidden();
  await page.locator('#resume-sandbox').click();
  await expect(page.locator('#glance-budget')).toHaveText('Free build');
  await page.locator('#settings-button').click();
  await expect(page.locator('#sandbox-button')).toHaveText('Exit sandbox');
});

test('phone map actions stay clear of the mission', async ({ page, game }) => {
  for (const width of [320, 360, 400]) {
    await page.setViewportSize({ width, height: 720 });
    await game.settle();
    const actions = await page.locator('#overlays').boundingBox();
    const mission = await page.locator('#mission-card').boundingBox();
    expect(actions.y + actions.height).toBeLessThanOrEqual(mission.y);
    expect(actions.x + actions.width).toBeLessThanOrEqual(width);
    await page.keyboard.press('r');
    await page.locator('#overlay-button').click();
    await page.locator('#overlay-choices label').last().click({ trial: true });
    await page.locator('#overlay-button').click();
    await page.keyboard.press('v');
  }
});
