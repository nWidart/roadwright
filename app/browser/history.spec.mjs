import { test, expect } from './fixtures.mjs';
import { NARROW, PHONE } from './browser.mjs';

test.use({ hasTouch: true });

test('repeat undo and redo at the same touch points', { tag: '@town' }, async ({ game, page, map }) => {
  await map.frame();
  await page.keyboard.press('r');
  await map.click(90, 425);
  await map.click(260, 425);
  await map.click(460, 425);
  const undo = page.locator('#undo');
  const redo = page.locator('#redo');
  await expect(undo).toHaveAttribute('aria-disabled', 'false');
  for (const screen of [NARROW, PHONE, { ...PHONE, width: 780, height: 400 }]) {
    await game.size(screen);
    // On small phones swipe to the end of the strip once, before measuring.
    await redo.scrollIntoViewIfNeeded();
    await game.settle();
    if (screen === PHONE) await game.shot('history-built');
    const before = await Promise.all([undo.boundingBox(), redo.boundingBox()]);
    for (const [index, button] of [undo, redo].entries()) {
      const { x, y, width, height } = before[index];
      expect(Math.min(width, height)).toBeGreaterThanOrEqual(44);
      for (let tap = 0; tap < 2; tap++) {
        await expect(button).toHaveAttribute('aria-disabled', 'false');
        await page.touchscreen.tap(x + width / 2, y + height / 2);
        await game.settle();
        if (screen === PHONE && index === 0 && tap === 0) await game.shot('history-undone');
        expect(await Promise.all([undo.boundingBox(), redo.boundingBox()])).toEqual(before);
      }
      await expect(button).toHaveAttribute('aria-disabled', 'true');
    }
  }
});
