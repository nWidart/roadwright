import { test, expect } from './fixtures.mjs';
import { hamlet } from '../test/hamlet.mjs';

// Use the player's default from fresh storage, independently of the
// north-up hamlet helpers. Centre on the small office at six pixels per metre.
test('pick a roof, turn and tilt the town, then return to the same map', { tag: '@town' }, async ({ page }) => {
  const sim = hamlet('branch');
  const town = { map: 'hamlet', people: 15, game: Buffer.from(sim.save()).toString('base64'),
    camera: { x: 365, y: 442, zoom: 6 } };
  sim.free();
  const problems = [];
  page.on('pageerror', e => problems.push(e.message));
  page.on('console', m => {
    if (['warning', 'error'].includes(m.type()) && !m.location().url.endsWith('favicon.ico')) problems.push(m.text());
  });
  await page.addInitScript(town => {
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.town', JSON.stringify(town));
  }, town);
  await page.goto('/?play');
  const mode = page.locator('#view-mode');
  await expect(mode).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#clock-day')).not.toBeEmpty();
  // This roof is over 20 metres from the ground point behind it.
  await page.mouse.move(640, 280);
  await expect(page.locator('#map-tip')).toContainText(/office/i);
  await page.mouse.click(640, 280);
  await expect(page.locator('#building-panel')).toContainText(/office/i);
  await page.keyboard.press('Escape');
  if (process.env.ROADWRIGHT_SHOTS) {
    await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/isometric-office.png' });
  }
  const orientation = () => page.evaluate(() => JSON.parse(localStorage.getItem('roadwright.view')));
  await page.keyboard.down('Meta');
  await page.mouse.click(640, 280);
  await expect.poll(async () => (await orientation())?.angle).toBeCloseTo(Math.PI / 2);
  await expect(page.locator('#building-panel')).toBeHidden();
  await page.keyboard.up('Meta');
  await page.keyboard.press('Comma');
  await expect.poll(async () => (await orientation()).angle).toBeCloseTo(Math.PI / 4);
  await page.locator('#turn-right').click();
  await expect.poll(async () => (await orientation())?.angle).toBeCloseTo(Math.PI / 2);
  await page.keyboard.press('Comma');
  await expect.poll(async () => (await orientation()).angle).toBeCloseTo(Math.PI / 4);
  await page.mouse.click(640, 280);
  await expect(page.locator('#building-panel')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.mouse.move(550, 360);
  await page.mouse.down({ button: 'middle' });
  await page.mouse.move(820, 420, { steps: 6 });
  await page.mouse.up({ button: 'middle' });
  const turned = await orientation();
  expect(turned.angle).toBeGreaterThan(2);
  expect(turned.elevation).toBeGreaterThan(0.8);
  await mode.click();
  await expect(mode).toHaveAttribute('aria-pressed', 'false');
  await mode.click();
  expect(await orientation()).toEqual(turned);
  await page.keyboard.down('Shift');
  await page.mouse.move(600, 350);
  await page.mouse.down({ button: 'right' });
  await page.mouse.move(450, 320, { steps: 4 });
  await page.mouse.up({ button: 'right' });
  await page.keyboard.up('Shift');
  const shifted = await orientation();
  expect(shifted.angle).toBeLessThan(turned.angle);
  await page.keyboard.down('Meta');
  await page.mouse.down();
  await page.mouse.move(350, 340, { steps: 5 });
  await page.mouse.up();
  await page.keyboard.up('Meta');
  const dragged = await orientation();
  expect(dragged.angle).toBeLessThan(shifted.angle);
  expect(dragged.elevation).toBeGreaterThan(shifted.elevation);
  await expect(page.locator('#building-panel')).toBeHidden();
  expect(problems).toEqual([]);
});

test('draw a road in a rotated view and find it from above', { tag: '@town' }, async ({ page, game, map }) => {
  await game.commandOnce('free on');
  await map.focus(220, 480, -1050);
  await page.locator('#view-mode').click();
  await page.locator('#turn-right').click();
  await page.waitForFunction(() => JSON.parse(localStorage.getItem('roadwright.view')).angle > 1.56);
  await game.frames();
  // At 90 degrees, a vertical stroke builds an east-west street.
  const x = map.width / 2, y = 70 + map.room / 2;
  await page.keyboard.press('KeyR');
  await page.mouse.click(x - 60, y - 70);
  await page.mouse.click(x - 60, y + 70);
  await page.keyboard.press('KeyV');
  await page.locator('#view-mode').click();
  await page.mouse.move(x + 75, y + 60);
  await expect(page.locator('#map-tip')).toHaveAttribute('data-kind', 'road');
  await page.locator('#view-mode').click();
  await page.mouse.move(x - 60, y + 40);
  await expect(page.locator('#map-tip')).toHaveAttribute('data-kind', 'road');
  await game.shot('isometric-road');
});
