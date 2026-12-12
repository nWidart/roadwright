import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { Cars } } = await runnerImport('./src/map/cars.ts', { root, configFile: false });

test('all three vehicles fit their textures before Pixi rounds down the frame', () => {
  const sizes = [];
  new Cars({
    generateTexture({ target, frame = target.getLocalBounds(), resolution = 1 }) {
      const { width, height } = target.getLocalBounds();
      assert.ok(Math.floor(frame.width) >= width && Math.floor(frame.height) >= height);
      sizes.push([frame.width * resolution, frame.height * resolution]);
    },
  }, 4.5);
  assert.deepEqual(sizes, [[63, 27], [91, 31], [147, 33]]);
});
