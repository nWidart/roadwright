import { readFileSync } from 'node:fs';
import { test, expect } from './fixtures.mjs';
import { Sim } from '../test/hamlet.mjs';

async function millbrook(game, page) {
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-5.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  const stops = new Float32Array([...sim.bus_stop(51, -182, 35), ...sim.bus_stop(51, 75, 35)]);
  sim.set_bus_line(0, stops, 3, 10);
  town.game = Buffer.from(sim.save()).toString('base64');
  town.camera = { x: 0, y: -55, zoom: 1.4 };
  sim.free();
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), JSON.stringify(town));
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#pause').click();
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-choices').getByText('Bus demand').click();
  await page.locator('#overlay-button').click();
}

test('bus demand responds to service edits with the town paused', { tag: '@town' }, async ({ game, page }) => {
  await millbrook(game, page);
  const key = page.locator('#overlay-key');
  const direct = key.getByRole('button', { name: /Direct/ });
  await expect(direct.locator('strong')).not.toHaveText('0');
  await expect(key).toContainText('Neighbourhoods');
  const workers = await key.locator('#overlay-total').textContent();
  await game.shot('demand');
  await game.wheelAt({ x: 620, y: 310 }, -600);
  await expect(key).toContainText('Buildings');
  await expect(key.locator('#overlay-total')).toHaveText(workers);
  await game.shot('demand-street');
  await game.wheelAt({ x: 620, y: 310 }, 600);
  await expect(key).toContainText('Neighbourhoods');
  await key.getByText('Commuting now').click();
  await expect(key.getByRole('button', { name: /On bus/ }).locator('strong')).toHaveText('0');
  await key.getByText('Estimated reach').click();
  await direct.click();
  await key.getByText('Find next').click();
  await expect(key).toContainText('Corridor 1');
  await game.shot('demand-corridor');
  await key.getByText('Find next').click();
  await expect(key).toContainText('Corridor 2');
  await page.keyboard.press('KeyY');
  const panel = page.locator('#bus-panel');
  await panel.getByText('Pause line').click();
  await panel.getByText('Confirm pause').click();
  await expect(direct.locator('strong')).toHaveText('0');
  await expect(key.getByText('No matches')).toBeDisabled();
  await panel.getByText('Resume line').click();
  await expect(direct.locator('strong')).not.toHaveText('0');
  await game.shot('demand-buses');
  await page.setViewportSize({ width: 390, height: 844 });
  await game.settle();
  await game.shot('demand-phone');
  await page.locator('#overlay-button').click();
  await expect(key).toBeVisible();
  expect(await key.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await game.shot('demand-phone-menu');
  await key.getByText('Find next').click();
  await expect(page.locator('#overlay-menu')).toBeHidden();
  await expect(panel).toBeVisible();
  await game.shot('demand-phone-focus');
});

test('bus demand survives filters and camera movement', { tag: '@town' }, async ({ game, page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'gpu', { value: undefined });
    const getContext = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function(type, ...args) {
      return type.includes('webgl') ? null : getContext.call(this, type, ...args);
    };
  });
  await millbrook(game, page);
  const canvas = page.locator('canvas[data-tool]');
  expect(await canvas.evaluate(el => !!el.getContext('2d'))).toBe(true);
  // The field between homes and jobs is empty until a corridor is selected.
  const redArc = () => canvas.evaluate(el => {
    const copy = new OffscreenCanvas(el.width, el.height).getContext('2d', { willReadFrequently: true });
    copy.drawImage(el, 0, 0);
    const { data } = copy.getImageData(el.width * 0.3, el.height * 0.46, el.width * 0.4, el.height * 0.09);
    for (let i = 0; i < data.length; i += 4) {
      if (data[i] === 255 && data[i + 1] === 102 && data[i + 2] === 94) return true;
    }
    return false;
  });
  await game.frames();
  expect(await redArc()).toBe(false);
  await page.locator('#overlay-bands').getByText('No link').click();
  await game.frames();
  expect(await redArc()).toBe(false);
  await page.locator('#overlay-next').click();
  await game.rightDrag({ x: 600, y: 380 }, { x: 630, y: 390 });
  await game.wheelAt({ x: 600, y: 380 }, -100);
  await game.frames();
  expect(await redArc()).toBe(true);
  await game.shot('demand-canvas');
  await page.locator('#overlay-all').click();
  await game.frames();
  expect(await redArc()).toBe(false);
  await page.locator('#overlay-off').click();
  await game.frames();
  expect(await redArc()).toBe(false);
});

test('Look shows reach and live travel for the same building', { tag: '@town' }, async ({ game, page }) => {
  await millbrook(game, page);
  await page.mouse.move(711, 234);
  await expect(page.locator('#map-tip')).toContainText('Bus reach');
  await game.shot('demand-tip');
  await page.mouse.click(711, 234);
  const panel = page.locator('#building-panel');
  await expect(panel).toContainText('Estimated bus reach');
  await expect(panel).toContainText('Commuting now');
  const move = panel.getByRole('button', { name: 'Move this building' });
  await expect(move.locator('svg')).toBeVisible();
  await expect(move).toHaveText('');
  await game.shot('demand-building');
  for (const width of [1024, 1280, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    const overlay = await page.locator('#overlay-panel').boundingBox();
    const building = await panel.boundingBox();
    expect(building.width).toBe(overlay.width);
    expect(building.x).toBe(overlay.x);
    const icon = await move.boundingBox(), close = await panel.locator('.bp-close').boundingBox();
    const demolish = await panel.getByRole('button', { name: 'Demolish this building' }).boundingBox();
    expect(demolish.y).toBe(icon.y);
    expect(demolish.x + demolish.width).toBeCloseTo(icon.x);
    expect(icon.y).toBe(close.y);
    expect(icon.x + icon.width).toBeCloseTo(close.x);
  }
  await page.locator('#overlay-off').click();
  await expect(panel).not.toContainText('Estimated bus reach');
});

test('a large town keeps every worker in the key', { tag: '@town' }, async ({ game, page }) => {
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-100.json', import.meta.url)));
  await page.evaluate(json => localStorage.setItem('roadwright.town', json), JSON.stringify(town));
  await game.reloads(() => page.goto('/?play'));
  await page.locator('#pause').click();
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-choices').getByText('Bus demand').click();
  await page.locator('#overlay-button').click();
  const total = page.locator('#overlay-total');
  await expect(total).toContainText('workers');
  expect(Number((await total.textContent()).replace(/\D/g, ''))).toBeGreaterThan(4000);
  await game.shot('demand-large');
  await page.getByText('Commuting now', { exact: true }).click();
  await expect(page.locator('#overlay-bands').getByRole('button', { name: /Driving/ }).locator('strong')).not.toHaveText('0');
  await game.shot('demand-live');
  await page.locator('#overlay-bands').getByText('Driving').click();
  await page.locator('#overlay-next').click();
  await expect(page.locator('#demand-detail')).toContainText('Corridor 1');
  await game.settle();
  await game.shot('demand-live-focus');
});

test('statistics and a line draft open the same demand map without losing stops', { tag: '@town' }, async ({ game, page }) => {
  await millbrook(game, page);
  await page.locator('#overlay-off').click();
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-panel').getByText('Statistics').click();
  await page.locator('#statistics').getByRole('button', { name: 'Bus demand' }).click();
  await expect(page.locator('#statistics')).toBeHidden();
  const layer = page.locator('input[name=overlay][value=demand]');
  await expect(layer).toBeChecked();
  await page.locator('#overlay-button').click();
  await page.keyboard.press('KeyY');
  const panel = page.locator('#bus-panel');
  await panel.getByText('Edit line').click();
  const toggle = panel.getByRole('button', { name: 'Bus demand' });
  await expect(toggle).toHaveAttribute('aria-pressed', 'true');
  await toggle.click();
  await expect(layer).not.toBeChecked();
  await expect(toggle).toHaveAttribute('aria-pressed', 'false');
  await toggle.click();
  await expect(layer).toBeChecked();
  await expect(panel.getByLabel('Go to stop 2')).toBeVisible();
  await game.settle();
  const summary = panel.locator('.bus-summary');
  await expect(summary).toBeInViewport({ ratio: 1 });
  await expect(summary).toContainText('Coverage unchanged');
  await game.shot('demand-draft');
  await page.setViewportSize({ width: 320, height: 740 });
  await game.settle();
  await expect(summary).toBeInViewport({ ratio: 1 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await game.shot('demand-draft-phone');
  await panel.getByLabel('Remove stop 2').click();
  await expect(summary).toBeHidden();
});
