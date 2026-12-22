// The phones work out the country and the roadside in Rust. This writes down
// what the web's own code makes of a few towns and places, for the tests in
// native/src/scenery/tests.rs, and fails when the web has moved on. Then port
// the change to native/src/scenery and run this again with UPDATE=1.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';
import { compile } from '../../ios/art/shader.mjs';
import { initSync, Sim, model_kind, pavement } from '../src/pkg/sim_wasm.js';

const root = fileURLToPath(new URL('../', import.meta.url));
const load = async path => (await runnerImport(path, { root, configFile: false })).module;
const [scenery, fields, water, side, draw, land, roads, { Clearing }, theme, buildings, { Decks }] = await Promise.all([
  'map/scenery', 'map/fields', 'map/water', 'map/roadside', 'map/draw', 'map/land', 'map/roads', 'map/clearing', 'theme',
  'map/buildings', 'map/decks',
].map(name => load(`./src/${name}.ts`)));
initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

const file = new URL('../../native/src/scenery/web.json', import.meta.url);
const places = Array.from({ length: 24 }, (_, i) => [draw.noise(i) * 900 - 450, draw.noise(i + 100) * 900 - 450]);
const rounded = x => Math.round(x * 1000) / 1000 + 0;
const sum = values => rounded(Array.from(values).reduce((a, b) => a + b, 0));

/** Writes down the coats of paint laid on a Graphics. */
function recorder() {
  let shapes = [], last = [];
  const coat = kind => function (style) {
    if (shapes.length) last = shapes;
    shapes = [];
    this.coats.push({ kind, ...(typeof style === 'number' ? { color: style } : style), shapes: last });
    return this;
  };
  return {
    coats: [],
    clear() { this.coats = []; },
    poly(points) { shapes.push(Array.from(points)); return this; },
    circle(x, y, r) { shapes.push([x, y, r]); return this; },
    moveTo(x, y) { shapes.push([x, y]); return this; },
    lineTo(x, y) { shapes.at(-1).push(x, y); return this; },
    fill: coat('fill'),
    stroke: coat('stroke'),
  };
}

/** The first distance out, from 0 to 4 m, at which `test` gives up. */
function until(test) {
  let [low, high] = [0, 4];
  for (let i = 0; i < 40; i++) {
    const middle = (low + high) / 2;
    if (test(middle)) low = middle;
    else high = middle;
  }
  return rounded(low);
}

function ground() {
  const field = compile(fields.fragment, { inputs: { edge: ['edge'], zoom: [0] } }, ['edge']);
  const verge = compile(side.fragment, { inputs: { edge: ['edge', 'width', 0] } }, ['edge', 'width']);
  const still = compile(water.fragment, {
    inputs: { flow: [0, 0, 'edge', 0], uTime: [0], zoom: [8] }, set: { deep: 0.5, detail: 0 },
  }, ['edge']);
  const pack = parts => parts.slice(0, 3).reduce((all, part) => all * 256 + Math.round(255 * part), 0);
  // The shader fades the water out near the bank: compare its own colour.
  const wet = edge => { const c = still(0, 0, null, edge); return pack(c.map(part => part / c[3])); };
  const earth = (at, width) => until(out => {
    const [r, , b] = verge(...at, null, out, width) ?? [1, 0, 0];
    const share = colour => ((colour >> 16) & 255) / (colour & 255);
    return r / b < (share(theme.ROADSIDE_EARTH) + share(theme.ROADSIDE_GRASS)) / 2;
  });
  return {
    noise: [0, 1, 7, -31, 123456, -2147483648].map(seed => [seed, draw.noise(seed)]),
    fields: places.map((at, i) => {
      const edge = i / 16 - 0.6;
      return [...at, edge, field(...at, null, edge)?.[3] ?? 0].map(rounded);
    }),
    fieldColour: pack(compile(fields.fragment, {
      inputs: { edge: [-10], zoom: [0] }, set: { broad: 0.5, clumps: 0, close: 0 },
    })(0, 0)),
    water: [0, 0.2, 0.4, 0.55, 0.7, 0.8, 0.9].map(edge => [edge, wet(edge)]),
    verges: places.slice(0, 12).map(at => [...at.map(rounded),
      until(out => verge(...at.map(rounded), null, out, 2)), earth(at.map(rounded), 2)]),
  };
}

/** How light the slope of a roof is that faces the way the building does:
 *  a place in the five steps of the light, by the colour the web paints a
 *  barn. The ridge of the barn lies along the street. */
function light(facing) {
  const barn = recorder();
  const FARM = 9;
  const catalogue = { [FARM]: { kind: model_kind(FARM) } };
  buildings.drawBuildings(recorder(), barn, Float32Array.of(0, 0, facing, FARM, 64, 48), catalogue, pavement(), undefined, [0]);
  const shade = step => theme.mix(theme.FARM_BARN, 0xffffff, 0.16 + 0.15 * (step / 2 - 1));
  const steps = [0, 1, 2, 3, 4].filter(step => barn.coats.some(({ color }) => color === shade(step)));
  assert.equal(steps.length, 1);
  return steps[0];
}

/** Patches of ground where roads meet, with corners that turn right back:
 *  there the way round is a matter of rounding. */
function patches() {
  const rings = [[0, 0, 10, 0, 4, 0, 4, 5], [4, 5, 4, 0, 10, 0, 0, 0], [0, 0, 0, 9, 0, 3, 7, 3], [7, 3, 0, 3, 0, 9, 0, 0],
    [0, 0, 6, 6, 2, 2, 8, 0], [8, 0, 2, 2, 6, 6, 0, 0], [0, 0, 12, 0], [0, 0, 10, 0, 10, 10, 0, 10]];
  return rings.map(ring => {
    const patch = [ring.length / 2, 0, 50 / 3.6, 0, 0, ...ring];
    const { positions, edges, width } = side.verges(new Float32Array(), Float32Array.from(patch), () => true);
    // The points on the edge, and the way out from each.
    const reach = Math.max(...edges.filter((_, i) => i % 3 === 0));
    const sums = [0, 0];
    for (let i = 0; i < positions.length; i += 4) {
      for (const axis of [0, 1]) sums[axis] += positions[i + axis] + 2 * (positions[i + 2 + axis] - positions[i + axis]) / reach;
    }
    return { ring: patch, points: positions.length / 4, sums: sums.map(rounded) };
  });
}

/** The raised roads of a town: for each level the total of every coat, by its
 *  kind, colour and width, as the phones may put two of them in one. */
function raised(sim) {
  const decks = new Decks(sim.highest_level());
  const parts = ['shadow', 'pillars', 'deck'];
  for (const level of decks.levels.slice(1)) {
    for (const part of parts) level[part] = recorder();
    // The lines go through drawMarkings, which has its own check.
    level.markings = { clear() {}, moveTo() {}, lineTo() {}, stroke() {} };
  }
  decks.draw(sim.raised_pavement(), sim.raised_junctions(), 3.5);
  return decks.levels.slice(1).map(level => ({
    alpha: rounded(level.shadow.alpha),
    parts: parts.map(part => {
      const totals = {};
      for (const { kind, color, width = 0, shapes } of level[part].coats) {
        const total = totals[[kind, color, rounded(width)]] ??= [0, 0];
        for (const shape of shapes) {
          // The patch at a dead end has two corners, so nothing to fill.
          if (kind === 'fill' && shape.length === 4) continue;
          total[0] += shape.length;
          total[1] += shape.reduce((a, b) => a + b);
        }
      }
      return Object.entries(totals).map(([key, [count, total]]) => [key, count, rounded(total)]).sort();
    }),
  }));
}

const playtest = level => {
  const { game } = JSON.parse(readFileSync(new URL(`../src/towns/playtests/level-${level}.json`, import.meta.url)));
  return Sim.load(Buffer.from(game, 'base64'));
};
const TOWNS = { hamlet: () => new Sim(), 'level-10': () => playtest(10), 'level-25': () => playtest(25) };

function town(sim) {
  const terrain = sim.terrain();
  const shapes = land.shapesIn(terrain);
  const outlines = shapes.filter(({ kind }) => kind === land.FERTILE_ZONE).map(({ points }) => points);
  const { positions, edges } = fields.fieldGeometry(outlines);
  const [flat, hills] = [recorder(), recorder()];
  scenery.drawTerrain(flat, hills, terrain);
  const faces = hills.coats.filter(({ kind, shapes }) => kind === 'fill' && shapes.length === 1 && shapes[0].length === 6);

  const clearing = new Clearing();
  const lots = sim.buildings();
  clearing.clearRoads(sim.roads(), {
    sidewalks: sim.sidewalks(), pavement: pavement(), junctions: sim.junctions_for_view(true),
  });
  clearing.clearBuildings(Array.from({ length: lots.length / 6 }, (_, i) => {
    const [x, y, facing, , width, depth] = lots.subarray(6 * i);
    return buildings.footprint(x, y, facing, width, depth);
  }));
  const trees = recorder();
  new scenery.Trees(trees, sim.trees(), clearing).draw();
  const [, , ...crowns] = trees.coats;
  // From the middle of the first crown of each kind to its first corner.
  const turn = shape => {
    const [x, y] = [0, 1].map(axis => sum(shape.filter((_, i) => i % 2 === axis)) * 2 / shape.length);
    return [x, y, Math.atan2(shape[1] - y, shape[0] - x)].map(v => Math.round(v * 100) / 100);
  };

  const verge = side.verges(sim.pavement(true), sim.junctions_for_view(true), () => true);
  const edge = verge.positions.filter((_, i) => verge.edges[3 * Math.floor(i / 2)] === 0);
  const bridges = recorder();
  roads.drawBridges(bridges, sim.bridges_for_view(false), 'built');
  return {
    fieldPoints: positions.filter((_, i) => edges[Math.floor(i / 2)] === 1).slice(0, 40).map(rounded),
    terrain: flat.coats.filter(({ color }) => [theme.SAND, theme.WATER_EDGE, theme.SHALLOWS].includes(color))
      .filter(({ alpha }) => alpha === undefined)
      .map(({ kind, color, width = 0, shapes }) => [kind, color, rounded(width), shapes.length, sum(shapes.flat())]),
    peaks: { count: faces.length, points: sum(faces.flatMap(({ shapes }) => shapes[0])),
      colours: faces.slice(0, 80).map(({ color }) => color) },
    trees: { all: sim.trees().length / 3, standing: trees.coats[0].shapes.length,
      // The three crowns, then the glints: two on each tree.
      kinds: crowns.slice(0, 3).map(({ shapes }) => shapes.length),
      glints: sum(crowns.at(-1).shapes.flat()),
      crowns: crowns.slice(0, 3).map(({ shapes }) => turn(shapes[0])) },
    verge: { points: edge.length / 2, sum: sum(edge) },
    bridges: bridges.coats.map(({ kind, color, alpha = 1, width = 0, shapes }) =>
      [kind, color, alpha, rounded(width), shapes.length, sum(shapes.flat())]),
    raised: raised(sim),
  };
}

test('the phones have the numbers that the web map draws', () => {
  const numbers = {
    shade: theme.SHADE, levelTint: theme.LEVEL_TINT, ...ground(), patches: patches(),
    lights: Array.from({ length: 72 }, (_, i) => (i * 5 + 1 - 180) * Math.PI / 180)
      .map(facing => [Math.fround(facing), light(facing), light(facing + Math.PI / 2)]),
    towns: Object.fromEntries(Object.entries(TOWNS).map(([name, start]) => [name, town(start())])),
  };
  if (process.env.UPDATE) writeFileSync(file, JSON.stringify(numbers, null, 1) + '\n');
  assert.deepEqual(JSON.parse(readFileSync(file, 'utf8')), numbers,
    'port the change to native/src/scenery, then run this with UPDATE=1');
});
