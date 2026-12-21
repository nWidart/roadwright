import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: side } = await runnerImport('./src/map/roadside.ts', { root, configFile: false });
const { LAMP_SPACING, VERGE_REACH, verges, walkVerges, lampSpots, lampBlockers, lampFaces, markerSpots, guardRails } = side;

const street = 30 / 3.6, motorway = 120 / 3.6;
/** One strip: count, start speed, width, end speed, then the points. */
const strip = (speed, width, points) => [points.length / 2, speed, width, speed, ...points];
// A street along x, 7 m wide, with a sidewalk each side. Slabs lie to
// the right of each line, away from the road.
const walks = Float32Array.of(2, 0, 3.5, 200, 3.5, 2, 200, -3.5, 0, -3.5);
const pavement = 2.5;

function valid(geometry, size) {
  const { indices } = geometry;
  const positions = geometry.positions ?? geometry.vertices;
  assert.ok(positions.every(Number.isFinite), 'every position is a number');
  assert.equal(indices.length % 3, 0);
  assert.ok(indices.every(i => Number.isInteger(i) && i >= 0 && i < positions.length / size), 'indices in range');
  if (geometry.colours) {
    assert.equal(geometry.colours.length / 4, positions.length / size);
    assert.ok(geometry.colours.every(c => Number.isFinite(c) && c >= 0 && c <= 1));
  }
}

test('lamps stand at a regular spacing, alternating sides', () => {
  const spots = lampSpots(walks, pavement, () => false);
  const north = spots.filter(s => s.y > 3.5).map(s => s.x).sort((a, b) => a - b);
  const south = spots.filter(s => s.y < -3.5).map(s => s.x).sort((a, b) => a - b);
  assert.equal(north.length + south.length, spots.length, 'every lamp stands on a sidewalk');
  assert.ok(north.length >= 5 && south.length >= 5);
  for (const side of [north, south]) {
    for (let i = 1; i < side.length; i++) assert.ok(Math.abs(side[i] - side[i - 1] - LAMP_SPACING) < 0.01);
  }
  // Each lamp is about half a spacing along from the nearest one across the street.
  for (const x of north) {
    const across = Math.min(...south.map(other => Math.abs(other - x)));
    assert.ok(Math.abs(across - LAMP_SPACING / 2) < 4, `lamp at ${x} is ${across} m from the other side`);
  }
  // Arms reach over the road.
  for (const s of spots) assert.ok(Math.sign(s.ay) === -Math.sign(s.y));
});

test('no lamps inside junctions, on driveways, at shelters or under raised roads', () => {
  const junctions = Float32Array.of(4, 0, street, 100, 0, 90, -3.5, 110, -3.5, 110, 3.5, 90, 3.5);
  // A house north of the street, facing it, at x = 50.
  const buildings = Float32Array.of(50, 11.5, -Math.PI / 2, 0, 10, 10);
  const shelters = [{ kerb: [150, -3.5] }];
  // A deck crossing at x = 175, one level up.
  const raised = Float32Array.of(2, 0, 8, motorway, motorway, 175, -30, 1, 175, 30, 1);
  const blocked = lampBlockers({ junctions, buildings, shelters, raised, pavement });
  const spots = lampSpots(walks, pavement, blocked);
  assert.ok(spots.length >= 4, 'there are still lamps along the rest of the street');
  for (const { x, y } of spots) {
    assert.ok(Math.abs(x - 100) > 12, `lamp at ${x} stands in the junction`);
    assert.ok(y < 0 || Math.abs(x - 50) > 4, `lamp at ${x} stands on the driveway`);
    assert.ok(Math.hypot(x - 150, y + 3.5) > 6, `lamp at ${x} stands at the shelter`);
    assert.ok(Math.abs(x - 175) > 5.5, `lamp at ${x} stands under the deck`);
  }
  assert.ok(spots.some(s => s.y > 0 && s.x > 0 && s.x < 40), 'a free stretch keeps its lamps');
});

test('the verge follows a curved road on both sides', () => {
  const arc = [];
  for (let i = 0; i <= 20; i++) {
    const angle = i / 20 * Math.PI / 2;
    arc.push(50 * Math.cos(angle), 50 * Math.sin(angle));
  }
  const verge = verges(Float32Array.from(strip(street, 7, arc)), new Float32Array());
  valid(verge, 2);
  const radii = [];
  for (let i = 0; i < verge.positions.length; i += 2) radii.push(Math.hypot(verge.positions[i], verge.positions[i + 1]));
  for (const r of radii) {
    const off = Math.abs(r - 50);
    assert.ok(off > 3.5 - 0.01 && off < 3.5 + VERGE_REACH + 0.05, `a verge point lies ${off} m from the middle`);
  }
  for (const edge of [46.5, 53.5, 46.5 - VERGE_REACH, 53.5 + VERGE_REACH]) {
    assert.ok(radii.some(r => Math.abs(r - edge) < 0.05), `the verge reaches ${edge} m`);
  }
  // The verge is darkest at the road and fades out to nothing.
  const alphaAt = edge => verge.colours[radii.findIndex(r => Math.abs(r - edge) < 0.05) * 4 + 3];
  assert.ok(alphaAt(53.5) > 0.1);
  assert.equal(alphaAt(53.5 + VERGE_REACH), 0);
});

test('the verge stops where a road crosses water and goes round junctions', () => {
  const strips = Float32Array.from(strip(street, 7, [0, 0, 200, 0]));
  const verge = verges(strips, new Float32Array(), (x) => x < 100);
  valid(verge, 2);
  for (let i = 0; i < verge.positions.length; i += 2) assert.ok(verge.positions[i] <= 100);
  const junction = verges(new Float32Array(), Float32Array.of(4, 3.5, street, 0, 0, -5, -5, 5, -5, 5, 5, -5, 5));
  valid(junction, 2);
  const far = Math.max(...junction.positions.map(Math.abs));
  assert.ok(Math.abs(far - (5 + VERGE_REACH)) < 0.05);
});

test('sidewalk verges lie beyond the slabs', () => {
  const verge = walkVerges(walks, pavement);
  valid(verge, 2);
  for (let i = 1; i < verge.positions.length; i += 2) assert.ok(Math.abs(verge.positions[i]) >= 3.5 + pavement - 0.01);
});

test('guard rails line a motorway and break for a slip road', () => {
  const slip = [150, 5.25, 200, 12, 250, 40];
  const strips = Float32Array.from([...strip(motorway, 7, [0, 0, 300, 0]), ...strip(50 / 3.6, 3.5, slip)]);
  const rails = guardRails(strips);
  valid(rails, 3);
  assert.ok(rails.vertices.length > 0);
  for (let i = 0; i < rails.vertices.length; i += 3) {
    const [x, y] = [rails.vertices[i], rails.vertices[i + 1]];
    assert.ok(Math.abs(y) > 3.5, 'rails stay off the motorway');
    for (let j = 2; j < slip.length; j += 2) {
      const [ax, ay, bx, by] = slip.slice(j - 2, j + 2);
      const t = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2)));
      assert.ok(Math.hypot(x - ax - t * (bx - ax), y - ay - t * (by - ay)) > 1.75, `a rail at ${x}, ${y} crosses the slip road`);
    }
  }
  // Only fast roads get them.
  assert.equal(guardRails(Float32Array.from(strip(street, 7, [0, 0, 300, 0]))).vertices.length, 0);
});

test('lamp and marker post geometry is whole', () => {
  valid(lampFaces(lampSpots(walks, pavement, () => false), markerSpots(Float32Array.from(strip(90 / 3.6, 7, [0, 0, 400, 0])), () => false)), 3);
  const markers = markerSpots(Float32Array.from(strip(90 / 3.6, 7, [0, 0, 400, 0])), () => false);
  assert.ok(markers.length >= 14 && markers.length <= 18, `${markers.length} marker posts on 400 m`);
  assert.equal(markerSpots(Float32Array.from(strip(street, 7, [0, 0, 400, 0])), () => false).length, 0);
});
