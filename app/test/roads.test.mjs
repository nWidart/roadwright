import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: theme } = await runnerImport('./src/theme.ts', { root, configFile: false });
const { module: roads } = await runnerImport('./src/map/roads.ts', { root, configFile: false });
const { module: lanes } = await runnerImport('./src/map/lanes.ts', { root, configFile: false });

test('the five road colours survive the round trip through single-precision speeds', () => {
  const limits = [30, 50, 70, 90, 120];
  const colours = limits.map(speed => theme.roadColour(Math.fround(speed / 3.6)));
  assert.deepEqual(colours, [0xfbf7ec, 0xffe9a8, 0xefbb78, 0xb3b0a4, 0x69778f]);
  assert.equal(theme.roadColour(14), colours[1]); // Older avenues.
});

test('motorway markings use light paint while other lanes keep their ink', () => {
  for (const [speed, color] of [[90, theme.INK], [120, theme.PAPER]]) {
    const strokes = [], fills = [];
    const layer = {
      moveTo() {}, lineTo() {}, poly() {}, clear() {},
      stroke(style) { strokes.push(style.color); },
      fill(style) { fills.push(style.color); },
    };
    // Two lanes of arrows, a divider and an edge line.
    const lines = [2, 6].flatMap((kind, y) => [2, kind, speed / 3.6, 0, y, 100, y]);
    roads.drawMarkings(layer, new Float32Array(lines), 3.5);
    lanes.paintArrows(layer, lanes.readSigns(new Float32Array(
      [0, 1].flatMap(y => [y, 50, y, 1, 0, 2, speed / 3.6, 0, -1]),
    ), 9));
    assert.deepEqual(strokes, [color, color]);
    assert.deepEqual(fills, [color]);
  }
});

test('the wider outline only shows when the town is small on screen', () => {
  assert.equal(roads.outlineAlpha(0.3), 1);
  assert.ok(roads.outlineAlpha(0.75) > 0 && roads.outlineAlpha(0.75) < 1);
  assert.equal(roads.outlineAlpha(1), 0);
  assert.equal(roads.outlineAlpha(3), 0);
});

test('only the preview keeps frequent arrows along a new motorway', () => {
  const paths = [];
  const layer = { poly(points) { paths.push(points); }, fill() {} };
  roads.drawArrows(layer, [2, 0, 0, 500, 0], theme.PAPER, 1);
  assert.equal(paths.length, 21);
  paths.length = 0;
  roads.drawMarkings(layer, [2, 4, 120 / 3.6, 0, 0, 500, 0], 3.5);
  assert.equal(paths.length, 0);
});

test('a shared branch has both heads, a lane drop bends back into traffic', () => {
  const paths = [];
  const layer = { clear() { paths.length = 0; }, poly(points) { paths.push(points); }, fill() {} };
  function tips(mask) {
    lanes.paintArrows(layer, lanes.readSigns(new Float32Array([0, 0, 0, 1, 0, mask, 33, 1, -1]), 9));
    return paths.filter(path => path.length === 6).map(path => path.slice(2, 4));
  }
  const [straight, exit] = tips(2 | 16);
  assert.ok(straight[0] > 1 && Math.abs(straight[1]) < 0.45);
  assert.ok(exit[0] > 0.6 && exit[1] > 1);
  assert.ok(straight[0] - exit[0] > 0.9, "the two arrowheads need space between them");
  const [merge] = tips(32);
  assert.ok(merge[0] > 1 && merge[1] < -0.5);
});

test('exit heads stay clear of both lane boundaries', () => {
  for (const mask of [8, 16, 10, 18]) {
    const paths = [];
    const layer = { clear() {}, poly(points) { paths.push(points); }, fill() {} };
    lanes.paintArrows(layer, lanes.readSigns(new Float32Array([0, 0, 0, 1, 0, mask, 33, 1, -1]), 9));
    const across = paths.flat().filter((_, i) => i % 2);
    assert.ok(across.every(y => Math.abs(y) < 1.1));
  }
});

test('road paint keeps distant geometry, redraws changed turns and drops empty areas', async () => {
  const { module: { RoadPaint } } = await runnerImport('./src/map/road-paint.ts', { root, configFile: false });
  const paint = new RoadPaint(3.5);
  const a = [2, 8, 6, 8, 0, 0, 100, 0];
  const b = [2, 8, 6, 8, 3000, 0, 3100, 0];
  const patch = [3, 3, 8, 10, 0, 0, 0, 10, 0, 10, 10];
  const draw = (segments, nodes = []) => paint.draw(new Float32Array(segments), new Float32Array(nodes), new Float32Array());
  draw([...a, ...b]);
  const [near, far] = paint.kerbs.children;
  assert.equal(paint.kerbs.children.length, 2);
  draw([...a, ...b], patch);
  assert(near.destroyed);
  assert(!far.destroyed);
  draw(b);
  assert.equal(paint.kerbs.children.length, 1);
  assert.equal(paint.kerbs.children[0], far);
  draw([]);
  assert(far.destroyed);
  assert.equal(paint.kerbs.children.length, 0);
});

test('arrows sit just above the grade of the deck they belong to', () => {
  const signs = lanes.readSigns(Float32Array.of(0, 40, 0, 1, 0, 2, 14, 0.5, -1, 0.01), 10);
  const { vertices } = lanes.raisedArrows(signs, 5);
  assert.ok(vertices.length > 0);
  for (let i = 0; i < vertices.length; i += 3) {
    const z = 2.5 + (vertices[i] - 40) * 0.05;
    assert.ok(vertices[i + 2] > z && vertices[i + 2] < z + 0.1);
  }
});

test('the start of a widening lane goes under the street it joins', async () => {
  const { module: { RoadPaint } } = await runnerImport('./src/map/road-paint.ts', { root, configFile: false });
  const paint = new RoadPaint(3.5);
  const approach = [2, 30 / 3.6, 7, 30 / 3.6, 0, 0, 100, 0];
  const taper = [3, 50 / 3.6, 3.8, 50 / 3.6, 80, 1.75, 90, 3, 100, 5.25];
  paint.draw(Float32Array.of(...approach, ...taper), new Float32Array(), new Float32Array());
  assert.equal(paint.tapers.children.length, 1);
  assert.ok(paint.tapers.children[0].bounds.maxY > 6);
  assert.ok(paint.tapers.children[0].bounds.minX > 70);
  paint.draw(new Float32Array(), new Float32Array(), new Float32Array());
  assert.equal(paint.tapers.children.length, 0);
});

test('preview draws an opaque level 2 deck above the lower road with the built shadow and lane paint', async () => {
  const { module: { drawRoadPlans } } = await runnerImport('./src/map/road-plans.ts', { root, configFile: false });
  const { module: { SHADOW_PER_LEVEL, surfaceAt } } = await runnerImport('./src/map/decks.ts', { root, configFile: false });
  const layers = [0, 1, 2].map(() => ({
    strokes: [], arrows: [], moveTo(x, y) { this.start = [x, y]; return this; }, lineTo() {},
    stroke(style) { this.strokes.push({ ...style, start: this.start }); },
    poly(points) { this.arrows.push(points); }, fill() {},
  }));
  const road = { line: [0, 0, 120, 0], width: 10.5, speed: 120 / 3.6, backward: 0,
    shift: 0, shoulder: false, color: 0x55ddff, heights: [2, 2] };
  drawRoadPlans(layers, [road], 3.5, 0.5);
  assert.deepEqual(layers.map(l => l.strokes.length > 0), [false, false, true]);
  const { strokes, arrows } = layers[2];
  assert.deepEqual(strokes[0].start, [2 * SHADOW_PER_LEVEL, 2 * SHADOW_PER_LEVEL]);
  assert.ok(strokes.some(s => s.color === theme.PILLAR));
  assert.ok(strokes.some(s => s.color === theme.BRIDGE));
  assert.ok(strokes.some(s => s.color === road.color && s.width > road.width));
  assert.ok(strokes.some(s => s.color === surfaceAt(theme.MOTORWAY, 2) && (s.alpha ?? 1) === 1));
  assert.ok(strokes.some(s => s.color === theme.PAPER && s.width === 0.3));
  assert.ok(arrows.length > 0);
});

test('a straight ramp crosses every layer in either direction', async () => {
  const { module: { stretches } } = await runnerImport('./src/map/decks.ts', { root, configFile: false });
  const climb = [0, 0, 0, 200, 0, 2];
  const descent = [200, 0, 2, 0, 0, 0];
  assert.deepEqual(stretches(climb, 1, 2), [[2, 0, 0.02, 150, 0, 1.5]]);
  const [middle] = stretches(descent, 1, 2);
  assert.deepEqual(middle.slice(0, 3), [150, 0, 1.5]);
  assert.ok(Math.abs(middle[3] - 2) < 1e-5);
});

test('the grade follows distance and an asymmetric upgrade widens on its own side', async () => {
  const { module: { spanHeights, surfaceLine } } = await runnerImport('./src/map/road-plans.ts', { root, configFile: false });
  const line = [0, 0, 10, 0, 100, 0];
  assert.deepEqual(spanHeights(line, 2, 0), [2, 1.8, 0]);
  assert.deepEqual(surfaceLine({ line, shift: 1.75 }), [0, 1.75, 10, 1.75, 100, 1.75]);
});
