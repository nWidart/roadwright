import { test, expect } from './fixtures.mjs';
import { NARROW } from './browser.mjs';
import { reveal } from '../src/map/framing.ts';
import { buildLanes, pickBuilding, lane } from './town.mjs';

test.describe.configure({ timeout: 60_000 });

test('Look explains the active layer without changing the selected building', { tag: '@town' }, async ({ game, page, map }) => {
  await buildLanes(page, game, map);
  await page.locator('#pause').click();
  await pickBuilding(page, game, 0, 2);
  const home = lane(0.5);
  await map.click(...home);
  await page.keyboard.press('KeyV');
  const tip = page.locator('#map-tip');
  const layer = name => page.locator(`input[name=overlay][value="${name}"]`).evaluate(input => input.click());
  await map.move(210, 485);
  await map.move(...home);
  await expect(tip).toBeVisible();
  await expect(tip).toHaveAttribute('data-kind', 'building');
  await game.shot('hover-home');
  await layer('noise');
  await expect(tip).toContainText(/noise/i);
  await game.shot('hover-noise');
  await page.keyboard.press('KeyO');
  await expect(tip).toContainText(/air|pollution/i);
  await layer('access');
  await expect(tip).toContainText(/route|trip|access/i);
  await map.click(...home);
  await expect(tip).toBeHidden();
  const panel = page.locator('#building-panel');
  await expect(panel).toBeVisible();
  await expect(page.locator('#overlay-key')).toBeVisible();
  for (const open of [false, true]) {
    if (open) await page.locator('#overlay-button').click();
    const key = await page.locator('#overlay-panel').boundingBox();
    expect(key.y + key.height).toBeLessThan((await panel.boundingBox()).y);
    await game.shot(open ? 'layers-open' : 'layers-key');
  }
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-off').click();
  await expect(page.locator('#overlay-panel')).toBeHidden();
  await expect(panel).toBeVisible();
  await layer('access');
  await map.move(210, 485);
  await expect(tip).toHaveAttribute('data-kind', 'road');
  await expect(tip).toContainText('km/h');
  await layer('usage');
  await expect(tip).toContainText(/vehicle|empty/i);
  await game.shot('hover-use');
  await layer('traffic');
  await expect(tip).toContainText(/delay|lost|seconds/i);
  await page.keyboard.press('KeyO');
  await expect(tip).toContainText(/×|free flow/i);
  await map.move(275, 470);
  await expect(tip).toHaveAttribute('data-kind', 'junction');
  await expect(tip).toContainText(/waiting|queue/i);
  await game.shot('hover-junction');
  await game.rewritten();
  await expect(panel).toBeVisible();
  await page.mouse.down();
  await map.move(310, 490);
  await expect(tip).toBeHidden();
  await page.mouse.up();
});

test('holding a road previews it, tapping inspects it, and building suppresses tips', { tag: '@town' }, async ({ game, page, map }) => {
  await buildLanes(page, game, map);
  const tip = page.locator('#map-tip');
  const road = [210, 485];
  await map.rightDrag(map.at(...road), { x: 160, y: 380 });
  await game.size(NARROW);
  await map.touch('touchStart', [road]);
  await expect(tip).toBeInViewport({ ratio: 1 });
  await game.shot('hover-touch');
  await map.touch('touchEnd', []);
  await expect(tip).toBeHidden();
  await map.touch('touchStart', [road]);
  await expect(tip).toBeVisible();
  await map.touch('touchStart', [road, [245, 480]]);
  await expect(tip).toBeHidden();
  await map.touch('touchEnd', []);
  await expect(page.locator('#inspector')).toBeHidden();
  await map.touch('touchStart', [road]);
  await map.touch('touchEnd', []);
  const inspector = page.locator('#inspector');
  await expect(inspector).toBeVisible();
  // Opening the inspector pans the selected road out from behind the panel.
  const { x, y } = map.at(...road);
  const { panel, top, bottom } = await inspector.evaluate(el => ({
    panel: el.getBoundingClientRect().toJSON(),
    top: document.querySelector('#stats-button').getBoundingClientRect().bottom,
    bottom: document.querySelector('#dock').getBoundingClientRect().top,
  }));
  const [dx, dy] = reveal(x, y, panel, NARROW.width, top, bottom);
  map.camera.x += dx;
  map.camera.y += dy;
  await page.keyboard.press('Escape');
  await expect(inspector).toBeHidden();
  // Leave the road clear of the drawing controls that open next.
  await map.rightDrag(map.at(...road), { x: 160, y: 300 });
  await map.move(275, 470);
  await expect(tip).toBeVisible();
  await expect(tip).toHaveAttribute('data-kind', 'junction');
  await page.keyboard.press('KeyR');
  await expect(tip).toBeHidden();
  await map.move(...road);
  await expect(page.locator('canvas[data-tool="road"]:hover')).toBeVisible();
  await page.waitForTimeout(500);
  await expect(tip).toBeHidden();
});

test('map tooltip preference survives a reload', { tag: '@town' }, async ({ game, page, map }) => {
  await buildLanes(page, game, map);
  await page.locator('#settings-button').click();
  const setting = page.getByLabel('Show map tooltips');
  await expect(setting).toBeChecked();
  await setting.uncheck();
  await page.locator('#settings-close').click();
  await map.move(210, 485);
  await page.waitForTimeout(500);
  await expect(page.locator('#map-tip')).toBeHidden();
  await game.reloads(() => page.reload());
  await page.locator('#settings-button').click();
  await expect(setting).not.toBeChecked();
});

test('the logistics overlay explains a blocked farm while the key stays open', { tag: '@town' }, async ({ game, page }) => {
  await game.reloads(() => page.goto('/?scenario=freight'));
  await page.locator('#pause').click();
  // Bring the farm at (560, 345) out from under the overlay menu.
  const zoom = (717 - 70 - 150) / (320 + 200);
  const x = (1280 + 350) / 2 + (560 - 255) * zoom;
  const y = (717 - 80) / 2 + (345 - 410) * zoom;
  await game.rightDrag({ x, y }, { x: 620, y: 310 });
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-choices').getByText('Logistics').click();
  await page.mouse.move(620, 310);
  const tip = page.locator('#map-tip');
  await expect(tip).toBeVisible();
  await expect(tip).toContainText('Farm');
  await expect(tip).toContainText('Grain');
  await expect(tip).toContainText('Freight route blocked');
  await expect(page.locator('#overlay-key')).toBeVisible();
  await game.shot('hover-freight');
});
