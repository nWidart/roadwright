import { test, expect } from './fixtures.mjs';
import { roadGroup } from './town.mjs';

// Two one-way roads drawn across each other at a shallow angle cross over,
// as in a diverging diamond: lights go up, and dashed lines guide each
// lane through the X.
test('a crossover drawn by hand gets lights and lane guides', { tag: '@interchanges' }, async ({ page, game, map }) => {
  const { commandOnce, chips, shot } = game;
  const { click, move, focus, ALT } = map;
  await commandOnce('free on');
  await roadGroup(page, 'One-way');
  await page.keyboard.press('Digit4');
  // Each at 23 degrees to the east-west line, so they cross at 46.
  await click(300, 420, ALT);
  await click(440, 360, ALT);
  await page.keyboard.press('Escape');
  await click(440, 420, ALT);
  await click(300, 360, ALT);
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyV');
  await focus(370, 390, -1700);
  await shot('crossover-built', 600);
  await page.keyboard.press('KeyJ');
  await page.keyboard.press('Digit2');
  await move(370, 390);
  await expect.poll(chips, 'lights went up at the crossover').toContain('Change the lights');
  await shot('crossover-lights');
  await page.keyboard.press('Escape');
});
