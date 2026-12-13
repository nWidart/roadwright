import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { streets, viaduct } } = await runnerImport('./src/map/streets.ts', { root, configFile: false });

test('sidewalks use the walking limit and the existing building setback on both sides', () => {
  for (const speed of [30, 50, 70, 90, 120]) {
    const { vertices } = streets(Float32Array.of(2, speed / 3.6, 7, 0, 0, 80, 0), new Float32Array(), 2.5);
    const across = vertices.filter((_, i) => i % 3 === 1);
    assert.ok(across.length && across.every(y => Math.abs(y) >= 3.5 && Math.abs(y) <= 6));
    assert.equal(Math.max(...across) >= 5.5, speed <= 50);
    assert.equal(Math.min(...across) <= -5.5, speed <= 50);
  }
});

test('street edges join on bends, even beside a repeated point', () => {
  const { vertices } = streets(Float32Array.of(4, 8, 7, 0, 0, 40, 0, 40, 0, 40, 40), new Float32Array(), 2.5);
  assert.ok(vertices.every(Number.isFinite));
  assert.ok(vertices.some((x, i) => i % 3 === 0 && x > 45 && vertices[i + 1] < -5));
});

test('a ramp rises continuously to a deck with thickness, paint and piers', () => {
  const { vertices } = viaduct(Float32Array.of(
    2, 0, 7, 8, 0, 0, 0, 80, 0, 1,
    2, 1, 7, 8, 0, 0, 0, 80, 0, 1,
    2, 0, 7, 8, 80, 0, 1, 160, 0, 1,
  ), new Float32Array(), 5, 3.5);
  const has = (test) => vertices.some((x, i) => i % 3 === 0 && test(x, Math.abs(vertices[i + 1]), vertices[i + 2]));
  assert.ok(has((x, y, z) => x === 80 && y === 3.5 && z === 5));
  assert.ok(has((x, y, z) => x === 80 && y >= 3.5 && z > 3 && z < 5));
  assert.ok(has((x, y, z) => x > 80 && x < 160 && z === 0));
  assert.ok(has((x, y, z) => x > 10 && x < 70 && y < 0.5 && Math.abs(z - x * 5 / 80) < 0.1));
});

test('the 3D road ghost follows the planned heights through a bend', async () => {
  const { module: { Faces } } = await runnerImport('./src/map/solids.ts', { root, configFile: false });
  const { module: { plannedRoad } } = await runnerImport('./src/map/streets.ts', { root, configFile: false });
  const faces = new Faces();
  plannedRoad(faces, [0, 0, 40, 0, 80, 40], [0, 0.4, 1], 5, 7, 8, 2.5, 0x39a0ff);
  for (const z of [0, 2, 5]) assert.ok(faces.vertices.some((v, i) => i % 3 === 2 && v === z));
});

test('piers keep clear of the street below a crossing', async () => {
  const { module: { pierClearance } } = await runnerImport('./src/map/streets.ts', { root, configFile: false });
  const clear = pierClearance(Float32Array.of(2, 8, 7, 13, -20, 13, 20), [0], 5);
  const { vertices } = viaduct(Float32Array.of(2, 0, 7, 8, 0, 0, 1, 80, 0, 1),
    new Float32Array(), 5, 3.5, clear);
  const feet = vertices.filter((x, i) => i % 3 === 0 && vertices[i + 2] === 0);
  assert.ok(feet.length > 0);
  assert.ok(feet.every(x => Math.abs(x - 13) > 6));
});
