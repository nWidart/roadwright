import { test, expect } from './fixtures.mjs';
import { freeHamlet } from './hamlet.mjs';
import { roadGroup } from './town.mjs';

test.use({ viewport: { width: 1440, height: 1000 } });

test('Slip roads around a diagonal roundabout in one click', { tag: '@town' }, async ({ page, game, map }) => {
  const { click, move, TILE: { x, y } } = map;
  const { zoomTo, road } = await freeHamlet(page, game, map);
  await zoomTo(x, y, 1.15);
  await roadGroup(page, 'Two-way');
  await page.keyboard.press('Digit2');
  await road([[x - 165, y - 140, map.SHIFT], [x + 165, y + 140, map.SHIFT]]);
  await road([[x - 165, y + 140, map.SHIFT], [x + 165, y - 140, map.SHIFT]]);
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Digit3');
  await move(x, y);
  await expect.poll(game.chips).toContain('Roundabout here');
  await click(x, y);
  await roadGroup(page, 'One-way');
  await page.keyboard.press('Digit2');
  await expect(page.locator('#help')).toContainText('centre of a four-way roundabout');
  await zoomTo(x, y, 2.15);
  const previous = await page.locator('#announce').textContent();
  await map.drag([[x, y], [x + 50, y]]);
  await expect(page.locator('#announce')).toHaveText(previous);
  await page.keyboard.down(map.ALT);
  await move(x + 2, y + 1);
  expect(await game.chips()).not.toContain('4 slip roads');
  await page.keyboard.up(map.ALT);
  await move(x + 3, y + 1);
  await game.shot('roundabout-slips-preview');
  await expect.poll(game.chips).toContain('[4 slip roads]');
  await click(x, y);
  await expect(page.locator('#announce')).toHaveText('Roundabout slip roads built');
  await page.keyboard.press('KeyV');
  await move(x + 130, y + 5);
  await game.shot('roundabout-slips-built');
  await page.keyboard.press('Control+KeyZ');
  await roadGroup(page, 'One-way');
  await page.keyboard.press('Digit2');
  await move(x, y);
  await expect.poll(game.chips).toContain('[4 slip roads]');
  await page.keyboard.press('Control+Shift+KeyZ');
  await move(x + 2, y);
  await expect.poll(game.chips).toContain('already here');

  // Start with two opposite turns drawn by hand, at slightly different distances.
  await page.keyboard.press('Control+KeyZ');
  for (const [dx, dy] of [[97, 72], [-107, -80]]) {
    await click(x + dx, y + dy);
    await move(x + dx, y - dy);
    await expect.poll(game.chips).toContain('[Exit +1 lane] [Merge +1 lane]');
    await click(x + dx, y - dy);
  }
  await move(x, y);
  await expect.poll(game.chips).toContain('[2 slip roads]');
  await game.shot('roundabout-slips-complete-preview');
  await click(x, y);
  await move(x + 2, y);
  await expect.poll(game.chips).toContain('already here');
  await page.keyboard.press('Control+KeyZ');
  await move(x, y);
  await expect.poll(game.chips).toContain('[2 slip roads]');
});
