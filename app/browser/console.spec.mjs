import { test, expect } from './fixtures.mjs';
import { saves } from '../../tools/saves.mjs';

test('console commands change milestones and the budget without selecting tools', { tag: '@town' }, async ({ page, game }) => {
  const panel = page.locator('#dev-console');
  await page.keyboard.press('Backquote');
  await expect(panel).toBeVisible();
  expect(await game.command('help')).toContain('unlock: Unlocks every road and building');
  await page.keyboard.press('KeyR');
  await expect(panel.locator('input')).toHaveValue('r');
  expect(await game.toolInHand()).toBe('look');
  await panel.locator('input').clear();

  expect(await game.command('unlock')).toBe('Everything is unlocked.');
  await expect(page.locator('#milestone')).toContainText('Everything is unlocked');
  const before = await game.budget();
  expect(await game.command('budget 1000')).toMatch(/^The crew has/);
  await expect.poll(game.budget).toBe(before + 1000);
  await game.command('free on');
  await expect(page.locator('#glance-budget')).toHaveText('Free build');
  expect(await game.command('budget lots')).toMatch(/^Say how many dollars/);
  await game.shot('console');
  await page.keyboard.press('Backquote');
  await expect(panel).toBeHidden();
});

test('restart forgets the saved hamlet and opens the requested map', { tag: '@town' }, async ({ page, game }) => {
  const files = saves(page);
  await page.keyboard.press('KeyR');
  await page.mouse.click(450, 150);
  await page.mouse.click(550, 150);
  await expect(page.locator('#announce')).toHaveText(/^Road built/);
  await page.keyboard.press('Escape');
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
    delete document.hidden;
  });
  await expect.poll(files.read).not.toBeNull();
  await expect(page.locator('#map-link')).toHaveText('The first hamlet');

  // Restart navigates while the console is still drawing its reply.
  await page.keyboard.press('Backquote');
  await page.keyboard.insertText('restart 3');
  await game.reloads(() => page.keyboard.press('Enter'));
  await expect(page).toHaveURL('/?seed=3');
  expect(await files.read()).toBeNull();
  await expect(page.locator('#map-link')).toHaveText('Map 3');
  await page.keyboard.press('Backquote');
  await expect(page.locator('#dev-console')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#dev-console')).toBeHidden();
});
