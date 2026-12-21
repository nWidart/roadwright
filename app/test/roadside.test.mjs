import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: side } = await runnerImport('./src/map/roadside.ts', { root, configFile: false });
const { LAMP_SPACING, verges, walkVerges, lampSpots, lampBlockers, lampFaces, markerSpots, guardRails, islands, islandFaces } = side;
const { module: { WALK_SHOULDER, shoulderWidth } } = await runnerImport('./src/map/clearing.ts', { root, configFile: false });
const { module: theme } = await runnerImport('./src/theme.ts', { root, configFile: false });
/** How far a shoulder's uneven edge can reach past its width. */
const reach = width => width * 1.25 + 0.1;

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
  if (geometry.edges) {
    assert.equal(geometry.edges.length / 3, positions.length / size);
    assert.ok(geometry.edges.every(Number.isFinite));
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

test('the shoulder follows a curved road on both sides', () => {
  const arc = [];
  for (let i = 0; i <= 20; i++) {
    const angle = i / 20 * Math.PI / 2;
    arc.push(50 * Math.cos(angle), 50 * Math.sin(angle));
  }
  const verge = verges(Float32Array.from(strip(street, 7, arc)), new Float32Array());
  valid(verge, 2);
  const width = shoulderWidth(street);
  const radii = [];
  for (let i = 0; i < verge.positions.length; i += 2) radii.push(Math.hypot(verge.positions[i], verge.positions[i + 1]));
  for (const r of radii) {
    const off = Math.abs(r - 50);
    assert.ok(off > 3.5 - 0.01 && off < 3.5 + reach(width) + 0.05, `a shoulder point lies ${off} m from the middle`);
  }
  for (const edge of [46.5, 53.5, 46.5 - reach(width), 53.5 + reach(width)]) {
    assert.ok(radii.some(r => Math.abs(r - edge) < 0.05), `the shoulder reaches ${edge} m`);
  }
  // Each corner says how far out from the edge it lies.
  radii.forEach((r, i) => assert.ok(Math.abs(Math.abs(r - 50) - 3.5 - verge.edges[i * 3]) < 0.05));
});

test('no dark halo: the shoulder is lighter than the grass and has no fading shade', () => {
  const light = colour => 0.3 * (colour >> 16) + 0.59 * ((colour >> 8) & 255) + 0.11 * (colour & 255);
  for (const colour of [theme.ROADSIDE_EARTH, theme.ROADSIDE_GRASS]) assert.ok(light(colour) > light(theme.GRASS));
  const verge = verges(Float32Array.from(strip(street, 7, [0, 0, 100, 0])), new Float32Array());
  assert.equal(verge.colours, undefined, 'the shoulder carries no shade colours');
});

test('the shoulder is wider beside faster roads and thin beside sidewalks', () => {
  const [town, country, fast] = [30, 90, 120].map(kmh => shoulderWidth(kmh / 3.6));
  assert.ok(WALK_SHOULDER < town && town < country && country < fast);
  assert.ok(town <= 1.2 && fast >= 1.8 && fast <= 2.5);
  const widthOf = speed => verges(Float32Array.from(strip(speed, 7, [0, 0, 100, 0])), new Float32Array()).edges[1];
  assert.equal(widthOf(motorway), fast);
  assert.equal(walkVerges(walks, pavement).edges[1], WALK_SHOULDER);
});

test('the shoulder stops where a road crosses water and goes round junctions and dead ends', () => {
  const strips = Float32Array.from(strip(street, 7, [0, 0, 200, 0]));
  const verge = verges(strips, new Float32Array(), (x) => x < 100);
  valid(verge, 2);
  for (let i = 0; i < verge.positions.length; i += 2) assert.ok(verge.positions[i] <= 100);
  const junction = verges(new Float32Array(), Float32Array.of(4, 3.5, street, 0, 0, -5, -5, 5, -5, 5, 5, -5, 5));
  valid(junction, 2);
  const far = Math.max(...junction.positions.map(Math.abs));
  assert.ok(Math.abs(far - (5 + reach(shoulderWidth(street)))) < 0.05);
  // A dead end: an apron round the end of the road, beyond it too.
  const end = verges(new Float32Array(), Float32Array.of(2, 0, street, 0, 0, 0, -3.5, 0, 3.5));
  valid(end, 2);
  assert.ok(end.positions.some((x, i) => i % 2 === 0 && x > 1));
  assert.ok(end.positions.some((x, i) => i % 2 === 0 && x < -1));
});

test('sidewalk shoulders lie beyond the slabs', () => {
  const verge = walkVerges(walks, pavement);
  valid(verge, 2);
  for (let i = 1; i < verge.positions.length; i += 2) assert.ok(Math.abs(verge.positions[i]) >= 3.5 + pavement - 0.01);
});

test('a roundabout island is found from its ring and planted low', () => {
  // A ring of radius 15 cut into four arcs by its entries.
  const arcs = [];
  for (let k = 0; k < 4; k++) {
    const points = [];
    for (let i = 0; i <= 8; i++) {
      const angle = (k + 0.1 + 0.8 * i / 8) * Math.PI / 2;
      points.push(15 * Math.cos(angle) + 40, 15 * Math.sin(angle) - 20);
    }
    arcs.push(...strip(street, 7, points));
  }
  const found = islands(Float32Array.from(arcs));
  assert.equal(found.length, 1);
  assert.ok(Math.abs(found[0].x - 40) < 0.1 && Math.abs(found[0].y + 20) < 0.1 && Math.abs(found[0].radius - 11.5) < 0.1);
  const faces = islandFaces(found);
  valid(faces, 3);
  const heights = faces.vertices.filter((_, i) => i % 3 === 2);
  assert.ok(Math.max(...heights) <= 1, 'nothing on the island hides the far lanes');
  for (let i = 0; i < faces.vertices.length; i += 3) {
    assert.ok(Math.hypot(faces.vertices[i] - 40, faces.vertices[i + 1] + 20) <= 11.5 + 0.01, 'the planting stays on the island');
  }
  // A road that only bends is not a roundabout.
  assert.equal(islands(Float32Array.from(arcs.slice(0, arcs.length / 4))).length, 0);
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

test('guard rails break where a motorway crosses water', () => {
  // The simulation lays a road out in short pieces.
  const line = Array.from({ length: 31 }, (_, i) => [i * 10, 0]).flat();
  const rails = guardRails(Float32Array.from(strip(motorway, 7, line)), x => x < 100 || x > 200);
  valid(rails, 3);
  const xs = rails.vertices.filter((_, i) => i % 3 === 0);
  assert.ok(xs.some(x => x < 90) && xs.some(x => x > 210), 'rails line the road on dry ground');
  assert.ok(xs.every(x => x < 101 || x > 199), 'the bridge has rails of its own');
});

test('marker posts keep off a road that runs beside', () => {
  const country = strip(90 / 3.6, 7, [0, 0, 400, 0]);
  // A slip road eases out along the north side between x = 100 and 300.
  const slip = strip(50 / 3.6, 3.5, [100, 6.5, 300, 6.5]);
  const alone = markerSpots(Float32Array.from(country), () => false);
  const beside = markerSpots(Float32Array.from([...country, ...slip]), () => false);
  const north = spots => spots.filter(s => s.y > 0 && s.x > 100 && s.x < 300);
  assert.ok(north(alone).length >= 3);
  assert.equal(north(beside).length, 0);
  assert.equal(beside.filter(s => s.y < 0).length, alone.filter(s => s.y < 0).length, 'the far side keeps its posts');
});

test('a lamp stays low, so that its pole does not bar the road it stands by', () => {
  // Seen from a low camera, a pole as tall as a street is wide reaches
  // right across the street behind it.
  const { vertices } = lampFaces(lampSpots(walks, pavement, () => false));
  let top = 0;
  for (let i = 2; i < vertices.length; i += 3) top = Math.max(top, vertices[i]);
  assert.ok(top > 3.5 && top <= 4.5, `a lamp is ${top} m tall`);
});

test('lamp and marker post geometry is whole', () => {
  valid(lampFaces(lampSpots(walks, pavement, () => false), markerSpots(Float32Array.from(strip(90 / 3.6, 7, [0, 0, 400, 0])), () => false)), 3);
  const markers = markerSpots(Float32Array.from(strip(90 / 3.6, 7, [0, 0, 400, 0])), () => false);
  assert.ok(markers.length >= 14 && markers.length <= 18, `${markers.length} marker posts on 400 m`);
  assert.equal(markerSpots(Float32Array.from(strip(street, 7, [0, 0, 400, 0])), () => false).length, 0);
});

// Solids look for a test canvas when they set up their shaders. Node has none.
globalThis.document ??= { createElement: () => ({ getContext: () => null }) };
const { Roadside } = side;

/** Enough of the simulation for the roadside: two streets 2 km apart,
 *  each with a sidewalk on both sides, and the buildings in `state`. */
function townSim() {
  const street = y => strip(30 / 3.6, 7, [0, y, 1000, y]);
  const walk = y => [2, 0, y + 3.5, 1000, y + 3.5, 2, 1000, y - 3.5, 0, y - 3.5];
  const state = {
    roads: 1, buildings: 1, edits: 1,
    strips: Float32Array.from([...street(0), ...street(2000)]),
    sidewalks: Float32Array.from([...walk(0), ...walk(2000)]),
    town: new Float32Array(),
    shelters: '[]',
  };
  const sim = {
    road_changes: () => state.roads, building_changes: () => state.buildings, edit_revision: () => state.edits,
    pavement: () => state.strips, sidewalks: () => state.sidewalks, buildings: () => state.town,
    junctions_for_view: () => new Float32Array(), bridges_for_view: () => new Float32Array(),
    raised_pavement: () => new Float32Array(), bus_shelters: () => state.shelters,
  };
  return { sim, state };
}

/** The corners of every lamp and post on show, rounded, in order. */
function lampCorners(solids) {
  const all = [];
  for (const chunk of [solids, ...solids.children]) {
    if (!(chunk.vertices instanceof Float32Array)) continue;
    for (let i = 0; i < chunk.vertices.length; i += 3) all.push([...chunk.vertices.subarray(i, i + 3)].map(v => v.toFixed(2)).join());
  }
  return all.sort();
}

const close = { tilted: true };

test('a building moves only the lamps near it, to where a fresh layout puts them', () => {
  const { sim, state } = townSim();
  const roadside = new Roadside(sim, false);
  roadside.refresh(close, 10, pavement);
  assert.equal(lampCorners(roadside.lamps).length, lampFaces(lampSpots(state.sidewalks, pavement, () => false)).vertices.length / 3);
  const redone = [];
  for (const solids of [roadside.lamps, ...roadside.lamps.children]) {
    const replace = solids.replace?.bind(solids);
    if (replace) solids.replace = faces => { redone.push(faces); return replace(faces); };
  }
  // A house north of the far street, with its drive across a lamp.
  const lamp = lampSpots(state.sidewalks, pavement, () => false).find(spot => spot.y > 2003);
  state.town = Float32Array.of(lamp.x, 2011.5, -Math.PI / 2, 0, 10, 10);
  state.buildings++;
  state.edits++;
  roadside.refresh(close, 10, pavement);
  assert.ok(redone.length > 0, 'the lamps by the drive move');
  for (const faces of redone) {
    for (let i = 1; i < faces.vertices.length; i += 3) assert.ok(faces.vertices[i] > 1000, 'the lamps of the near street stay put');
  }
  const fresh = lampSpots(state.sidewalks, pavement,
    lampBlockers({ junctions: new Float32Array(), buildings: state.town, shelters: [], raised: new Float32Array(), pavement }));
  assert.deepEqual(lampCorners(roadside.lamps), lampCorners({ vertices: Float32Array.from(lampFaces(fresh).vertices), children: [] }));
  // Only the lamps under the screen are drawn: here, the far street.
  roadside.refresh(close, 10, pavement, { left: 0, top: 1900, right: 1000, bottom: 2100 });
  const shown = roadside.lamps.children.filter(chunk => chunk.visible);
  assert.ok(shown.length > 0 && shown.length < roadside.lamps.children.length);
  for (const chunk of shown) for (let i = 1; i < chunk.vertices.length; i += 3) assert.ok(chunk.vertices[i] > 1000);
});

test('the roadside is built again after a road edit and after its undo', () => {
  const { sim, state } = townSim();
  const roadside = new Roadside(sim, false);
  roadside.refresh(close, 10, pavement);
  const [streets, lamps] = [state.strips, lampCorners(roadside.lamps)];
  assert.equal(roadside.rails.end, 0, 'streets have no guard rails');
  // A motorway across the map, and no sidewalks along it.
  state.strips = Float32Array.from([...streets, ...strip(motorway, 7, [0, 1000, 1000, 1000])]);
  state.roads++;
  roadside.refresh(close, 10, pavement);
  assert.ok(roadside.rails.end > 0, 'the motorway has guard rails');
  // Undo.
  state.strips = streets;
  state.roads++;
  roadside.refresh(close, 10, pavement);
  assert.equal(roadside.rails.end, 0);
  assert.deepEqual(lampCorners(roadside.lamps), lamps);
});

/** The lamps and posts that a roadside built afresh shows for `sim`. */
function freshCorners(sim) {
  const roadside = new Roadside(sim, false);
  roadside.refresh(close, 10, pavement);
  return lampCorners(roadside.lamps);
}

/** A house north of a kerb at `x`, `y`, with its drive across the spot there. */
const houseAt = (x, y) => [x, y + 6.5, -Math.PI / 2, 0, 10, 10];

test('marker posts come and go with the drives across them, as a fresh layout has them', () => {
  const { sim, state } = townSim();
  // A country road with no sidewalks, between the streets.
  state.strips = Float32Array.from([...state.strips, ...strip(90 / 3.6, 7, [0, 1000, 1000, 1000])]);
  const roadside = new Roadside(sim, false);
  roadside.refresh(close, 10, pavement);
  const none = lampCorners(roadside.lamps);
  // Posts stand 4.6 m out from the middle, at 25 m and then every 50 m.
  for (const town of [[75], [75, 475], [475], [475, 925], []]) {
    state.town = Float32Array.from(town.flatMap(x => houseAt(x, 1004.6)));
    state.buildings++;
    roadside.refresh(close, 10, pavement);
    const corners = lampCorners(roadside.lamps);
    assert.deepEqual(corners, freshCorners(sim));
    assert.equal(corners.length < none.length, town.length > 0, 'a drive takes the place of a post');
  }
  assert.deepEqual(lampCorners(roadside.lamps), none);
});

test('a building that goes gives its place back to the lamp', () => {
  const { sim, state } = townSim();
  const roadside = new Roadside(sim, false);
  roadside.refresh(close, 10, pavement);
  const before = lampCorners(roadside.lamps);
  const lamp = lampSpots(state.sidewalks, pavement, () => false).find(spot => spot.y > 2003);
  state.town = Float32Array.from(houseAt(lamp.x, 2003.5));
  state.buildings++;
  roadside.refresh(close, 10, pavement);
  assert.notDeepEqual(lampCorners(roadside.lamps), before);
  state.town = new Float32Array();
  state.buildings++;
  roadside.refresh(close, 10, pavement);
  assert.deepEqual(lampCorners(roadside.lamps), before);
});

test('a bus stop that comes moves the lamps away from it', () => {
  const { sim, state } = townSim();
  const roadside = new Roadside(sim, false);
  roadside.refresh(close, 10, pavement);
  const before = lampCorners(roadside.lamps);
  const lamp = lampSpots(state.sidewalks, pavement, () => false).find(spot => spot.y > 3 && spot.y < 5);
  state.shelters = JSON.stringify([{ kerb: [lamp.x, 3.5] }]);
  state.edits++;
  roadside.refresh(close, 10, pavement);
  const after = lampCorners(roadside.lamps);
  assert.notDeepEqual(after, before);
  assert.deepEqual(after, freshCorners(sim));
});

test('lamps that move off screen are drawn when they come on screen', () => {
  const { sim, state } = townSim();
  const roadside = new Roadside(sim, false);
  const [near, far] = [{ left: 0, top: -100, right: 1000, bottom: 100 }, { left: 0, top: 1900, right: 1000, bottom: 2100 }];
  roadside.refresh(close, 10, pavement);
  const before = lampCorners(roadside.lamps);
  assert.ok(before.length > 0);
  const lamp = lampSpots(state.sidewalks, pavement, () => false).find(spot => spot.y > 2003);
  state.town = Float32Array.from(houseAt(lamp.x, 2003.5));
  state.buildings++;
  // The camera looks at the near street: the far one keeps its old lamps.
  roadside.refresh(close, 10, pavement, near);
  assert.deepEqual(lampCorners(roadside.lamps), before);
  roadside.refresh(close, 10, pavement, far);
  const fresh = lampSpots(state.sidewalks, pavement,
    lampBlockers({ junctions: new Float32Array(), buildings: state.town, shelters: [], raised: new Float32Array(), pavement }));
  assert.deepEqual(lampCorners(roadside.lamps), lampCorners({ vertices: Float32Array.from(lampFaces(fresh).vertices), children: [] }));
});
