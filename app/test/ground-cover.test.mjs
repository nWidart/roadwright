// Run with node --test app/test/ground-cover.test.mjs.
import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: cover } = await runnerImport('./src/map/cover.ts', { root, configFile: false });
const { module: { Clearing } } = await runnerImport('./src/map/clearing.ts', { root, configFile: false });
const { CHUNK, Land, coverIn, coverFaces, standing, KINDS } = cover;

/** Width of the beach round water, m, as the map draws it. */
const BEACH = 9;

function circle(x, y, radius, count = 32) {
  return Array.from({ length: count }, (_, i) => {
    const angle = i * Math.PI * 2 / count;
    return [x + radius * Math.cos(angle), y + radius * Math.sin(angle)];
  }).flat();
}

// A lake, a mountain, a river and a fertile field, as the simulation lays them out.
const shapes = [
  [0, 0, circle(60, 60, 30)],
  [1, 0, circle(300, 60, 40)],
  [2, 12, [-200, 200, 0, 220, 200, 200, 400, 230]],
  [3, 0, circle(120, 380, 70)],
];
const terrain = Float32Array.from(shapes.flatMap(([kind, width, points]) => [kind, width, points.length / 2, ...points]));
// Trees mark out how far the map reaches.
const trees = Float32Array.of(-256, -256, 3, 512, 512, 3);
const land = new Land(terrain, trees);

function allCover(from = -2, to = 3, verges = false) {
  const props = [];
  for (let column = from; column <= to; column++)
    for (let row = from; row <= to; row++) props.push(...coverIn(land, column, row, verges));
  return props;
}

function inside(points, x, y) {
  let found = false;
  for (let i = 0, j = points.length - 2; i < points.length; j = i, i += 2) {
    const [ax, ay, bx, by] = [points[i], points[i + 1], points[j], points[j + 1]];
    if ((ay > y) !== (by > y) && x < ax + (bx - ax) * (y - ay) / (by - ay)) found = !found;
  }
  return found;
}

function distanceToLine(points, x, y, closed = false) {
  let best = Infinity;
  const count = points.length / 2;
  for (let i = 0; i < (closed ? count : count - 1); i++) {
    const j = (i + 1) % count;
    const [ax, ay, bx, by] = [points[2 * i], points[2 * i + 1], points[2 * j], points[2 * j + 1]];
    const [dx, dy] = [bx - ax, by - ay];
    const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)));
    best = Math.min(best, Math.hypot(ax + dx * t - x, ay + dy * t - y));
  }
  return best;
}

test('the same ground always grows the same cover', () => {
  const first = coverIn(land, 0, 0);
  assert.ok(first.length > 50);
  assert.deepEqual(coverIn(new Land(terrain, trees), 0, 0), first);
  assert.notDeepEqual(coverIn(land, 1, 0), first);
  assert.deepEqual(coverFaces(first, true), coverFaces(coverIn(land, 0, 0), true));
  for (const prop of first) {
    assert.ok(prop.x >= 0 && prop.x < CHUNK && prop.y >= 0 && prop.y < CHUNK, 'each chunk grows its own ground');
  }
  // Close up, the small tufts and flowers join the larger plants.
  const near = coverFaces(first, true), far = coverFaces(first, false);
  assert.ok(far.indices.length > 0 && far.indices.length < near.indices.length);
  assert.ok(near.vertices.every(Number.isFinite));
  for (const mesh of [near, far]) {
    assert.equal(mesh.light.length, mesh.vertices.length, 'every blade has lighting data');
    assert.equal(mesh.windows.length, mesh.vertices.length);
  }
});

test('cover keeps off water, beaches and mountains, with reeds along the banks', () => {
  const props = allCover();
  const [lake, mountain, river] = shapes.map(([, , points]) => points);
  for (const { x, y, kind } of props) {
    assert.ok(!inside(lake, x, y) && distanceToLine(lake, x, y, true) > BEACH, `${kind} at ${x}, ${y} is in the lake`);
    assert.ok(distanceToLine(river, x, y) > 6 + BEACH, `${kind} at ${x}, ${y} is in the river`);
    assert.ok(!inside(mountain, x, y), `${kind} at ${x}, ${y} is on the mountain`);
  }
  const reeds = props.filter(({ kind }) => kind === KINDS.reeds);
  assert.ok(reeds.length > 10);
  for (const { x, y } of reeds) {
    const bank = Math.min(distanceToLine(lake, x, y, true), distanceToLine(river, x, y) - 6);
    assert.ok(bank < BEACH + 6, `reeds at ${x}, ${y} are far from water`);
  }
});

test('cover grows in clusters with open ground between', () => {
  // Count plants in 8 m squares of open meadow, away from the river and the field.
  const counts = new Map();
  for (const { x, y } of allCover(-2, -1)) {
    const key = `${Math.floor(x / 8)},${Math.floor(y / 8)}`;
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const squares = (2 * CHUNK / 8) ** 2;
  const empty = 1 - counts.size / squares;
  assert.ok(empty > 0.25 && empty < 0.9, `${Math.round(empty * 100)}% of the meadow is open`);
  assert.ok([...counts.values()].some(count => count >= 4), 'some squares hold a thick clump');
});

test('fertile land grows thicker cover and a broken hedgerow along its edge', () => {
  const field = shapes[3][2];
  const props = allCover();
  const area = (from, to) => props.filter(({ x, y }) => x > from[0] && x < to[0] && y > from[1] && y < to[1]);
  // Two squares of the same size, one in the field and one in open meadow.
  const lush = area([90, 350], [150, 410]).filter(({ kind }) => kind !== KINDS.hedge);
  const plain = area([-230, -230], [-170, -170]);
  assert.ok(lush.length > 1.5 * plain.length, `${lush.length} plants in the field, ${plain.length} outside`);
  assert.ok(lush.some(({ kind }) => kind === KINDS.tall) && lush.some(({ kind }) => kind === KINDS.flowers));

  const hedge = props.filter(({ kind }) => kind === KINDS.hedge);
  assert.ok(hedge.length > 40);
  for (const { x, y } of hedge) assert.ok(distanceToLine(field, x, y, true) < 2.5);
  // Gaps of open ground break the hedgerow.
  const angles = hedge.map(({ x, y }) => Math.atan2(y - 380, x - 120)).sort((a, b) => a - b);
  const gaps = angles.map((angle, i) => ((angles[(i + 1) % angles.length] - angle + 2 * Math.PI) % (2 * Math.PI)) * 70);
  assert.ok(gaps.filter(gap => gap > 8).length >= 5, 'several long gaps break up the hedge');
  assert.ok(hedge.length < 105, 'the hedge leaves much of the edge open');
  const heights = coverFaces(hedge, false).vertices.filter((_, i) => i % 3 === 2);
  assert.ok(Math.max(...heights) <= 1.65);
});

test('cover stays inside the map', () => {
  for (const { x, y } of allCover(-4, 5)) {
    assert.ok(x >= -256 && x <= 512 && y >= -256 && y <= 512, `${x}, ${y} is off the map`);
  }
});

test('roads and buildings clear the cover, and it comes back when they go', () => {
  const props = allCover(-2, -1);
  const clearing = new Clearing();
  assert.deepEqual(standing(props, clearing), props);

  // A road 8 m wide across the meadow, and a plot beside it.
  const road = [-250, -150, -10, -140];
  clearing.clearRoads(Float32Array.of(2, 8, 8, ...road));
  const plot = [-200, -120, -170, -120, -170, -90, -200, -90];
  clearing.clearBuildings([plot]);
  const left = standing(props, clearing);
  assert.ok(left.length < props.length);
  for (const { x, y, kind } of left) {
    // A clear margin beside the kerb and round the plot. Only grass
    // tufts grow near the road.
    assert.ok(distanceToLine(road, x, y) > 4 + (kind === KINDS.tuft ? 1.5 : 6), `cover at ${x}, ${y} is on the road`);
    assert.ok(!inside(plot, x, y) && distanceToLine(plot, x, y, true) > 2.5, `cover at ${x}, ${y} is on the plot`);
  }
  // Cover grows close to the road, not only far from it.
  assert.ok(left.some(({ x, y }) => distanceToLine(road, x, y) < 13));

  clearing.clearRoads(new Float32Array());
  clearing.clearBuildings([]);
  assert.deepEqual(standing(props, clearing), props);
});

test('the clearing finds a road that crosses into a block from far away', () => {
  const clearing = new Clearing();
  clearing.clearRoads(Float32Array.of(2, 8, 30, -1000, 0, 1000, 0));
  assert.ok(clearing.taken(0, 16, 2));
  assert.ok(clearing.taken(-640, -16, 2));
  assert.ok(!clearing.taken(0, 18, 2));
  clearing.clearBuildings([[0, 100, 10, 100, 10, 110, 0, 110]]);
  assert.ok(clearing.taken(5, 105, 0));
  assert.ok(clearing.taken(12, 105, 3));
  assert.ok(!clearing.taken(15, 105, 3));
});

test('tall grass leaves room among the tufts in meadow and field', () => {
  const plot = new Land(Float32Array.of(3, 0, 4, 0, 0, 510, 0, 510, 510, 0, 510),
    Float32Array.of(-512, -512, 1, 512, 512, 1));
  for (const [start, min, max] of [[-4, 1450, 1800], [0, 8500, 9800]]) {
    let count = 0;
    for (let x = start; x < start + 4; x++) {
      for (let y = start; y < start + 4; y++) count += coverIn(plot, x, y).filter(p => p.kind === KINDS.tall).length;
    }
    assert.ok(count >= min && count <= max, `${count} tall clumps in 16 chunks`);
  }
});

test('plants grow from their own centre and small plants cast no shadow', () => {
  for (const kind of Object.values(KINDS)) {
    const mesh = coverFaces([{ kind, x: 25, y: -7, size: 0.6, seed: 11, lush: false }], true);
    const small = kind === KINDS.tuft || kind === KINDS.flowers;
    const start = small ? -4.5 : kind === KINDS.tall ? -2.4 : 2.4;
    for (let i = 0; i < mesh.vertices.length; i += 3) {
      assert.deepEqual(mesh.windows.slice(i, i + 3), [25, -7, start]);
    }
  }
});

test('a hedge breaks for both verges of a street and the rim of a plot', () => {
  const clearing = new Clearing();
  const hedge = [-11, -10, -5, 5, 10, 11, 16, 20, 34, 35].map(x => ({ x, y: 0, kind: KINDS.hedge }));
  clearing.clearRoads(Float32Array.of(2, 8, 7, 0, -50, 0, 50));
  clearing.clearBuildings([[20, -5, 30, -5, 30, 5, 20, 5]]);
  assert.deepEqual(standing(hedge, clearing).map(p => p.x), [-11, 11, 35]);
  clearing.clearBuildings([]);
  clearing.clearRoads(new Float32Array());
  assert.deepEqual(standing(hedge, clearing), hedge);
});

const { module: { shoulderWidth } } = await runnerImport('./src/map/clearing.ts', { root, configFile: false });

test('tufts grow up to the shoulder, low and thicker, and never on the road', () => {
  const props = allCover(-2, -1, true);
  const clearing = new Clearing();
  // Without a road the extra verge tufts do not grow.
  assert.deepEqual(standing(props, clearing), props.filter(p => !p.verge));
  for (const [speed, road] of [[30 / 3.6, [-250, -150, -10, -140]], [90 / 3.6, [-250, -60, -10, -70]]]) {
    clearing.clearRoads(Float32Array.of(2, speed, 8, ...road));
    const left = standing(props, clearing);
    const room = Math.max(1.6, shoulderWidth(speed) + 0.5);
    const tufts = left.filter(p => p.kind === KINDS.tuft);
    for (const { x, y, low } of tufts) {
      const away = distanceToLine(road, x, y);
      assert.ok(away > 4 + room - 0.01, `a tuft at ${away} m from the middle stands on the shoulder`);
      if (away < 4 + room + 1.5) assert.ok(low, 'tufts next to the road stay low');
    }
    assert.ok(tufts.some(p => distanceToLine(road, p.x, p.y) < 4 + room + 0.5), 'grass reaches the shoulder');
    // Larger plants keep their margin.
    for (const { x, y, kind } of left) {
      if (kind !== KINDS.tuft) assert.ok(distanceToLine(road, x, y) > 4 + 6.9, `a ${kind} stands by the road`);
    }
    // The unmown strip is thicker than the open meadow round it.
    const band = tufts.filter(p => { const d = distanceToLine(road, p.x, p.y); return d > 4 + room && d < 4 + room + 1.5; }).length;
    const open = props.filter(p => p.kind === KINDS.tuft && !p.verge &&
      distanceToLine(road, p.x, p.y) > 20 && distanceToLine(road, p.x, p.y) < 40).length;
    assert.ok(band / 1.5 > open / 20, `${band} tufts in the strip, ${open} in the open`);
  }
});

test('tufts keep off sidewalks and the patches where roads meet', () => {
  const props = allCover(-2, -1, true);
  const clearing = new Clearing();
  const road = [-250, -150, -10, -150];
  // A sidewalk 2.5 m wide on each side, and a wide patch where a side road joins.
  const sidewalks = Float32Array.of(2, -250, -146, -10, -146, 2, -10, -154, -250, -154);
  const patch = [-130, -160, -110, -160, -100, -175, -140, -175];
  clearing.clearRoads(Float32Array.of(2, 30 / 3.6, 8, ...road),
    { sidewalks, pavement: 2.5, junctions: Float32Array.of(4, 0, 30 / 3.6, -120, -150, ...patch) });
  const left = standing(props, clearing);
  for (const { x, y } of left) {
    // Away from the ends, where the clearing rounds off.
    if (x > -245 && x < -15) assert.ok(distanceToLine(road, x, y) > 4 + 2.5 + 1.49, `a tuft at ${x}, ${y} is on the sidewalk`);
    assert.ok(!inside(patch, x, y) && distanceToLine(patch, x, y, true) > 1.59, `a tuft at ${x}, ${y} is in the junction`);
  }
  assert.ok(left.some(p => distanceToLine(road, p.x, p.y) < 4 + 2.5 + 2.5));
});

// Solids look for a test canvas when they set up their shaders. Node has none.
globalThis.document ??= { createElement: () => ({ getContext: () => null }) };
const { Container, Rectangle } = await import('pixi.js');
const { Cover } = cover;

/** A wide meadow, and a camera looking straight down on it at `zoom`
 *  pixels a metre, centred on `x`, `y`. */
function camera({ width = 1280, height = 720, zoom = 3, x = 64, y = 64, clearing = new Clearing() } = {}) {
  const meadow = new Land(new Float32Array(), Float32Array.of(-3000, -3000, 3, 3000, 3000, 3));
  const map = new Container();
  map.scale.set(zoom);
  map.position.set(width / 2 - zoom * x, height / 2 - zoom * y);
  const plants = map.addChild(new Cover(meadow, clearing));
  const screen = new Rectangle(0, 0, width, height);
  return {
    plants, clearing,
    show: (at = zoom, tilted = true) => plants.show(tilted, at, screen),
    /** The chunks on show, by column and row. */
    shown: () => plants.children.filter(chunk => chunk.visible).length,
    /** How many chunks the screen covers. */
    wanted: () => {
      const span = (from, size) => Math.floor((from + size / zoom + 4) / CHUNK) - Math.floor((from - 4) / CHUNK) + 1;
      return span(x - width / 2 / zoom, width) * span(y - height / 2 / zoom, height);
    },
  };
}

/** Runs `work` with a clock that moves `step` ms each time it is read. */
function withClock(step, work) {
  const real = performance.now;
  let now = 0;
  performance.now = () => (now += step);
  try { return work(); } finally { performance.now = real; }
}

test('cover builds a few chunks a frame, within its time budget', () => {
  const view = camera();
  // Each chunk takes 4 ms: one fits in a frame, not two.
  withClock(4, () => view.show());
  assert.equal(view.shown(), 1);
  withClock(4, () => view.show());
  assert.equal(view.shown(), 2);
  withClock(0, () => view.show());
  assert.equal(view.shown(), view.wanted());
});

test('a changed chunk keeps showing its plants until its rebuild is done', () => {
  const view = camera();
  withClock(0, () => view.show());
  const all = view.shown();
  view.clearing.clearBuildings([[40, 40, 80, 40, 80, 80, 40, 80]]);
  view.clearing.clearRoads(Float32Array.of(2, 8, 8, -300, 20, 300, 20));
  // No time to rebuild anything: every chunk still shows.
  withClock(100, () => view.show());
  assert.equal(view.shown(), all);
  // Nor when the small plants join the larger ones close up.
  withClock(100, () => view.show(5));
  assert.equal(view.shown(), all);
  withClock(0, () => view.show(5));
  assert.equal(view.shown(), all);
});

test('a change rebuilds only the chunks it can reach', () => {
  const view = camera();
  withClock(0, () => view.show());
  /** The places of the plants tested since the last look. */
  let tested = [];
  const taken = view.clearing.taken.bind(view.clearing);
  view.clearing.taken = (x, y, ...rest) => { tested.push([x, y]); return taken(x, y, ...rest); };
  // A home far off screen.
  view.clearing.clearBuildings([[2000, 2000, 2010, 2000, 2010, 2010, 2000, 2010]]);
  withClock(0, () => view.show());
  assert.equal(tested.length, 0, 'a far change tests no plants');
  // A home in the middle of one chunk.
  view.clearing.clearBuildings([[2000, 2000, 2010, 2000, 2010, 2010, 2000, 2010], [60, 60, 70, 60, 70, 70, 60, 70]]);
  withClock(0, () => view.show());
  assert.ok(tested.length > 1000);
  assert.ok(tested.every(([x, y]) => x >= 0 && x < CHUNK && y >= 0 && y < CHUNK), 'only the plants of that chunk are tested');
  assert.equal(view.shown(), view.wanted());
});

test('the flat view and the overlays hide the cover', () => {
  const view = camera();
  withClock(0, () => view.show());
  assert.ok(view.plants.visible);
  // The map passes a view with no tilt under an overlay too.
  view.show(3, false);
  assert.ok(!view.plants.visible);
  view.show(2);
  assert.ok(!view.plants.visible, 'too far off to see plants');
});

test('cover reaches the edges of a large screen where it first shows', () => {
  const view = camera({ width: 2560, height: 1440, zoom: 2.4 });
  for (let frame = 0; frame < 3; frame++) withClock(0, () => view.show());
  assert.ok(view.wanted() > 30);
  assert.equal(view.shown(), view.wanted());
});

test('a fertile field fades out over a band round its edge', async () => {
  const { module: { fieldGeometry } } = await runnerImport('./src/map/fields.ts', { root, configFile: false });
  const field = circle(120, 380, 70, 24);
  const { positions, edges, indices } = fieldGeometry([field]);
  assert.equal(positions.length / 2, edges.length);
  assert.equal(indices.length % 3, 0);
  assert.ok(indices.every(i => Number.isInteger(i) && i >= 0 && i < edges.length));
  // The middle lies inside, below 0.
  assert.ok(edges[0] < 0 && Math.hypot(positions[0] - 120, positions[1] - 380) < 1);
  for (let i = 1; i < edges.length; i += 2) {
    const [x, y, outX, outY] = positions.slice(2 * i, 2 * i + 4);
    // Each corner of the outline, then a point a band's width out from it.
    assert.equal(edges[i], 0);
    assert.equal(edges[i + 1], 1);
    assert.ok(field.some((v, k) => k % 2 === 0 && Math.abs(v - x) < 1e-3 && Math.abs(field[k + 1] - y) < 1e-3));
    assert.ok(Math.abs(Math.hypot(outX - x, outY - y) - 7) < 1e-6, 'the band is as wide all round');
    assert.ok(Math.hypot(outX - 120, outY - 380) > Math.hypot(x - 120, y - 380) + 6.9, 'the band lies outside');
  }
});

test('the clearing remembers what changed, and forgets what is too old', () => {
  const clearing = new Clearing();
  const plot = (x, y) => [x, y, x + 10, y, x + 10, y + 10, x, y + 10];
  const start = clearing.revision;
  // More things came than the clearing keeps track of.
  const many = Array.from({ length: 300 }, (_, i) => plot(i * 20, 0));
  clearing.clearBuildings(many);
  assert.equal(clearing.changes(start), null, 'too much changed to say where');
  let seen = clearing.revision;
  clearing.clearBuildings([...many.slice(1), plot(0, 500)]);
  const boxes = clearing.changes(seen);
  assert.equal(boxes.length, 2, 'one plot went and one came');
  assert.ok(boxes.some(box => box.left < 0 && box.right > 10 && box.top < 0 && box.bottom > 10));
  assert.ok(boxes.some(box => box.top < 500 && box.bottom > 510));
  // Small changes, one after another, until the oldest fall out of the log.
  seen = clearing.revision;
  let homes = [...many];
  for (let i = 0; i < 200; i++) {
    homes = [...homes.slice(1), plot(i * 20, 1000)];
    clearing.clearBuildings(homes);
  }
  assert.equal(clearing.changes(seen), null, 'a reader older than the log must look everywhere');
  const recent = clearing.revision - 1;
  assert.equal(clearing.changes(recent).length, 2);
  assert.deepEqual(clearing.changes(clearing.revision), []);
});

test('the clearing notes a piece that goes even when another just like it stays', () => {
  const clearing = new Clearing();
  const road = [2, 8, 8, 0, 0, 100, 0];
  clearing.clearRoads(Float32Array.of(...road, ...road));
  const seen = clearing.revision;
  clearing.clearRoads(Float32Array.of(...road));
  const boxes = clearing.changes(seen);
  assert.equal(boxes.length, 1);
  assert.ok(boxes[0].left < 0 && boxes[0].right > 100);
  // Nothing changed: nothing to note.
  const again = clearing.revision;
  clearing.clearRoads(Float32Array.of(...road));
  assert.deepEqual(clearing.changes(again), []);
});
