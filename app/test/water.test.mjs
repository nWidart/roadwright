import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { waterGeometry } } = await runnerImport('./src/map/water.ts', { root, configFile: false });

test('the current follows the river from spring to mouth without restarting at bends', () => {
  const { positions, flow, indices } = waterGeometry([
    { points: [0, 0, 12, 0, 12, 0, 15, 4], width: 8 },
  ], []);
  assert.ok(positions.every(Number.isFinite));
  assert.deepEqual(flow.filter((_, i) => i % 4 === 0), [0, 0, 12, 12, 17, 17]);
  assert.deepEqual(flow.slice(0, 8), [0, -4, -1, 1, 0, 4, 1, 1]);
  assert.equal(indices.length, 12);
  assert.deepEqual(positions.slice(0, 4), [0, -4, 0, 4]);
  assert.ok(indices.every(i => i >= 0 && i < positions.length / 2));
});

test('a lake has a calm centre and a closed shallow rim, independent of the river', () => {
  const { positions, flow, indices } = waterGeometry(
    [{ points: [0, 0, 10, 0], width: 4 }], [{ points: [0, -5, 10, -5, 10, 5, 0, 5] }]);
  assert.deepEqual(positions.slice(8, 10), [5, 0]);
  assert.deepEqual(flow.slice(16).filter((_, i) => i % 4 === 2), [0, 1, 1, 1, 1]);
  assert.ok(flow.slice(16).every((n, i) => i % 4 !== 3 || n === 0));
  assert.deepEqual(indices.slice(-3), [4, 8, 5]);
});
