// Run with node --test app/test/solid-light.test.mjs after building the game.
import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';
import tuning from '../../tuning/buildings.json' with { type: 'json' };

const root = fileURLToPath(new URL('../', import.meta.url));
const load = async path => (await runnerImport(path, { root, configFile: false })).module;
const { Faces } = await load('./src/map/faces.ts');
const { drawBuildings } = await load('./src/map/buildings.ts');
const { house } = await load('./src/map/architecture.ts');
const { vehicleBody } = await load('./src/map/vehicle-body.ts');
const catalogue = Object.values(tuning.models).map((model, i) => ({ ...model, kind: Math.min(3, Math.floor(i / 3)) }));
const paint = () => ({ clear() {}, poly() { return this; }, fill() { return this; }, stroke() { return this; } });

/** The light of each vertex of the face that starts at `first`. */
const lightOf = (faces, first, count) =>
  Array.from({ length: count }, (_, i) => faces.light.slice(3 * (first + i), 3 * (first + i) + 3));

// The house outline runs east side, north side, west side, south side.
const square = [[5, 5, 0], [5, -5, 0], [-5, -5, 0], [-5, 5, 0]];

test('a block marks its sides as walls and its roof as level', () => {
  const faces = new Faces();
  faces.block(square, 4, 0xffffff);
  const walls = [0, 1, 2, 3].map(side => lightOf(faces, side * 4, 4));
  const roof = lightOf(faces, 16, 4);
  for (const wall of walls) for (const [upright] of wall) assert.equal(upright, 1);
  for (const [upright, sun] of roof) assert.deepEqual([upright, sun], [0, 0]);
  // Light comes from the north west: north and west walls face the sun.
  const sun = walls.map(wall => wall[0][1]);
  assert.ok(sun[1] > 0.6 && sun[2] > 0.6, `north and west ${sun}`);
  assert.ok(sun[0] < -0.6 && sun[3] < -0.6, `east and south ${sun}`);
});

test('roof slopes stay level and gables and steep faces count as walls', () => {
  const faces = new Faces();
  faces.face(0, [[0, 0, 4], [10, 0, 4], [10, 5, 7.3], [0, 5, 7.3]]);
  faces.face(0, [[0, 0, 4], [0, 10, 4], [0, 5, 7.3]]);
  faces.face(0, [[0, 0, 0], [0, 0, 0], [0, 0, 0]]);
  const [slope, gable, flat] = [lightOf(faces, 0, 1), lightOf(faces, 4, 1), lightOf(faces, 7, 1)];
  assert.equal(slope[0][0], 0);
  assert.equal(gable[0][0], 1);
  assert.equal(flat[0][0], 0);
  assert.ok(faces.light.every(Number.isFinite));
});

test('a contact shade rings the footprint on the ground and fades outwards', () => {
  const faces = new Faces();
  faces.contact(square, 1.5);
  const count = faces.vertices.length / 3;
  assert.equal(count, 8);
  for (let i = 0; i < count; i++) {
    const [x, y, z] = faces.vertices.slice(3 * i, 3 * i + 3);
    const [kind, , strength] = faces.light.slice(3 * i, 3 * i + 3);
    assert.equal(z, 0);
    assert.equal(kind, -1);
    const reach = Math.max(Math.abs(x), Math.abs(y)) - 5;
    if (strength === 1) assert.ok(Math.abs(reach) < 1e-9);
    else assert.ok(strength === 0 && Math.abs(reach - 1.5) < 1e-9, `${x},${y} ${strength}`);
  }
  // The shade has its own triangles: it casts no shadow and picking never finds it.
  assert.equal(faces.indices.length, 0);
  assert.equal(faces.shade.length, 3 * 2 * 4);
  assert.ok(faces.shade.every(i => i >= 0 && i < count));
});

test('every house stands in its own contact shade', () => {
  for (const kind of [0, 1, 2, 3]) {
    const faces = new Faces();
    house(faces, 0, 0, 0.4, 6, 8, 8, 0xc06040, kind, kind === 0 ? false : undefined);
    assert.ok(faces.shade.length >= 24, `kind ${kind}`);
    assert.ok(faces.shade.every(v => faces.light[3 * v] === -1 && faces.vertices[3 * v + 2] === 0));
  }
});

test('every building model and vehicle gives finite light for each vertex and valid triangles', () => {
  const town = catalogue.flatMap(({ width, depth }, i) => [i * 100, 0, 0.7, i, width, depth]);
  const faces = new Faces();
  drawBuildings(paint(), paint(), Float32Array.from(town), catalogue, 2, { faces, ends: [], closed: new Set() });
  const meshes = [faces, ...[0, 1, 2, 3].map(kind => vehicleBody(kind, kind === 3 ? 12 : 4.5, 2.2))];
  for (const mesh of meshes) {
    const count = mesh.vertices.length / 3;
    assert.equal(mesh.light.length, mesh.vertices.length);
    assert.ok(mesh.light.every(Number.isFinite));
    for (let i = 0; i < mesh.light.length; i += 3) {
      const [upright, sun, strength] = mesh.light.slice(i, i + 3);
      assert.ok(upright === -1 || (upright >= 0 && upright <= 1));
      assert.ok(Math.abs(sun) <= 1 && strength >= 0 && strength <= 1);
    }
    for (const triangles of [mesh.indices, mesh.shade]) {
      assert.ok(triangles.every(i => Number.isInteger(i) && i >= 0 && i < count));
      assert.equal(triangles.length % 3, 0);
    }
  }
  // Vehicles carry their own shadow and get no contact shade.
  for (const mesh of meshes.slice(1)) assert.equal(mesh.shade.length, 0);
});
