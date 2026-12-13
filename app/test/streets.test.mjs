import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { streets, viaduct, plannedRoad } } = await runnerImport('./src/map/streets.ts', { root, configFile: false });

test('only streets marked for sidewalks get them in the ghost', async () => {
  const { module: { Faces } } = await runnerImport('./src/map/solids.ts', { root, configFile: false });
  for (const sidewalk of [false, true]) {
    const faces = new Faces();
    plannedRoad(faces, [0, 0, 80, 0], [], 5, 7, sidewalk, 2.5, 0xffffff);
    const across = faces.vertices.filter((_, i) => i % 3 === 1);
    assert.equal(Math.max(...across), sidewalk ? 6 : 3.5);
    assert.equal(Math.min(...across), sidewalk ? -6 : -3.5);
  }
});

test('street edges join on bends, even beside a repeated point', () => {
  const { vertices } = streets(Float32Array.of(4, 40, 40, 40, 0, 40, 0, 0, 0), new Float32Array(), 2.5);
  assert.ok(vertices.every(Number.isFinite));
  assert.ok(vertices.some((x, i) => i % 3 === 0 && x === 42.5 && vertices[i + 1] === -2.5));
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
  plannedRoad(faces, [0, 0, 40, 0, 80, 40], [0, 0.4, 1], 5, 7, true, 2.5, 0x39a0ff);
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

test('two sidewalks share the outer corner across a junction seam', () => {
  const { vertices } = streets(Float32Array.of(2, 40, 40, 40, 0, 2, 40, 0, 0, 0), new Float32Array(), 2.5);
  assert.ok(vertices.some((x, i) => i % 3 === 0 && x === 42.5 && vertices[i + 1] === -2.5));
});

test('a raised fork has no guardrail through the joining lane', () => {
  const { vertices } = viaduct(Float32Array.of(
    3, 0, 7, 8, 0, 0, 1, 50, 0, 1, 80, 0, 1,
    3, 0, 7, 8, 40, 0, 1, 50, 4, 1, 80, 16, 1,
  ), new Float32Array(), 5, 3.5);
  for (let i=0; i<vertices.length; i+=3) {
    const [x,y,z] = vertices.slice(i,i+3);
    if (z > 5.2 && x > 40) {
      assert.ok(Math.abs(y) >= 3.49 && Math.abs(y - (x - 40) * 0.4) >= 3.49);
    }
  }
  assert.ok(vertices.some((x,i) => i%3 === 0 && x > 40 && x < 80 && vertices[i+2] > 5.2));
});

test('road grain stays in world metres and wheel paths follow each bend and deck', async () => {
  const { module: { asphalt } } = await runnerImport('./src/map/streets.ts', { root, configFile: false });
  for (const [speed, width] of [[30, 7], [50, 7], [50, 14], [70, 21], [90, 7], [120, 10.5]]) {
    const faces = asphalt(Float32Array.of(3, speed / 3.6, width, 0, 0, 50, 0, 50, 30),
      Float32Array.of(3, 0, speed / 3.6, 50, 30, 48, 30, 52, 30, 50, 32));
    assert.deepEqual(faces.windows.slice(0, 12), [0,0,-width-2, 50,0,-width-2, 50,width,-width-2, 0,width,-width-2]);
    assert.equal(faces.windows[12], 50);
    assert.equal(faces.windows[15], 80);
    assert.equal(faces.windows.at(-1), -2);
    assert.ok(faces.vertices.every(Number.isFinite));
    const deck = viaduct(Float32Array.of(2, 0, width, speed / 3.6, 0, 0, 0, 80, 0, 1),
      new Float32Array(), 5, 3.5);
    assert.ok(deck.windows.some((v,i) => i%3 === 2 && v === -width-2));
  }
});
