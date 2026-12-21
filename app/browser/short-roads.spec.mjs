import { test, expect } from './fixtures.mjs';
import { freeHamlet } from './hamlet.mjs';

test('link a street to a roundabout and widen a short bend', { tag: '@short' }, async ({ page, game, map }) => {
  const { shot, chips, toolInHand } = game;
  const { camera, move, click, TILE: { x: tileX, y: tileY } } = map;
  const { zoomTo, road } = await freeHamlet(page, game, map);

  // A crossroads of streets made a roundabout, with a ring 25 m from its
  // middle, and a street from the south-east that stops as near the ring
  // as it may, 7 m off. A road that long was too short before.
  const out = Math.SQRT1_2;
  const [cx, cy] = [tileX - 26 * out, tileY - 26 * out];
  const away = (metres) => [cx + out * metres, cy + out * metres];
  const start = camera.zoom;
  await zoomTo(tileX, tileY, 2);
  await road([[cx - 50, cy], [cx + 50, cy]]);
  await road([[cx, cy - 50], [cx, cy + 50]]);
  // The usual roundabout, of one lane.
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Digit2');
  await move(cx, cy);
  await click(cx, cy);
  // Closer, the pointer reaches less far than the gap.
  await zoomTo(...away(36), 7);
  await road([away(45), away(32)]);
  if ((await toolInHand()) !== 'road') await page.keyboard.press('KeyR');
  await click(...away(32));
  await move(...away(25));
  await expect.poll(async () => Number((await chips()).match(/\[(\d+) m\]/)?.[1])).toBeLessThan(12);
  await expect(page.locator('#note')).not.toHaveAttribute('data-refused');
  await shot('short-1-link-preview');
  await click(...away(25));
  await page.keyboard.press('Escape');
  await zoomTo(...away(36), 5);
  await move(...away(40));
  await shot('short-2-link-built');
  await zoomTo(tileX, tileY, start);

  // A street east that bends round to the south through a corner of 19 m,
  // with a street from the north joining it where the bend starts. The
  // bend made an avenue.
  const [bx, by] = [tileX + 120, tileY];
  await zoomTo(bx, by, 4);
  await road([[bx - 40, by], [bx, by]]);
  await road([[bx, by], [bx + 12.1, by + 12.1], [bx + 12.1, by + 25]]);
  await road([[bx, by - 40], [bx, by]]);
  await zoomTo(bx, by, 8);
  if ((await toolInHand()) !== 'road') await page.keyboard.press('KeyR');
  await page.keyboard.press('KeyU');
  await page.keyboard.press('Digit5');
  await move(bx + 8.6, by + 3.5);
  await expect.poll(chips).toContain('1 road');
  await expect(page.locator('#note')).not.toHaveAttribute('data-refused');
  await shot('short-3-avenue-preview');
  await click(bx + 8.6, by + 3.5);
  await move(bx + 30, by - 20);
  await shot('short-4-avenue-built');
});

test('place a roundabout across a straight street drawn in pieces', { tag: '@short' }, async ({ page, game, map }) => {
  const { zoomTo, road } = await freeHamlet(page, game, map);
  const { x, y } = map.TILE;
  await zoomTo(x, y, 2);
  await road([[x - 65, y], [x + 30, y]]);
  await road([[x + 30, y], [x + 70, y]]);
  await road([[x, y - 60], [x, y + 60]]);
  await page.keyboard.press('KeyI');
  await page.keyboard.press('Digit2');
  await map.move(x, y);
  await expect.poll(game.chips).toContain('Roundabout here');
  await game.shot('joined-preview');
  await map.click(x, y);
  await page.keyboard.press('Escape');
  await game.shot('joined-built');
});
