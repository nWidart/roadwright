import { test, expect } from './fixtures.mjs';
import { readFileSync } from 'node:fs';
import { Sim, initSync } from '../src/pkg/sim_wasm.js';
import { saves } from './saves.mjs';
import { builder } from '../../tools/landscape/layout.mjs';

test(
  'town borders, markets and nested districts can be drawn and edited without changing roads',
  { tag: '@town' },
  async ({ game, page }) => {
    await game.commandOnce('playtest 5');
    await page.getByRole('button', { name: 'Start playtest' }).click();
    const launch = page.getByRole('toolbar', { name: 'Tools' }).getByRole('button', { name: 'Towns & districts' });
    const pins = page.locator('#town-pins span');
    await expect(pins).toHaveCount(0);
    await launch.click({ timeout: 3000 });
    const dialog = page.getByRole('dialog', { name: 'Towns & districts' });
    const clock = page.locator('#clock-time');
    const at = await clock.textContent();
    const press = (name) => dialog.getByRole('button', { name, exact: true }).click();
    const paint = async (x, y, toX, toY) => {
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(toX, toY, { steps: 8 });
      await page.mouse.up();
    };
    await expect(dialog).toContainText('Borders do not build homes or create jobs');
    await expect(dialog).not.toContainText('Plan a second town');
    await game.shot('areas-empty');
    await press('New town');
    await expect(dialog.getByRole('button', { name: 'Save town' })).toBeDisabled();
    await paint(345, 132, 345, 562);
    await dialog.getByLabel('Name', { exact: true }).fill('Westfield');
    await dialog.getByLabel('Speciality').selectOption('1');
    await press('Erase');
    await paint(345, 132, 345, 562);
    await press('Undo stroke');
    await press('Save town');
    await expect(dialog).toContainText('Food market');
    await expect(dialog).not.toContainText('Plan a second town');
    await game.shot('second-town');
    await press('New town');
    await press('Small');
    await paint(345, 210, 345, 510);
    await expect(dialog.getByRole('button', { name: 'Save town' })).toBeDisabled();
    await press('Box');
    await paint(430, 85, 805, 645);
    await dialog.getByLabel('Name', { exact: true }).fill('Eastbank');
    await press('Save town');
    const region = dialog.getByRole('group', { name: 'Regional report' });
    await expect(dialog).not.toContainText('Plan a second town');
    await expect(region).toContainText('Westfield');
    await expect(region).toContainText('Food market');
    await region.getByRole('button', { name: 'Show Westfield', exact: true }).click();
    await expect(dialog.getByLabel('Selected area')).toHaveValue('1');
    await region.getByRole('button', { name: /^Eastbank/ }).click();
    await press('Fit');
    await expect(dialog).toContainText('Arrivals count completed trips');
    await expect(dialog).toContainText('Shop visits by bus');
    await dialog.locator('table').scrollIntoViewIfNeeded();
    await game.shot('region-links');
    await press('New district');
    await press('Small');
    await paint(579, 230, 591, 425);
    await dialog.getByLabel('Name', { exact: true }).fill('Old Quarter');
    await game.shot('areas-draw');
    await press('Save district');
    await expect(dialog).toContainText('Old Quarter');
    await expect(clock).toHaveText(at);
    await press('Close towns and districts');
    await expect(launch).toBeFocused();
    await expect(pins).toHaveText(['Westfield', 'Eastbank']);
    await expect(pins.first()).toBeVisible();
    await expect(pins.first()).toHaveCSS('pointer-events', 'none');
    await game.shot('town-pins');
    await game.reloads(() => page.reload());
    await expect(pins).toHaveText(['Westfield', 'Eastbank']);
    await game.wheelAt({ x: 640, y: 315 }, 1800);
    await game.settle();
    const [west, east] = await pins.evaluateAll(labels => labels.map(label => label.getBoundingClientRect()));
    expect(west.right).toBeGreaterThan(east.left);
    expect(west.bottom).toBeLessThan(east.top);
    await game.shot('town-pins-zoomed-out');
    await launch.click();
    await expect(dialog).toContainText('Old Quarter');
    await dialog.getByLabel('Selected area').selectOption({ label: 'Eastbank' });
    for (const width of [1440, 1280, 1024, 390, 320]) {
      await page.setViewportSize({ width, height: width < 400 ? 844 : 768 });
      await game.settle();
      expect(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
      await game.shot('areas-' + width);
    }
    await press('Edit');
    await press('Remove');
    await press('Cancel');
    await expect(dialog).toContainText('Old Quarter');
    await press('Edit');
    await press('Remove');
    await press('Remove area');
    await expect(dialog).not.toContainText('Old Quarter');
    await expect(dialog).toContainText('Westfield');
    await press('Edit');
    await dialog.getByLabel('Name', { exact: true }).fill('West Bay');
    await press('Save town');
    await press('Close towns and districts');
    await expect(pins).toHaveText(['West Bay']);
    await launch.scrollIntoViewIfNeeded();
    await expect(launch).toBeInViewport();
    await game.shot('town-pins-mobile');
    await launch.click();
    await expect(dialog.getByLabel('Selected area')).toContainText('West Bay');
  },
);

test('paint and erase a box in 3D while zoomed out, then cancel an edit', { tag: '@town' }, async ({ game, page }) => {
  await game.commandOnce('playtest 25');
  await game.reloads(() => page.getByRole('button', { name: 'Start playtest' }).click());
  await page.locator('#view-mode').click();
  await expect(page.locator('#view-mode')).toHaveAttribute('aria-pressed', 'true');
  // Millwater opens on one neighbourhood. Frame the whole town before testing pin rotation.
  await game.wheelAt({ x: 640, y: 315 }, 1800);
  await game.settle();
  await page.locator('#open-areas').click();
  const dialog = page.locator('#areas');
  const press = (name) => dialog.getByRole('button', { name, exact: true }).click();
  await press('New town');
  await press('Zoom out');
  await press('Box');
  async function box(capture = false) {
    await page.mouse.move(438, 185);
    await page.mouse.down();
    await page.mouse.move(410, 395, { steps: 5 });
    await expect(dialog).toContainText(/\d+ × \d+ m/);
    if (capture) await game.shot('areas-sizing-3d');
    await page.mouse.up();
    await expect(dialog).toContainText('Drag a box');
  }
  await box(true);
  await dialog.getByLabel('Name', { exact: true }).fill('Millwater');
  await expect(dialog.locator('.ui-metrics b').first()).toHaveText(/^[1-9][0-9]+$/);
  await game.shot('areas-box-3d');
  await press('Erase');
  await box();
  await expect(dialog.getByRole('button', { name: 'Save town' })).toBeDisabled();
  await press('Undo stroke');
  await press('Save town');
  await game.shot('region-dense');
  await press('Edit');
  await press('Large');
  await page.mouse.move(430, 325);
  await page.mouse.down();
  await page.mouse.move(630, 414, { steps: 5 });
  await page.mouse.up();
  await expect(dialog.getByRole('button', { name: 'Undo stroke' })).toBeEnabled();
  await game.shot('areas-brush-3d');
  await page.keyboard.press('Escape');
  await expect(dialog.getByLabel('Selected area')).toContainText('Millwater');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  const pin = page.locator('#town-pins').getByText('Millwater');
  await expect(pin).toBeVisible();
  const start = await pin.boundingBox();
  await game.shot('town-pins-3d');
  await page.locator('#turn-right').click();
  await expect.poll(async () => Math.abs((await pin.boundingBox()).x - start.x)).toBeGreaterThan(10);
  await expect(page.locator('#view-mode')).toHaveAttribute('aria-pressed', 'true');
});

test('focus a supplied shop without painting a town', { tag: '@town' }, async ({ game, page }) => {
  initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
  const map = 3733755443;
  const sim = Sim.generated(map);
  sim.set_generated_play(true);
  try {
    builder(sim, map, { roads: 0, buildings: 0, refusedSites: 0, tiles: 0 }).develop(1);
    for (let i = 0; i < 12000 && !sim.delivery_count(); i++) sim.step();
    expect(JSON.parse(sim.area_report()).plan).toContain('Food market');
    await game.reloads(() => page.goto('/?seed=1'));
    await saves(page).clear();
    await page.evaluate(json => localStorage.setItem('roadwright.town', json), JSON.stringify({
      map, camera: null, people: sim.glance()[0], game: Buffer.from(sim.save()).toString('base64'),
    }));
  } finally {
    sim.free();
  }
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#open-areas').click();
  const dialog = page.locator('#areas');
  await dialog.getByRole('button', { name: 'Show blue ring' }).click();
  await expect(dialog).toContainText('game minutes there and back');
  await expect(dialog.getByLabel('Selected area')).toHaveCount(0);
  await game.shot('regional-opportunity');
});
