import { test, expect } from './fixtures.mjs';
import { hamlet, Sim, street } from '../test/hamlet.mjs';

async function openTown(page, sim, camera, view) {
  const town = { map: 'hamlet', people: 15, game: Buffer.from(sim.save()).toString('base64'), camera };
  sim.free();
  const problems = [];
  page.on('pageerror', e => problems.push(e.message));
  page.on('console', m => {
    if (['warning', 'error'].includes(m.type()) && !m.location().url.endsWith('favicon.ico')) problems.push(m.text());
  });
  await page.addInitScript(({ town, view }) => {
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.town', JSON.stringify(town));
    if (view) localStorage.setItem('roadwright.view', JSON.stringify(view));
  }, { town, view });
  await page.goto('/?play');
  await expect(page.locator('#clock-day')).not.toBeEmpty();
  return problems;
}

// Use the player's default from fresh storage, independently of the
// north-up hamlet helpers. Centre on the small office at six pixels per metre.
test('pick a roof, turn and tilt the town, then return to the same map', { tag: '@town' }, async ({ page }) => {
  const problems = await openTown(page, hamlet('branch'), { x: 365, y: 442, zoom: 6 });
  const mode = page.locator('#view-mode');
  await expect(mode).toHaveAttribute('aria-pressed', 'true');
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
  await page.keyboard.press('KeyQ');
  await expect.poll(async () => (await orientation())?.angle).toBeCloseTo(Math.PI / 4);
  await page.keyboard.press('KeyE');
  await expect.poll(async () => (await orientation())?.angle).toBeCloseTo(Math.PI / 2);
  await expect(page.locator('canvas[data-tool]')).toHaveAttribute('data-tool', 'look');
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

test('preview a building beside a 3D street and a ramp above it', { tag: '@town' }, async ({ page }) => {
  const sim = hamlet('two');
  sim.unlock_everything();
  sim.set_free_build(true);
  const lift = sim.level_height() * Math.cos(Math.PI / 5) * 6;
  const problems = await openTown(page, sim, { x: 298, y: 411, zoom: 6 }, { angle: 0, elevation: Math.PI / 5 });
  const shot = async name => {
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
    if (process.env.ROADWRIGHT_SHOTS) {
      await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/' + name + '.png' });
    }
  };
  await page.keyboard.press('KeyB');
  await page.mouse.move(640, 350);
  await expect(page.locator('#note')).toContainText('Small residential');
  await shot('ghost-home');
  await page.mouse.click(640, 350);
  await page.mouse.move(643, 352);
  await expect(page.locator('#note')).toContainText('already');
  await shot('ghost-occupied');
  await page.keyboard.press('KeyR');
  await page.mouse.click(400, 221);
  await page.keyboard.press('PageUp');
  await page.mouse.move(925, 300, { steps: 8 });
  await expect(page.locator('#note')).toHaveAttribute('data-level', '1');
  await shot('ghost-ramp');
  await page.mouse.click(925, 300);
  await page.keyboard.press('KeyV');
  // The deck stands one level above the ground under the line drawn.
  await page.mouse.move(890, 295 - lift);
  await expect(page.locator('#map-tip')).toHaveAttribute('data-kind', 'road');
  await shot('finished-ramp');
  expect(problems).toEqual([]);
});

test('click the upright stop sign above its kerb to remove it', { tag: '@town' }, async ({ page }) => {
  const sim = hamlet('branch');
  sim.unlock_everything();
  sim.set_free_build(true);
  const [node, road] = sim.approach_at(265, 415, 6);
  sim.set_sign(node, road, 2);
  const [, x, y] = sim.junction_controls();
  const zoom = 24, elevation = 0.72;
  const problems = await openTown(page, sim, { x: 265, y: 425, zoom }, { angle: 0, elevation });
  await page.keyboard.press('KeyJ');
  await page.keyboard.press('Digit3');
  const { width, height } = page.viewportSize();
  const left = width / 2 + (x - 265) * zoom;
  const top = height / 2 + ((y - 425) * Math.sin(elevation) - 3.1 * Math.cos(elevation)) * zoom;
  await page.mouse.move(left, top);
  await expect(page.locator('#note')).toContainText('Take down the stop sign');
  await page.mouse.click(left, top);
  await page.mouse.move(width / 2, height / 2 - 10 * zoom * Math.sin(elevation));
  await expect(page.locator('#note')).toContainText('Put up a stop sign');
  expect(problems).toEqual([]);
});

test('a rotated shelter can be inspected and reused from its roof', { tag: '@town' }, async ({ page }) => {
  const sim = hamlet('two');
  sim.unlock_everything();
  sim.set_free_build(true);
  const id = sim.place_bus_stop(280, 425);
  sim.rename_bus_stop(id, 'Station Square');
  const [{ kerb: [x,y], along: [u,v] }] = JSON.parse(sim.bus_shelters());
  const zoom = 25, elevation = 0.53, angle = 0.55;
  const problems = await openTown(page, sim, { x: x + 1.9 * v, y: y - 1.9 * u, zoom }, { angle, elevation });
  const { width, height } = page.viewportSize();
  const roof = [width / 2, height / 2 - 3 * zoom * Math.cos(elevation)];
  await page.mouse.move(...roof);
  await expect(page.locator('#map-tip')).toContainText('Station Square');
  if (process.env.ROADWRIGHT_SHOTS) {
    await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/shelter-3d.png' });
  }
  await page.mouse.click(...roof);
  const panel = page.locator('#bus-panel');
  await expect(panel.getByLabel('Stop name')).toHaveValue('Station Square');
  await panel.getByRole('button', { name: 'Done' }).click();
  await expect(panel.getByRole('heading', { name: 'New bus line' })).toBeVisible();
  await page.mouse.click(...roof);
  await expect(panel.getByLabel('Go to stop 1')).toContainText('Station Square');
  expect(problems).toEqual([]);
});

test('Look picks a bus by its roof at the lowest camera angle', { tag: '@town' }, async ({ page }) => {
  const sim = new Sim();
  sim.unlock_everything();
  sim.set_free_build(true);
  street(sim, 75, 520);
  sim.set_bus_line(0, Float32Array.of(160, 425, 390, 425), 1, 10);
  for (let i = 0; i < 50; i++) sim.step();
  const [{ buses: [{ pos: [x, y] }] }] = JSON.parse(sim.bus_lines());
  const elevation = 0.44, angle = 0.36, zoom = 36;
  await page.addInitScript(() => { window.roadwrightPace = 0.01; });
  const problems = await openTown(page, sim, { x: x - 5, y, zoom }, { angle, elevation });
  const { width, height } = page.viewportSize();
  if (process.env.ROADWRIGHT_SHOTS) {
    await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/city-bus.png' });
  }
  await page.mouse.click(width / 2, height / 2 - 3 * zoom * Math.cos(elevation));
  await expect(page.locator('#inspector-name')).toContainText('Bus 1');
  await expect(page.locator('#inspector-text')).toContainText('Next stop');
  expect(problems).toEqual([]);
});

test('a bus saved at a stop stays on screen and selected through departure', { tag: '@town' }, async ({page}) => {
  const sim = new Sim();
  sim.unlock_everything();
  sim.set_free_build(true);
  street(sim, 75, 520);
  sim.set_bus_line(0, Float32Array.of(400, 425, 260, 425, 120, 425), 1, 10);
  sim.step();
  for (let i = 0; i < 500 && sim.vehicle_count(); i++) sim.step();
  expect(sim.vehicle_count()).toBe(0);
  expect(sim.draw_count()).toBe(1);
  const elevation = 0.52, angle = -0.5, zoom = 34;
  await page.addInitScript(() => { window.roadwrightPace = 0; });
  const problems = await openTown(page, sim, { x: 265, y: 422.83, zoom }, { angle, elevation });
  const { width, height } = page.viewportSize();
  if (process.env.ROADWRIGHT_SHOTS) {
    await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/boarding.png' });
  }
  await page.mouse.click(width / 2, height / 2 - 3 * zoom * Math.cos(elevation));
  const inspector = page.locator('#inspector');
  await expect(inspector).toContainText('Bus 1');
  await expect(inspector).toContainText('Next stop 3');
  await page.evaluate(() => { window.roadwrightPace = 8; });
  await expect(inspector).toContainText('Next stop 2', { timeout: 10000 });
  expect(problems).toEqual([]);
});

test('river ripples move during play and hold still on pause or reduced motion', { tag: '@town' }, async ({ page }) => {
  const sim = new Sim();
  sim.unlock_everything();
  sim.set_free_build(true);
  sim.set_road_lanes(3, 3);
  for (const x of [-270, -70]) sim.road_click(x, 375, 3, false, true, 70 / 3.6);
  sim.road_stop();
  expect(sim.bridges().length).toBeGreaterThan(0);
  const problems = await openTown(page, sim, { x: -173, y: 375, zoom: 12 }, { angle: 0, elevation: 0.7 });
  // Only the water downstream of the bridge, away from moving controls.
  const sample = () => page.screenshot({ clip: { x: 660, y: 510, width: 65, height: 65 } });
  const first = await sample();
  await expect.poll(async () => first.equals(await sample())).toBe(false);
  if (process.env.ROADWRIGHT_SHOTS) {
    await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/river-bridge.png' });
  }
  const pause = page.locator('#pause');
  await pause.click();
  const paused = await sample();
  expect(paused.equals(await sample())).toBe(true);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await pause.click();
  await expect(pause).toHaveAttribute('aria-pressed', 'false');
  // Pausing greys the whole canvas. Compare two frames after resuming.
  const reduced = await sample();
  expect(reduced.equals(await sample())).toBe(true);
  expect(problems).toEqual([]);
});

for (const zoom of [4, 12]) {
  test(`a tilted road preview and first click agree on a raised end at zoom ${zoom}`, { tag: '@town' }, async ({ page }) => {
    const sim = new Sim();
    sim.unlock_everything();
    sim.set_free_build(true);
    sim.set_road_level(1);
    street(sim, 150, 300);
    sim.set_road_level(1);
    street(sim, 332, 450);
    const height = sim.level_height();
    const elevation = 0.44;
    const problems = await openTown(page, sim, { x: 300, y: 425, zoom }, { angle: 0, elevation });
    await page.keyboard.press('KeyR');
    const levels = page.locator('input[name=road-level]');
    await expect(levels.nth(0)).toBeChecked();
    const screen = page.viewportSize();
    const x = screen.width / 2 - zoom, y = screen.height / 2 - height * Math.cos(elevation) * zoom;
    await page.mouse.move(x, y);
    await expect(page.locator('#note')).toContainText('Level 1');
    await page.mouse.click(x, y);
    await expect(levels.nth(1)).toBeChecked();
    const end = screen.width / 2 + 33 * zoom;
    await page.mouse.move(end, y);
    await expect(page.locator('#note')).toContainText('Level 1');
    if (process.env.ROADWRIGHT_SHOTS) {
      await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/raised-ends-' + zoom + '.png' });
    }
    await page.mouse.click(end, y);
    await expect(page.locator('#announce')).toHaveText('Road built');
    await page.keyboard.press('KeyK');
    await page.mouse.move(x - 10 * zoom, y);
    await expect(page.locator('#note')).toContainText('Choose a ground road.');
    await page.mouse.move(x, y - 100);
    await expect(page.locator('#note')).not.toHaveAttribute('data-refused');
    expect(problems).toEqual([]);
  });
}

for (const [name, camera, view] of [
  ['ridgeline', { x: -220, y: -170, zoom: 1.8 }, { angle: 0.35, elevation: 0.8 }],
  ['woodland', { x: -287, y: 440, zoom: 7 }, { angle: 0, elevation: 0.6 }],
  ['meadow', { x: -55, y: -165, zoom: 5 }, { flat: true }],
]) {
  test(`countryside from the ${name}`, async ({ page }) => {
    const sim = new Sim();
    sim.unlock_everything();
    sim.set_free_build(true);
    street(sim, -120, 55, -130);
    street(sim, -350, -200, 465);
    const problems = await openTown(page, sim, camera, view);
    await expect(page.locator('#view-mode')).toHaveAttribute('aria-pressed', String(!view.flat));
    if (process.env.ROADWRIGHT_SHOTS) {
      await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/' + name + '.png' });
    }
    expect(problems).toEqual([]);
  });
}

for (const elevation of [0.44, 1.25]) {
  test(`tilted street ruler and price at elevation ${elevation}`, { tag: '@town' }, async ({ page }) => {
    const sim = new Sim();
    sim.unlock_everything();
    const zoom = 4;
    const dy = 36 / (zoom * Math.sin(elevation));
    street(sim, 315, 420, 425 + dy);
    const problems = await openTown(page, sim, { x: 300, y: 425, zoom }, { angle: 0, elevation });
    await page.keyboard.press('KeyR');
    const { width, height } = page.viewportSize();
    const x = width / 2, y = Math.floor(height / 2);
    const shot = async name => {
      if (process.env.ROADWRIGHT_VIDEO) await page.waitForTimeout(2500);
      if (process.env.ROADWRIGHT_SHOTS) {
        await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/street-' + name + '-' + Math.round(100 * elevation) + '.png' });
      }
    };
    await page.mouse.click(x - 400, y - 64);
    await page.mouse.move(x, y, { steps: 24 });
    const note = page.locator('#note');
    await expect(note).toContainText(elevation === 0.44 ? '107 m' : '101 m');
    await shot('preview');
    // The ink outline of the start ring should span 16 pixels on both axes.
    const ring = await page.screenshot({ clip: { x: x - 410, y: y - 74, width: 20, height: 20 } });
    const [wide, high] = await page.evaluate(async data => {
      const image = new Image();
      image.src = 'data:image/png;base64,' + data;
      await image.decode();
      const ctx = new OffscreenCanvas(20, 20).getContext('2d');
      ctx.drawImage(image, 0, 0);
      const pixels = ctx.getImageData(0, 0, 20, 20).data;
      const xs = new Set(), ys = new Set();
      for (let i = 0; i < 400; i++) {
        if (pixels[i * 4 + 1] > 105) continue;
        xs.add(i % 20);
        ys.add(Math.floor(i / 20));
      }
      return [xs.size, ys.size];
    }, ring.toString('base64'));
    expect(wide).toBeGreaterThanOrEqual(15);
    expect(Math.abs(wide - high)).toBeLessThanOrEqual(1);
    const box = await note.boundingBox();
    expect(box.x + box.width < x + 36 || box.y + box.height < y + 22 || box.y > y + 50).toBe(true);
    await page.mouse.move(x + 61, y + 36, { steps: 10 });
    await expect(note).toContainText('Connected');
    await shot('snap');
    await page.mouse.click(x + 61, y + 36);
    await expect(page.locator('#announce')).toHaveText('Road built');
    await page.keyboard.press('Escape');
    await page.mouse.move(x, y - 110);
    await shot('built');
    expect(problems).toEqual([]);
  });
}
