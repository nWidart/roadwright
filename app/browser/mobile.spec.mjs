import { test, expect } from '@playwright/test';

test.use({ hasTouch: true, isMobile: true, deviceScaleFactor: 3, viewport: { width: 390, height: 664 } });
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('roadwright-muted', '1'));
});

test('phone starts a new town and can draw and cancel without a keyboard', async ({ page }) => {
  await page.goto('/');
  await page.locator('#new-game').tap();
  await page.getByText('The first hamlet', { exact: true }).tap();
  await expect(page.locator('#clock-day')).toHaveText(/Day/);
  const canvas = page.locator('canvas[data-tool]');
  expect(await canvas.evaluate(el => el.width / innerWidth)).toBeLessThanOrEqual(2);
  await page.locator('button[data-tool=road]').tap();
  await page.locator('#aim').tap();
  const marker = page.locator('#aim-marker');
  await expect(marker).toBeInViewport();
  const budget = page.locator('#glance-budget');
  const before = await budget.textContent();
  await page.locator('#place').tap();
  await expect(page.locator('#note[data-refused]')).toBeHidden();
  await page.touchscreen.tap(244, 310);
  await expect(page.locator('#note')).toContainText('$');
  await expect(budget).toHaveText(before);
  await page.locator('#place').tap();
  await expect(budget).not.toHaveText(before);
  await expect(page.locator('#note[data-refused]')).toBeHidden();
  await page.locator('#step-back').tap();
  await expect(canvas).toHaveAttribute('data-tool', 'road');
  await page.locator('#step-back').tap();
  await expect(canvas).toHaveAttribute('data-tool', 'look');
  await expect(marker).toBeHidden();
});

test('short landscape leaves room for the map and road controls', async ({ page }) => {
  await page.setViewportSize({ width: 844, height: 390 });
  await page.goto('/?map=hamlet');
  await page.locator('button[data-tool=road]').tap();
  const dock = page.locator('#dock');
  expect((await dock.boundingBox()).y).toBeGreaterThan(220);
  await page.locator('#tool-options').tap();
  await expect(page.locator('#road-groups')).toBeInViewport();
  await page.locator('#tool-options').tap();
  await page.locator('#aim').tap();
  await page.setViewportSize({ width: 320, height: 568 });
  await expect(page.locator('#place')).toBeInViewport({ ratio: 1 });
  await expect(page.locator('#aim-marker')).toBeInViewport({ ratio: 1 });
});

test('a failed game download gives the player a way back', async ({ page }) => {
  await page.route('**/*.wasm', route => route.abort());
  await page.goto('/?map=hamlet');
  await expect(page.locator('#startup')).toContainText('Could not start');
  await page.locator('#startup').getByText('Main menu').click();
  await expect(page.locator('#new-game')).toBeVisible();
});

test('installed game opens the menu and a new town offline', async ({ page, context }) => {
  await page.goto('/');
  await expect(page.locator('link[rel=manifest]')).toHaveCount(1);
  await expect(page.locator('#offline-ready')).toBeVisible();
  await context.setOffline(true);
  await page.reload();
  await page.locator('#new-game').tap();
  await page.locator('#fresh-map').tap();
  await expect(page.locator('#clock-day')).toHaveText(/Day/);
  await expect(page.locator('canvas[data-tool]')).toBeVisible();
  await page.locator('#towns').tap();
  await page.locator('#return-menu').tap();
  await page.locator('#continue').tap();
  await expect(page.locator('#clock-day')).toHaveText(/Day/);
  await expect(page.locator('#keep-note')).toBeHidden();
});

test('an interrupted startup offers a lighter retry before loading the town again', async ({ page }) => {
  await page.goto('/');
  await page.evaluate(() => sessionStorage.setItem('roadwright.starting', '1'));
  await page.goto('/?map=hamlet');
  await expect(page.locator('#simple-map')).toBeVisible();
  await expect(page.locator('canvas[data-tool]')).toHaveCount(0);
  await page.locator('#simple-map').tap();
  await expect(page.locator('#clock-day')).toHaveText(/Day/);
  expect(await page.locator('canvas[data-tool]').evaluate(canvas => !!canvas.getContext('2d'))).toBe(true);
  await expect(page.locator('#zoom-in')).toBeVisible();
  await expect(page.locator('#camera-controls')).toBeHidden();
});

test('a failed WebGL allocation falls back to a playable 2D map', async ({ page }) => {
  await page.addInitScript(() => {
    const getContext = HTMLCanvasElement.prototype.getContext;
    window.refusedContexts = 0;
    HTMLCanvasElement.prototype.getContext = function (type, options) {
      // Allow the small feature probe but reject the real renderer.
      if (type.startsWith('webgl') && options && 'antialias' in options) {
        window.refusedContexts++;
        return null;
      }
      return getContext.apply(this, arguments);
    };
  });
  await page.goto('/?map=hamlet');
  await expect(page.locator('#clock-day')).toHaveText(/Day/);
  expect(await page.evaluate(() => window.refusedContexts)).toBeGreaterThan(0);
  expect(await page.locator('canvas[data-tool]').evaluate(canvas => !!canvas.getContext('2d'))).toBe(true);
  await page.locator('button[data-tool=road]').tap();
  await expect(page.locator('#aim')).toBeVisible();
});
