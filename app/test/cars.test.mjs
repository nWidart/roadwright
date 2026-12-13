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
    200, 30, -100, 30, 0, 0, 0, 0, 0,
    110, 30, 110, 30, 0, 0, 0, 0, 2,
    200, 30, 200, 30, 0, 0, 0, 0, 1,
  ]);
  cars.draw(frame, 3, 9, 0.5, 1, undefined, view);
  assert.deepEqual(cars.layer.children.map(s => s.x), [50, 110]);
  cars.draw(frame, 3, 9, 1, 1, undefined, view);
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
