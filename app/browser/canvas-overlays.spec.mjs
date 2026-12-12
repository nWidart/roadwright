import { test, expect } from './fixtures.mjs';
import { launchOptions } from './browser.mjs';
import { layers } from '../src/map/overlay-bands.ts';

test.use({ launchOptions: { ...launchOptions, args: ['--mute-audio', '--disable-webgl'] } });

test('traffic overlays survive camera movement in Canvas 2D', { tag: '@town' }, async ({ game, page }) => {
  // Exercise the fallback used when neither hardware renderer is available.
  await page.addInitScript(() => Object.defineProperty(navigator, 'gpu', { value: undefined }));
  await game.reloads(() => page.goto('/?scenario=peak'));
  await page.locator('#pause').click();
  const canvas = page.locator('canvas[data-tool]');
  expect(await canvas.evaluate(el => !!el.getContext('2d'))).toBe(true);
  const painted = color => canvas.evaluate((el, color) => {
    const copy = new OffscreenCanvas(el.width, el.height).getContext('2d', { willReadFrequently: true });
    copy.drawImage(el, 0, 0);
    const { data } = copy.getImageData(0, 0, el.width, el.height);
    for (let i = 0; i < data.length; i += 4) {
      if ((data[i] << 16 | data[i + 1] << 8 | data[i + 2]) === color) return true;
    }
    return false;
  }, color);
  await page.locator('#overlay-button').click();
  for (const layer of ['traffic', 'congestion', 'usage']) {
    await page.locator(`#overlay-choices label:has(input[value="${layer}"])`).click();
    await game.frames();
    await game.rightDrag({ x: 600, y: 380 }, { x: 630, y: 390 });
    await game.frames();
    await game.wheelAt({ x: 600, y: 380 }, -100);
    await game.frames();
    expect(game.problems).toEqual([]);
    const color = layers[layer].bands[0].color;
    expect(await painted(color), layer).toBe(true);
    await page.locator('#overlay-bands button').last().click();
    await game.frames();
    expect(await painted(color), layer).toBe(false);
    await page.locator('#overlay-all').click();
    await game.frames();
    expect(await painted(color), layer).toBe(true);
    await game.shot('canvas-' + layer);
  }
});
