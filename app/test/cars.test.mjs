import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { Cars } } = await runnerImport('./src/map/cars.ts', { root, configFile: false });

test('all four vehicles fit their textures before Pixi rounds down the frame', () => {
  const sizes = [];
  new Cars({
    generateTexture({ target, frame = target.getLocalBounds(), resolution = 1 }) {
      const { width, height } = target.getLocalBounds();
      assert.ok(Math.floor(frame.width) >= width && Math.floor(frame.height) >= height);
      sizes.push([frame.width * resolution, frame.height * resolution]);
    },
  }, 4.5);
  assert.deepEqual(sizes, [[63, 27], [91, 31], [147, 33], [140, 34]]);
});

test('only visible interpolated cars and trucks that overlap the edge need sprites', () => {
  const cars = new Cars({ generateTexture() {} }, 4.5);
  const view = { left: 0, top: 0, right: 100, bottom: 100 };
  const frame = new Float32Array([
    200, 30, -100, 30, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    110, 30, 110, 30, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0,
    200, 30, 200, 30, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0,
  ]);
  cars.draw(frame, 3, 14, 0.5, 1, undefined, view);
  assert.deepEqual(cars.layer.children.map(s => s.x), [50, 110]);
  cars.draw(frame, 3, 14, 1, 1, undefined, view);
  assert.deepEqual(cars.layer.children.filter(s => s.visible).map(s => s.x), [110]);
});

test('solid vehicles stay behind their front bumper and within the lane', async () => {
  const { module: { vehicleBody } } = await runnerImport('./src/map/vehicles.ts', { root, configFile: false });
  for (const [kind, [length, width]] of [[4.5, 1.9], [6.5, 2.15], [10.5, 2.35], [10, 2.4]].entries()) {
    const { vertices } = vehicleBody(kind, length, width);
    const xs = vertices.filter((_, i) => i % 3 === 0);
    assert.equal(Math.max(...xs) + 0, 0);
    assert.equal(Math.min(...xs), -length);
    assert.ok(vertices.every((v, i) => i % 3 !== 1 || Math.abs(v) <= width / 2));
    assert.ok(vertices.some((v, i) => i % 3 === 2 && v > 1));
  }
});

test('cars turn by the short arc and stay on a ramp between ticks', () => {
  const cars = new Cars({ generateTexture() {} }, 4.5);
  const frame = Float32Array.of(10, 4, 11, 4, -3, 1, 0, 0.6, 0, 3, 0.4, 0, 0, -0.02);
  const levels = [];
  for (const t of [0, 0.25, 0.5, 0.75, 1]) {
    cars.draw(frame, 1, frame.length, t, 1, level => { levels.push(level); return cars.layer; });
    const sprite = cars.layer.children[0];
    assert.ok(Math.abs(sprite.rotation - (3 + t * (2 * Math.PI - 6))) < 1e-5);
    assert.equal(sprite.x, 11 - t);
    assert.ok(Math.abs(levels.at(-1) - (0.4 + t * 0.2)) < 1e-5);
  }
});

test('acceleration changes the distance travelled within a single tick', () => {
  const cars = new Cars({ generateTexture() {} }, 4.5);
  // One metre from rest under constant acceleration, x(t) = t².
  const frame = Float32Array.of(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, -1, 0, 0);
  for (const t of [0, 0.25, 0.5, 0.75, 1]) {
    cars.draw(frame, 1, frame.length, t, 1);
    assert.equal(cars.layer.children[0].x, t * t);
  }
});
