import { test, expect } from './fixtures.mjs';
import { roadGroup } from './town.mjs';

// Two one-way roads drawn across each other at a shallow angle cross over,
// as in a diverging diamond: lights go up, and dashed lines guide each
// lane through the X.
test('a crossover drawn by hand gets lights and lane guides', { tag: '@interchanges' }, async ({ page, game, map }) => {
  const { commandOnce, chips, shot } = game;
  const { click: clickNow, move, focus, ALT } = map;
  // Slow enough to follow in a video.
  const click = async (...args) => {
    await clickNow(...args);
    if (process.env.ROADWRIGHT_VIDEO) await page.waitForTimeout(700);
  };
  await commandOnce('free on');
  // Close up, as a player builds one, clear of the panels.
  await focus(370, 390, -1350);
  await roadGroup(page, 'One-way');
  await page.keyboard.press('Digit4');
  // Each at 23 degrees to the east-west line, so they cross at 46.
  await click(300, 420, ALT);
  await move(440, 360, ALT);
  await shot('crossover-1-first');
  await click(440, 360, ALT);
  await page.keyboard.press('Escape');
  // The second is clicked onto the first: it cannot turn onto it, so it
  // goes on across from there, in one road, with no click to start again.
  await click(440, 420, ALT);
  await move(370, 390, ALT);
  await shot('crossover-2-onto');
  await click(370, 390, ALT);
  await expect(page.locator('#continuation'), 'the road goes on across').toBeVisible();
  await move(300, 360, ALT);
  await shot('crossover-3-across');
  await click(300, 360, ALT);
  await page.keyboard.press('Escape');
  // A third drawn across them too steeply to cross over: the preview says
  // how to make a crossover, and nothing is built.
  await click(403, 335, ALT);
  await move(408, 422, ALT);
  await shot('crossover-4-too-steep');
  await expect(page.locator('#note'), 'the note says how to cross over').toContainText('to make a crossover');
  if (process.env.ROADWRIGHT_VIDEO) await page.waitForTimeout(1500);
  await page.keyboard.press('Escape');
  await page.keyboard.press('KeyV');
  await move(370, 470);
  await shot('crossover-built', 600);
  // Close up: the two roads cross in an X, with dashed lines through it.
  await focus(370, 390, -500);
  await shot('crossover-close');
  await page.keyboard.press('KeyJ');
  await page.keyboard.press('Digit2');
  await move(370, 390);
  await expect.poll(chips, 'lights went up at the crossover').toContain('Change the lights');
  await shot('crossover-lights');
  await page.keyboard.press('Escape');
});
