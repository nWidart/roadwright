import { test, expect } from './fixtures.mjs';
import { freeHamlet } from './hamlet.mjs';

test('cut a street with dabs and undo a brush stroke across a crossroads', { tag: '@brush' }, async ({ page, game, map }) => {
  const { zoomTo, road } = await freeHamlet(page, game, map);
  const { move, click, TILE: { x: cx, y: cy } } = map;
  const caption = page.locator('#caption');
  const { chips, shot } = game;
  await zoomTo(cx, cy, 3);
  await road([[cx - 60, cy], [cx + 60, cy]]);
  await road([[cx, cy - 30], [cx, cy + 30]]);

  await page.keyboard.press('KeyX');
  await expect(caption).toHaveText(/^Piece/);
  await page.keyboard.press('KeyX');
  await expect(caption).toHaveText(/^Small brush/);

  await zoomTo(cx - 30, cy, 12);
  await move(cx - 30, cy);
  await expect.poll(chips).toContain('Remove 12 m of road');
  await shot('brush-1-dab-preview');
  await click(cx - 30, cy);
  await move(cx - 30, cy);
  await expect.poll(chips).not.toContain('Remove');

  // A second dab 13 m on leaves a metre of road between the two.
  await click(cx - 17, cy);
  await move(cx - 23.5, cy);
  await expect.poll(chips).toContain('Remove 1 m of road');
  await shot('brush-2-metre-preview');
  await click(cx - 23.5, cy);
  await move(cx - 23.5, cy);
  await expect.poll(chips).not.toContain('Remove');
  await move(cx - 20, cy - 10);
  await shot('brush-3-metre-gone');

  await page.keyboard.press('Digit3');
  await expect(caption).toHaveText(/^Large brush/);
  await zoomTo(cx, cy, 6);
  await move(cx - 15, cy - 15);
  await page.mouse.down();
  for (let d = -12; d <= 15; d += 3) await move(cx + d, cy + d);
  await expect.poll(chips).toMatch(/Remove \d+ m of road/);
  await shot('brush-4-stroke-preview');
  await page.mouse.up();
  await move(cx, cy);
  await expect.poll(chips).not.toContain('Remove');
  await move(cx + 40, cy);
  await expect.poll(chips).toContain('Remove');
  await move(cx + 30, cy - 30);
  await shot('brush-5-stroke-done');

  await page.keyboard.press('Control+KeyZ');
  await move(cx, cy);
  await expect.poll(chips).toContain('Remove');
  await shot('brush-6-undone');
  await page.keyboard.press('Escape');
});
