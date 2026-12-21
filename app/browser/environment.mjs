// Run with Node against the local WASM package. --synthetic supplies only the two environmental feeds.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import { createServer } from 'vite';
import { launchOptions, port } from './browser.mjs';

const synthetic = process.argv.includes('--synthetic');
const output = process.env.ROADWRIGHT_OUTPUT ?? '../target/environment';
await mkdir(output, { recursive: true });
const server = await createServer({
  root: fileURLToPath(new URL('../', import.meta.url)), configFile: false, envDir: false,
  optimizeDeps: { entries: ['src/main.ts'] },
  server: { host: '127.0.0.1', port, strictPort: true, hmr: false,
    fs: { allow: [fileURLToPath(new URL('../../', import.meta.url))] } },
  plugins: [{
    name: 'expose-test-scene',
    transform(code, id) {
      if (id.endsWith('/src/map/scene.ts')) return code.replace('const moodLayer =', 'const moodLayer = window.plotFills =');
      if (id.endsWith('/src/main.ts')) return code + '\nwindow.townTest = { sim, scene, view };';
    },
  }],
});
let browser;
try {
  await server.listen();
  browser = await chromium.launch(launchOptions);
  await check(false);
  await check(true);
  if (!synthetic) await developed();
} finally {
  await browser?.close();
  await server.close();
}

async function check(touch) {
  const page = await browser.newPage({ serviceWorkers: 'block', reducedMotion: 'reduce',
    hasTouch: touch, viewport: touch ? { width: 400, height: 780 } : { width: 1280, height: 720 } });
  page.setDefaultTimeout(15000);
  const errors = [];
  page.on('pageerror', e => { errors.push(e.message); console.error(e.message); });
  await page.addInitScript(() => localStorage.setItem('roadwright-muted', '1'));
  await page.goto(`http://127.0.0.1:${port}/?seed=3733755443`);
  await page.waitForFunction(() => window.townTest);
  await page.evaluate(synthetic => {
    const { sim, scene, view } = window.townTest;
    sim.set_road_lanes(1, 1);
    sim.road_click(-175, 0, 4, false, true, 30 / 3.6);
    if (!sim.road_click(450, 0, 4, false, true, 30 / 3.6)) throw Error(sim.preview_note());
    sim.road_stop();
    for (const [model, x] of [[0, -35], [3, 80], [3, 118]]) {
      if (!sim.build_place(x, 16, model)) throw Error(sim.build_note());
      sim.build_end();
    }
    if (synthetic) {
      const buildings = sim.buildings();
      const first = buildings.findIndex((v, i) => i % 6 === 0 && Math.round(v) === 80);
      const second = buildings.findIndex((v, i) => i % 6 === 0 && Math.round(v) === 118);
      sim.environment_sources = () => Float32Array.of(buildings[first], buildings[first + 1], 0.3, 100, 0.2, 80,
        buildings[second], buildings[second + 1], 0.2, 90, 0.2, 60);
      sim.environment_roads = () => Float32Array.of(0.15, 44, 3, -175, 0, 0, 0, 450, 0);
    }
    scene.drawRoads();
    scene.drawBuildingsIfChanged();
    view.restoreCamera({ x: 50, y: 0, zoom: 3 });
  }, synthetic);
  const frames = () => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
  const shot = async name => {
    await frames();
    await page.screenshot({ path: `${output}/${name}.png` });
  };
  const visible = () => page.evaluate(() => window.townTest.scene.environment.layer.visible);
  const choose = async name => {
    await page.locator(`#overlay-choices input[value="${name}"]`).evaluate(input => input.click());
    await frames();
  };
  assert.equal(await visible(), false);
  const pixel = (x, y) => page.evaluate(([x, y]) => {
    const { layer } = window.townTest.scene.environment;
    const pen = layer.texture.source.resource.getContext('2d');
    return [...pen.getImageData((x - layer.x) / layer.scale.x, (y - layer.y) / layer.scale.y, 1, 1).data];
  }, [x, y]);
  if (touch) {
    await page.locator('#overlay-button').tap();
    await page.locator('#overlay-choices label:has(input[value="noise"])').tap();
    await shot('touch-noise');
    await page.locator('#overlay-button').tap();
    await shot('touch-map');
    assert.equal(await visible(), true);
    assert.deepEqual(errors, []);
    await page.close();
    return;
  }
  await choose('noise');
  assert.equal(await visible(), true);
  assert.equal(await page.evaluate(() => window.plotFills.visible), false);
  await shot('noise');
  const noise = await pixel(80, 16);
  assert.ok(noise[2] > noise[0] && noise[3] > 0);
  if (synthetic) assert.ok(noise[3] > (await pixel(-70, 0))[3]);
  else {
    // A small shop should be visible on grass even without passing traffic.
    assert.ok(noise[3] >= 115, `Small shop noise is too faint (alpha ${noise[3]})`);
    assert.equal((await pixel(-35, 16))[3], 0);
  }
  await page.locator('#overlay-bands button').first().click();
  await frames();
  assert.equal(await visible(), false);
  assert.equal(await page.evaluate(() => window.plotFills.visible), true);
  await page.locator('#overlay-all').click();
  await frames();
  assert.equal(await page.evaluate(() => window.plotFills.visible), false);
  await choose('air');
  assert.equal(await page.evaluate(() => window.plotFills.visible), false);
  if (!synthetic) assert.match(await page.locator('#overlay-hint').innerText(), /No air pollution sources/);
  await shot('air');
  if (synthetic) {
    const air = await pixel(80, 16);
    const edge = await pixel(5, 16);
    assert.ok(air[0] > air[2] && air[3] > edge[3]);
    assert.ok(edge[3] >= 110, `Low air pollution is too faint (alpha ${edge[3]})`);
  }
  await choose('none');
  assert.equal(await visible(), false);
  await page.keyboard.press('KeyB');
  await page.locator('.deck-card[data-model="9"]').click();
  const point = await page.evaluate(() => {
    const { x, y } = window.townTest.scene.map.toGlobal({ x: 10, y: -25 });
    return { x, y };
  });
  await page.mouse.move(point.x, point.y);
  await shot('farm');
  assert.equal(await visible(), true);
  assert.match(await page.locator('#note').innerText(), /Potential noise/);
  await page.keyboard.press('KeyV');
  await frames();
  assert.equal(await visible(), false);
  await page.locator('#view-mode').click();
  await page.evaluate(() => window.townTest.view.restoreCamera({ x: 70, y: 0, zoom: 2 }));
  await frames();
  const shop = await page.evaluate(() => {
    const { x, y } = window.townTest.scene.map.toGlobal({ x: 80, y: 16 });
    return { x, y };
  });
  await page.mouse.click(shop.x, shop.y);
  await page.locator('#bp-needs').getByText(/Emissions now/).waitFor();
  await page.locator('.bp-move').click();
  await page.mouse.move(shop.x - 320, shop.y);
  await shot('move');
  assert.equal(await visible(), true);
  assert.match(await page.locator('#note').innerText(), /Potential noise/);
  if (synthetic) assert.equal((await pixel(10, 52))[3], 0);
  await page.keyboard.press('Escape');
  await frames();
  assert.equal(await visible(), false);
  assert.deepEqual(errors, []);
  console.log(synthetic ? 'Synthetic feeds passed' : 'WASM feeds passed');
  await page.close();
}

// A normal finite-deck save supplies real industrial sources. Street
// estimates start empty after reload and fill as vehicles pass again.
async function developed() {
  const { Sim } = await import('../test/hamlet.mjs');
  const { steps_per_day } = await import('../src/pkg/sim_wasm.js');
  const { builder } = await import('../../tools/landscape/layout.mjs');
  const map = 3733755443;
  const town = Sim.generated(map);
  town.set_generated_play(true);
  const layout = builder(town, map, { roads: 0, buildings: 0, tiles: 0, refusedSites: 0 });
  let built = 0;
  let snapshot;
  try {
    for (let day = 0; day < 15 && built < 6; day++) {
      if (town.city_level() > built) layout.develop(built = town.city_level());
      for (let tick = 0; tick < steps_per_day(); tick++) town.step();
    }
    assert.equal(built, 6);
    const sources = town.environment_sources();
    const index = sources.findIndex((value, i) => i % 6 === 2 && value > 0);
    assert.ok(index >= 2);
    const camera = { x: sources[index - 2], y: sources[index - 1], zoom: 1.4 };
    snapshot = JSON.stringify({ map, camera, people: town.glance()[0], game: Buffer.from(town.save()).toString('base64') });
  } finally {
    town.free();
  }
  const page = await browser.newPage({ serviceWorkers: 'block', viewport: { width: 1280, height: 720 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.addInitScript(value => {
    localStorage.setItem('roadwright-muted', '1');
    localStorage.setItem('roadwright.town', value);
  }, snapshot);
  await page.goto(`http://127.0.0.1:${port}/?play`);
  await page.waitForFunction(() => window.townTest);
  for (const layer of ['air', 'noise']) {
    await page.evaluate(layer => {
      const { sim } = window.townTest;
      if (layer === 'noise') {
        for (let i = 0; i < 650; i++) sim.step();
        if (!sim.environment_roads().length) throw Error('No measured streets after reload');
      }
      document.querySelector(`#overlay-choices input[value="${layer}"]`).click();
    }, layer);
    await page.waitForFunction(() => window.townTest.scene.environment.layer.visible);
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    await page.screenshot({ path: `${output}/developed-${layer}.png` });
  }
  assert.deepEqual(errors, []);
  await page.close();
}
