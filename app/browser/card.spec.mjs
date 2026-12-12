import { test, expect } from './fixtures.mjs';

test('the day card waits while paused and expires after play resumes', { tag: '@card' }, async ({ page, game }) => {
  test.setTimeout(100_000);
  const card = page.locator('#day-card');
  const pause = page.locator('#pause');
  expect(await game.nextCard()).toBe(true);
  await page.mouse.move(640, 330);
  await pause.click();
  // Observe the card beyond its 15 seconds of unpaused life.
  await page.waitForTimeout(16_000);
  await expect(card).toBeVisible();
  await pause.click();
  await expect(card).toBeHidden({ timeout: 20_000 });
});

test('midnight replaces a day card held open by the pointer', { tag: '@card' }, async ({ page, game }) => {
  test.setTimeout(120_000);
  const card = page.locator('#day-card');
  const title = page.locator('#day-title');
  expect(await game.nextCard()).toBe(true);
  const first = await title.textContent();
  await card.hover();
  expect(await game.playUntil(`document.querySelector('#day-title').textContent !== ${JSON.stringify(first)}`, 60_000)).toBe(true);
  await expect(card).toBeVisible();
  await expect(title).not.toHaveText(first);
});
