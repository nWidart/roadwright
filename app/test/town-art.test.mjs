// Run with node --test app/test/town-art.test.mjs after building the game.
import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';
import tuning from '../../tuning/buildings.json' with { type: 'json' };

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { drawBuildings, drawBuildingGhost } } = await runnerImport('./src/map/buildings.ts', { root, configFile: false });
const catalogue = Object.values(tuning.models).map((model, i) => ({ ...model, kind: Math.min(3, Math.floor(i / 3)) }));

// Record the actual polygons in each coat of paint, without a WebGL context.
function paint() {
  let shapes = [];
  return {
    coats: [],
    clear() {},
    poly(shape) { shapes.push(shape); return this; },
    stroke() { return this; },
    fill(style) {
      this.coats.push({ ...style, shapes });
      shapes = [];
      return this;
    },
  };
}

function draw(model, x = 0, facing = 0, { width, depth } = catalogue[model]) {
  const drives = paint(), layer = paint();
  drawBuildings(drives, layer, new Float32Array([x, 0, facing, model, width, depth]), catalogue, 2);
  return { ground: drives.coats, roofs: layer.coats };
}

test('a ghost shows the finished lot and roof at the proposed site without erasing other guides', () => {
  for (const [model, entry] of catalogue.entries()) {
    const { width, depth } = model === 9 ? { width: 33, depth: 48 } : entry;
    const site = new Float32Array([127, 0, 0.73, model, width, depth]);
    const { ground, roofs } = draw(model, 127, 0.73, { width, depth });
    const ghost = paint();
    ghost.clear = () => assert.fail('cleared the reach circle');
    drawBuildingGhost(ghost, site, catalogue, 2, true);
    const finished = [...ground, ...roofs];
    assert.deepEqual(ghost.coats.map(({ shapes }) => shapes), finished.map(({ shapes }) => shapes));
    assert.deepEqual(ghost.coats.map(({ color }) => color), finished.map(({ color }) => color));
    assert.ok(ghost.coats.every(({ alpha }, i) => alpha > 0 && alpha < finished[i].alpha));

    const refused = paint();
    drawBuildingGhost(refused, site, catalogue, 2, false);
    assert.ok(refused.coats.every(({ alpha }, i) => alpha < ghost.coats[i].alpha));
  }
});

test('homes vary in shape on identical plots and keep their design when redrawn', () => {
  const outlines = new Set();
  for (let x = 0; x < 640; x += 32) {
    const home = draw(0, x);
    assert.deepEqual(draw(0, x), home);
    const walls = home.roofs.find(({ alpha }) => alpha === 1);
    outlines.add(walls.shapes.map(([front, , , , back]) => Math.round(front - back)).join());
  }
  assert.ok(outlines.size >= 3);
});

test('homes, shops, offices and factories have distinct ground colours', () => {
  assert.equal(new Set([0, 3, 6, 13].map(model => draw(model).ground[0].color)).size, 4);
});

test('roof details stay inside the placement outline even on a bend', () => {
  const facing = Math.fround(0.73);
  for (const [model, entry] of catalogue.entries()) {
    // The simulation also tries narrow and shallow plots beside terrain.
    const sizes = [entry];
    if (model >= 9 && model <= 12) {
      sizes.push({ ...entry, width: Math.round(entry.width * 0.52) });
      sizes.push({ ...entry, depth: Math.round(entry.depth * 0.52) });
      sizes.push({ width: entry.width / 2, depth: entry.depth / 2 });
    }
    for (const { width, depth } of sizes) check(model, width, depth);
  }

  function check(model, width, depth) {
    const dx = Math.cos(facing), dy = Math.sin(facing);
    for (const { shapes, alpha } of draw(model, 0, facing, { width, depth }).roofs) {
      if (alpha < 1) continue; // Cast shadows can fall beyond the wall.
      for (const points of shapes) {
        for (let i = 0; i < points.length; i += 2) {
          const x = points[i], y = points[i + 1];
          assert.ok(Math.abs(dx * x + dy * y) <= depth / 2 + 1e-5, 'depth of model ' + model);
          assert.ok(Math.abs(dx * y - dy * x) <= width / 2 + 1e-5, 'width of model ' + model);
        }
      }
    }
  }
});

test('mine pits can sit on either side of the shed', () => {
  const sides = new Set();
  for (let x = 0; x < 640; x += 54) {
    const { roofs } = draw(11, x, 0);
    const pit = roofs.find(({ color }) => color === 0x6c758a);
    sides.add(Math.sign(pit.shapes[0][1]));
  }
  assert.equal(sides.size, 2);
});

test('the two silos remain separate on a narrow farm', () => {
  const { roofs } = draw(9, 0, 0, { width: 33, depth: 48 });
  const [left, right] = roofs.find(({ color }) => color === 0xece6d8).shapes;
  const along = points => points.filter((_, i) => i % 2);
  assert.ok(Math.max(...along(left)) < Math.min(...along(right)));
});

test('the white hulls stay visible when a mall is drawn before the harbour', () => {
  const layer = paint();
  const town = new Float32Array([100, 0, 0, 5, 58, 40, 0, 0, 0, 12, 48, 36]);
  drawBuildings(paint(), layer, town, catalogue, 2);
  // Look through the paint at a point on the bow, clear of the cabin.
  const bow = layer.coats.findLast(({ shapes }) => shapes.some(points => {
    const xs = points.filter((_, i) => i % 2 === 0);
    const ys = points.filter((_, i) => i % 2);
    return Math.min(...xs) < -11 && Math.max(...xs) > -11 && Math.min(...ys) < 6 && Math.max(...ys) > 6;
  }));
  assert.equal(bow.color, 0xffffff);
});

test('firs have a distinct outline that returns after a road is removed', async () => {
  const { module: { Trees } } = await runnerImport('./src/map/scenery.ts', { root, configFile: false });
  const { module: { Clearing } } = await runnerImport('./src/map/clearing.ts', { root, configFile: false });
  const layer = {
    shapes: [],
    clear() { this.shapes = []; },
    circle(...args) { this.shapes.push(args); },
    poly(points) { this.shapes.push(points); },
    fill() {},
  };
  const spots = Array.from({ length: 20 }, (_, i) => [i * 20, 0, 3]).flat();
  const clearing = new Clearing();
  const trees = new Trees(layer, new Float32Array(spots), clearing);
  trees.draw();
  const original = layer.shapes;
  assert.ok(original.some(shape => shape.length === 24));
  clearing.clearRoads(new Float32Array([2, 8, 6, 0, 0, 400, 0]));
  trees.draw();
  assert.equal(layer.shapes.length, 0);
  clearing.clearRoads(new Float32Array());
  trees.draw();
  assert.deepEqual(layer.shapes, original);
});

test('trees keep their crowns a few metres back from roads and plots, including across zero', async () => {
  const { module: { Trees } } = await runnerImport('./src/map/scenery.ts', { root, configFile: false });
  const { module: { Clearing } } = await runnerImport('./src/map/clearing.ts', { root, configFile: false });
  const layer = { clear() {}, poly() {}, circle() {}, fill() {} };
  const spots = [];
  for (let x = -104; x < 105; x += 8)
    for (let y = -40; y <= 40; y += 4) spots.push(x, y, 2 + (x & 3));
  const clearing = new Clearing();
  const trees = new Trees(layer, new Float32Array(spots), clearing);
  for (const width of [6, 32, 6]) {
    clearing.clearRoads(Float32Array.of(2, 8, width, -64, 0, 64, 0));
    clearing.clearBuildings([[70, 20, 90, 20, 90, 40, 70, 40]]);
    trees.draw();
    const expected = [];
    for (let i = 0; i < spots.length; i += 3) {
      const [x, y, r] = spots.slice(i, i + 3);
      const road = Math.hypot(Math.max(0, Math.abs(x) - 64), y) - width / 2;
      const plot = Math.hypot(Math.max(0, 70 - x, x - 90), Math.max(0, 20 - y, y - 40));
      if (road > r + 3 && plot > r + 3) expected.push(i);
    }
    assert.deepEqual(trees.drawn, expected);
  }
});

test('a change tests again only the trees it can reach', async () => {
  const { module: { Trees } } = await runnerImport('./src/map/scenery.ts', { root, configFile: false });
  const { module: { Clearing } } = await runnerImport('./src/map/clearing.ts', { root, configFile: false });
  const layer = { clear() {}, poly() {}, circle() {}, fill() {} };
  const spots = [];
  for (let x = -1000; x <= 1000; x += 10) for (let y = -1000; y <= 1000; y += 50) spots.push(x, y, 3);
  const clearing = new Clearing();
  const trees = new Trees(layer, new Float32Array(spots), clearing);
  trees.draw();
  const tested = [];
  const taken = clearing.taken.bind(clearing);
  clearing.taken = (x, y, ...rest) => { tested.push([x, y]); return taken(x, y, ...rest); };
  // A home grows in the far corner, among the trees there.
  const home = [[960, 990, 980, 990, 980, 1010, 960, 1010]];
  clearing.clearBuildings(home);
  trees.draw();
  assert.ok(tested.length > 0 && tested.length < 20, `${tested.length} trees tested`);
  assert.ok(tested.every(([x, y]) => x > 940 && y > 970));
  assert.ok(!trees.drawn.includes(spots.findIndex((_, i) => i % 3 === 0 && spots[i] === 970 && spots[i + 1] === 1000)));
  // Nothing changed: nothing to test.
  tested.length = 0;
  clearing.clearBuildings(home);
  trees.draw();
  assert.equal(tested.length, 0);
  // The home goes, and the trees come back.
  clearing.clearBuildings([]);
  trees.draw();
  assert.equal(trees.drawn.length, spots.length / 3);
});

test('a click on the hedge or a flower bed of a garden finds no home', async () => {
  const { module: { Faces } } = await runnerImport('./src/map/solids.ts', { root, configFile: false });
  const { module: { hitHeight } } = await runnerImport('./src/map/picking.ts', { root, configFile: false });
  const { module: { Projection } } = await runnerImport('./src/map/projection.ts', { root, configFile: false });
  const { width, depth } = catalogue[0];
  const [deep, wide] = [depth / 2, width / 2];
  // Looking from behind the home, so that its walls lean away from the garden.
  const view = new Projection(-Math.PI / 2, 1.25);
  for (let seed = 0; seed < 8; seed++) {
    const faces = new Faces(), garden = new Faces(), ends = [];
    drawBuildings(paint(), paint(), Float32Array.of(0, 0, 0, 0, width, depth), catalogue, 2,
      { faces, ends, closed: new Set(), garden }, [seed]);
    assert.ok(garden.indices.length > 0, 'the garden stands in 3D');
    // The back hedge, and the back corners where the beds grow.
    for (const [x, y] of [[-deep * 0.87, 0], [-deep * 0.87, wide * 0.5], [-deep * 0.8, wide * 0.86], [-deep * 0.8, -wide * 0.86]]) {
      assert.ok(hitHeight(garden.vertices, garden.indices, 0, garden.indices.length, x, y, view) > 0 || Math.abs(y) > wide * 0.8);
      assert.equal(hitHeight(faces.vertices, faces.indices, 0, ends[0], x, y, view), 0, `a click at ${x}, ${y} finds the home`);
    }
  }
});

test('the ghost of a home shows its hedge and flower beds, as the home will', async () => {
  const { module: { Faces } } = await runnerImport('./src/map/solids.ts', { root, configFile: false });
  const { module: { drawBuildingGhost } } = await runnerImport('./src/map/buildings.ts', { root, configFile: false });
  const { width, depth } = catalogue[0];
  const site = Float32Array.of(0, 0, 0, 0, width, depth);
  for (let seed = 0; seed < 8; seed++) {
    const ghost = new Faces();
    drawBuildingGhost(paint(), site, catalogue, 2, true, ghost, [seed]);
    const [home, garden] = [new Faces(), new Faces()];
    drawBuildings(paint(), paint(), site, catalogue, 2, { faces: home, ends: [], closed: new Set(), garden }, [seed]);
    assert.equal(ghost.indices.length, home.indices.length + garden.indices.length);
    // The hedge stands at the back of the plot.
    assert.ok(ghost.vertices.some((v, i) => i % 3 === 0 && v < -depth / 2 * 0.79 && ghost.vertices[i + 2] > 0.8));
  }
});

test('all building models have solid roofs and walls and closed sites keep the grey map symbol', async () => {
  const { module: { Faces } } = await runnerImport('./src/map/solids.ts', { root, configFile: false });
  const town = catalogue.flatMap(({ width, depth }, i) => [i * 100, 0, 0.7, i, width, depth]);
  const faces = new Faces(), ends = [];
  drawBuildings(paint(), paint(), Float32Array.from([...town, ...town.slice(0, 6)]), catalogue, 2,
    { faces, ends, closed: new Set([catalogue.length]) });
  assert.equal(ends.length, catalogue.length + 1);
  assert.equal(ends.pop(), ends.at(-1));
  assert.ok(faces.vertices.every(Number.isFinite));
  assert.ok(faces.paint.every(Number.isFinite));
  assert.equal(faces.paint.length, faces.vertices.length);
  assert.equal(faces.windows.length, faces.vertices.length);
  for (const [model, end] of ends.entries()) {
    const heights = faces.indices.slice(ends[model - 1] ?? 0, end).map(i => faces.vertices[3 * i + 2]);
    assert.equal(Math.min(...heights), 0);
    assert.ok(Math.max(...heights) >= 5);
  }
});

test('parking bays have raised kerbs, wheel stops and empty stalls clear of the entrance', async () => {
  const { module: { Faces } } = await runnerImport('./src/map/solids.ts', { root, configFile: false });
  const faces = new Faces();
  drawBuildings(paint(), paint(), Float32Array.of(0, 0, 0, 8, 48, 40), catalogue, 2,
    { faces, ends: [], closed: new Set() });
  const parking = [];
  for (let i = 0; i < faces.vertices.length; i += 3) {
    const [x, y, z] = faces.vertices.slice(i, i + 3);
    if (x > 8 && x < 19 && z > 0) parking.push({ x, y, z });
  }
  assert.ok(parking.some(p => p.z < 0.35));
  assert.ok(!parking.some(p => p.z > 1.2 && p.z < 2));
  assert.ok(parking.every(p => Math.abs(p.y) >= 2.9 && Math.abs(p.y) < 24));
});

test('valid and refused 3D ghosts have the same silhouette and empty bays as a finished office', async () => {
  const { module: { Faces } } = await runnerImport('./src/map/solids.ts', { root, configFile: false });
  const site = Float32Array.of(72, 81, -0.65, 8, 48, 40);
  const faces = new Faces();
  drawBuildings(paint(), paint(), site, catalogue, 2.5, { faces, ends: [], closed: new Set() });
  for (const valid of [true, false]) {
    const ghost = new Faces();
    drawBuildingGhost(paint(), site, catalogue, 2.5, valid, ghost);
    assert.equal(ghost.vertices.length, faces.vertices.length);
    assert.deepEqual(ghost.vertices, faces.vertices);
    assert.deepEqual(ghost.indices, faces.indices);
  }
});

test('moving an approved or blocked ghost keeps the selected roof and parking layout', () => {
  for (const [model, { width, depth }] of catalogue.entries()) {
    function design(x, valid) {
      const ghost = paint();
      const site = Float32Array.of(x, 0, 0, model, width, depth);
      drawBuildingGhost(ghost, site, catalogue, 2, valid, undefined, [932]);
      return ghost.coats.map(({ color, shapes }) => [color, shapes.map(shape =>
        shape.map((v, i) => Math.round((v - (i % 2 ? 0 : x)) * 1000)))]);
    }
    assert.deepEqual(design(5, true), design(227, false), 'model ' + model);
  }
});

test('the 3D ghost moves and turns the same mesh until the plot changes', async () => {
  const { module: { Ghost } } = await runnerImport('./src/map/solids.ts', { root, configFile: false });
  // Supply a container without creating a WebGL context. Count mesh uploads.
  const { Container } = await import('pixi.js');
  const ghost = new Container();
  Object.setPrototypeOf(ghost, Ghost.prototype);
  let uploads = 0;
  ghost.replace = () => { uploads++; ghost.removeChildren(); };
  const make = (_, faces) => faces.face(0xffcc00, [[0,0,0], [1,0,0], [0,1,6]]);
  for (const x of [4, 8, 12]) {
    assert.equal(ghost.showPlot('cottage', x, 20, x / 12, 0xffcc00, make), 6);
    assert.equal(ghost.x, x);
    assert.equal(ghost.rotation, x / 12);
  }
  assert.equal(uploads, 1);
  ghost.showPlot('farm', 37, 19, 0.1, 0xffcc00, make);
  assert.equal(uploads, 2);
  ghost.show({ paint: [] }, 0xffcc00);
  assert.deepEqual([ghost.x, ghost.y, ghost.rotation], [0, 0, 0]);
  ghost.destroy({ children: true });
});

test('every model has usable parking and freight customers have a separate unloading space', () => {
  for (const [model, { width, depth }] of catalogue.entries()) {
    const [lot] = drawBuildings(paint(), paint(), Float32Array.of(0, 0, 0, model, width, depth), catalogue, 2);
    assert.ok(lot.bays.length, model);
    for (const [x, y] of lot.bays) {
      assert.ok(Math.abs(x) + 2.25 <= depth / 2 && Math.abs(y) + 0.95 <= width / 2, model);
    }
    if ([3, 4, 5, 13, 14, 15].includes(model)) {
      const [x, y] = lot.loading;
      const parallel = lot.loadingHeading !== undefined;
      assert.ok(Math.abs(x) + (parallel ? 1.175 : 5.25) <= depth / 2);
      assert.ok(Math.abs(y) + (parallel ? 5.25 : 1.175) <= width / 2);
      for (const [, along] of lot.bays) assert.ok(Math.abs(y - along) > (parallel ? 6.2 : 2.125));
    }
  }
});

test('the flat map and tilted view share the same rock faces and snow line', async () => {
  const { module: { drawTerrain } } = await runnerImport('./src/map/scenery.ts', { root, configFile: false });
  const hill = Array.from({ length: 56 }, (_, i) => {
    const angle = i * Math.PI / 28;
    return [100 * Math.cos(angle), 100 * Math.sin(angle)];
  }).flat();
  const mountain = paint();
  let mesh;
  drawTerrain({}, mountain, Float32Array.of(1, 0, 56, ...hill), { replace(faces) { mesh = faces; } });
  const triangles = mountain.coats.flatMap(coat => coat.shapes).filter(points => points.length === 6);
  assert.ok(triangles.length > 56);
  assert.deepEqual(triangles.flat(), mesh.vertices.filter((_, i) => i % 3 !== 2));
});
