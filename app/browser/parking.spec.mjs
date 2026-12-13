import { test, expect } from './fixtures.mjs';
import { buildLanes, pickBuilding } from './town.mjs';

test('occupied homes show the current headcount in Look and the building panel', { tag: '@town' }, async ({ page, game, map }) => {
  await buildLanes(page, game, map);
  await map.focus(215, 470, -250);
  await pickBuilding(page, game, 2);
  await map.click(268, 565);
  await pickBuilding(page, game, 0, 2);
  await map.click(187, 420);
  await page.keyboard.press('KeyV');
  expect(await game.playUntil(() => /[1-9]\d* (person|people)/.test(document.querySelector('#stats-button').textContent), 15000)).toBe(true);
  await page.locator('#pause').click();
  await map.focus(187, 420, -1470);
  await map.move(210, 430);
  await map.move(187, 420);
  const tip = page.locator('#map-tip');
  await expect(tip).toContainText(/[1-9]\d* here now/);
  const count = (await tip.textContent()).match(/\d+ here now/)[0];
  await map.click(187, 420);
  await expect(page.locator('.bp-summary')).toContainText(count);
  await game.shot('parking');
  await page.locator('.bp-close').click();
  await page.locator('#view-mode').click();
  // Turn towards the front so the roof does not hide the bays.
  for (let i = 0; i < 3; i++) {
    await page.locator('#turn-left').click();
    await game.settle();
  }
  await game.shot('parking-3d');
});
