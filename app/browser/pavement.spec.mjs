import { test, expect } from './fixtures.mjs';
import { Sim } from '../test/hamlet.mjs';

// The same divided highway and camera on both revisions. The shallow
// manual ramps separate beyond the junction's turn.
test('follow ramp paint across a divided highway', { tag: '@pavement' }, async ({ page }) => {
  const sim = new Sim();
  sim.unlock_everything();
  sim.set_free_build(true);
  function segment(a, b, speed) {
    sim.road_click(...a, 5, true, false, speed);
    const built = sim.road_click(...b, 5, true, false, speed);
    expect(built, sim.preview_note()).toBe(true);
    sim.road_stop();
  }
  sim.set_road_lanes(2, 0);
  sim.set_highway_pair(true);
  segment([-240, 390], [710, 390], 120 / 3.6);
  sim.set_highway_pair(false);
  sim.set_road_lanes(1, 0);
  sim.set_slip_lane(true);
  for (const entering of [false, true]) {
    const x = entering ? 380 : 100;
    sim.set_road_flipped(entering);
    segment([x, 402.5], [x + (entering ? -120 : 120), 417.5], 50 / 3.6);
    const edges = sim.ramp_edges();
    const u = entering ? 100 : 380;
    let built = false;
    for (let i = 0; i < edges.length; i += 3 + edges[i] * 2) {
      if (edges[i + 4] !== 377.5) continue;
      const line = Float32Array.of(u, 377.5, u + (entering ? 120 : -120), 330);
      if (sim.guided_ramp(edges[i + 1], line, 5, entering, true)) {
        built = true;
        break;
      }
    }
    expect(built, sim.preview_note()).toBe(true);
  }
  sim.set_road_flipped(false);
  sim.set_road_lanes(1, 1);
  sim.set_road_level(1);
  segment([240, 260], [240, 540], 50 / 3.6);
  const camera = { x: 240, y: 390, zoom: 1.15 };
  const town = { map: 'hamlet', people: 15, game: Buffer.from(sim.save()).toString('base64'), camera };
  sim.free();
  await page.addInitScript(town => {
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.view', '{"flat":true}');
    localStorage.setItem('roadwright.town', JSON.stringify(town));
  }, town);
  await page.goto('/?play');
  await expect(page.locator('#clock-day')).not.toBeEmpty();
  async function shot(name) {
    await page.mouse.move(20, 560);
    await page.waitForTimeout(450);
    if (process.env.ROADWRIGHT_SHOTS) {
      await page.screenshot({ path: process.env.ROADWRIGHT_OUTPUT + '/' + name + '.png' });
      if (process.env.ROADWRIGHT_VIDEO) await page.waitForTimeout(1100);
    }
  }
  await shot('divided');
  await page.mouse.move(640, 358);
  await page.mouse.wheel(0, -690);
  await shot('crossing');
  await page.mouse.move(185, 358);
  await page.mouse.wheel(0, -550);
  await shot('west');
  await page.mouse.move(185, 358);
  await page.mouse.wheel(0, 550);
  await page.waitForTimeout(300);
  await page.mouse.move(1095, 358);
  await page.mouse.wheel(0, -550);
  await shot('east');
  await page.mouse.move(1095, 358);
  await page.mouse.wheel(0, 550);
  await page.waitForTimeout(300);
  await page.mouse.move(640, 358);
  await page.mouse.wheel(0, 690);
  await page.waitForTimeout(300);
  await page.mouse.move(64, 358);
  await page.mouse.wheel(0, -1070);
  await shot('tapers');
});
