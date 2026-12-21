import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';
import { classify, layers } from '../src/map/overlay-bands.ts';
import { Container } from 'pixi.js';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { CanvasTrafficOverlay, TrafficOverlay } } = await runnerImport('./src/map/traffic.ts', { root, configFile: false });
const { module: { Logistics } } = await runnerImport('./src/map/logistics.ts', { root, configFile: false });

function drawTraffic(traffic, delays, zoom, filter = -1) {
  const { groups } = classify('traffic', Float32Array.from(delays));
  traffic.draw(groups, zoom, layers.traffic.bands, filter);
}

function drawSupply(supply, sites, buildings, zoom, filter = -1, pairs = [], focus = []) {
  const { groups } = classify('logistics', supply.update(sites, Float32Array.from(pairs), buildings, zoom, Float32Array.from(focus)));
  supply.draw(groups, layers.logistics.bands, filter);
  return groups;
}

const band = label => layers.logistics.bands.findIndex(b => b.label === label);

test('traffic recolours retained lanes, putting the slow one on top, and drops removed roads', () => {
  const layer = new Container();
  const traffic = new TrafficOverlay(layer, 2);
  traffic.setLanes(Float32Array.of(2, 0, 0, 10, 0, 2, 10, 0, 0, 0));
  drawTraffic(traffic, [0, 100], 1);
  assert.deepEqual(traffic.position(0), { x: 5, y: 0 });
  const first = layer.children[1], last = layer.children.at(-1);
  const original = first.geometry.indices.slice();
  const other = last.geometry.indices.slice();
  assert(original.length && other.length);
  assert.notDeepEqual(original, other);
  drawTraffic(traffic, [0, 100], 1, 5);
  assert(!first.visible && last.visible);
  const vertices = first.vertices;
  drawTraffic(traffic, [100, 0], 1);
  assert(first.visible && last.visible);
  assert.deepEqual(first.geometry.indices, other);
  assert.deepEqual(last.geometry.indices, original);
  assert.equal(first.vertices, vertices);
  const width = Math.abs(vertices[1] - vertices[3]);
  drawTraffic(traffic, [100, 0], 0.1);
  assert.equal(first, layer.children[1]);
  assert(Math.abs(first.vertices[1] - first.vertices[3]) > width);
  traffic.setLanes(new Float32Array());
  drawTraffic(traffic, [], 1);
  assert.equal(layer.children.length, 0);
});

test('Canvas overlays follow raised roads through edits even when their colours stay the same', () => {
  const layer = new Container();
  const traffic = new CanvasTrafficOverlay(layer, { at: 1 }, 2);
  const roads = Float32Array.of(2, 0, 6, 0, 0, 10, 0, 3, 0, 12, 20, 0, 25, 5, 30, 0);
  traffic.setLanes(roads, lane => lane === 1);
  drawTraffic(traffic, [0, 0], 1);
  assert.equal(traffic.position(0), undefined);
  assert.deepEqual(traffic.position(1), { x: 25, y: 5 });
  assert(layer.getLocalBounds().minX > 10);
  traffic.setLanes(roads, lane => lane === 0);
  drawTraffic(traffic, [0, 0], 1);
  assert.deepEqual(traffic.position(0), { x: 5, y: 0 });
  assert(layer.getLocalBounds().maxX < 20);
  traffic.setLanes(new Float32Array());
  drawTraffic(traffic, [], 1);
  assert.equal(layer.getLocalBounds().width, 0);
});

test('supply stays exact for small networks, culls distant lines and tints without rebuilding', () => {
  const supply = new Logistics();
  const sites = Float32Array.of(0,0,1,0,1, 100,0,0,1,0, 100,100,0,2,0);
  drawSupply(supply, sites, 1, 1);
  assert(!supply.grouped);
  assert.equal(supply.layer.children.length, 1);
  const line = supply.layer.children[0];
  const colour = line.tint;
  drawSupply(supply, sites, 1, 1, 0);
  assert(!line.renderable);
  drawSupply(supply, sites, 1, 1, -1, [0, 1, 0.9, 20]);
  assert.equal(line, supply.layer.children[0]);
  assert(line.renderable);
  assert.notEqual(line.tint, colour);
  supply.cull({left: 20, right: 80, top: -20, bottom: 20});
  assert(line.visible);
  supply.cull({left: 400, right: 500, top: 0, bottom: 20});
  assert(!line.visible);
  drawSupply(supply, new Float32Array(), 2, 1);
  assert.equal(supply.layer.children.length, 0);
});

test('each buyer shows its own evidence, so a cut-off one never borrows the supplier health', () => {
  const supply = new Logistics();
  // A farm, a shop it delivered to, a cut-off shop, a full mill and a shop it could serve.
  const sites = Float32Array.of(0,0,1,0,1, 100,0,0,1,0, 0,100,0,1,0, -100,0,0,1,0, 0,-100,0,1,0);
  const pairs = [0,1,0.9,30, 0,2,-3,-1, 0,3,-2,-1];
  const groups = drawSupply(supply, sites, 1, 1, -1, pairs);
  assert.deepEqual([...groups], ['Flowing', 'No route', 'Buyer full', 'Could supply'].map(band));
  assert.equal(drawSupply(supply, sites, 1, 1, -1, [0,1,0,-1])[0], band('On the way'));
});

test('find follows each freight link even when two start at the same supplier', () => {
  const supply = new Logistics();
  drawSupply(supply, Float32Array.of(0,0,1,0,1, 100,0,0,1,0, 0,100,0,1,0), 1, 1);
  assert.notDeepEqual(supply.position(0), supply.position(1));
  assert.equal(supply.position(0).x, 50);
  assert.equal(supply.position(1).y, 50);
});

test('districts limit dense supply graphs and show the best evidence between two areas', () => {
  const data = [];
  for (let i=0; i<200; i++) data.push(i,0,1,0,1, 1000+i,0,0,1,0);
  const sites = new Float32Array(data);
  const supply = new Logistics();
  let groups = drawSupply(supply, sites, 0, 0.2);
  assert(supply.grouped);
  assert(supply.layer.children.length < 500);
  assert(groups.every(group => group === band('Could supply')));
  const cut = [];
  for (let i=0; i<200; i++) for (let j=0; j<200; j++) cut.push(2*i, 2*j+1, -3, -1);
  groups = drawSupply(supply, sites, 0, 0.2, -1, cut);
  assert(groups.every(group => group === band('No route')));
  cut.push(0, 1, 0.2, 10);
  groups = drawSupply(supply, sites, 0, 0.2, -1, cut);
  assert.equal(groups.filter(group => group === band('Poor')).length, 1);
});

test('a picked building shows only its own freight, each line named with its goods, way and age', () => {
  const names = ['Grain', 'Fish', 'Iron ore', 'Steel', 'Food'];
  const supply = new Logistics(resource => names[resource]);
  // A farm, a fishing harbour, a food factory that takes both and a shop, a mine and a mill.
  const sites = Float32Array.of(0,0,1,0,1, 0,100,2,0,1, 100,0,16,3,1, 200,0,0,24,0, 300,0,4,0,1, 400,0,8,4,1);
  const pairs = [0,2,1,45, 1,2,-3,-1, 2,3,0,-1];
  let groups = drawSupply(supply, sites, 1, 1, -1, pairs);
  const all = supply.layer.children.length;
  groups = drawSupply(supply, sites, 1, 1, -1, pairs, [100, 0]);
  assert.equal(supply.focused, true);
  assert.equal(groups.length, 3);
  assert(all > 3);
  const labels = supply.captions.children.map(label => label.text);
  assert.deepEqual(labels.sort(), [
    'Fish in · no route', 'Food out · on the way', 'Grain in · 4 h 30 min ago',
  ]);
  drawSupply(supply, sites, 1, 1, -1, pairs, []);
  assert.equal(supply.focused, false);
  assert.equal(supply.captions.children.length, 0);
});

test('colour boundaries match the key and an empty building is not an unhappy home', () => {
  const cases = [
    ['traffic', [0, 5.9, 6, 12, 20, 35, 60], [0, 0, 1, 2, 3, 4, 5]],
    ['congestion', [1, 1.25, 1.6, 2.2, 3, 5], [0, 1, 2, 3, 4, 5]],
    ['usage', [0, 1, 2, 3, 5, 6], [0, 1, 1, 2, 2, 3]],
    ['mood', [-1, 0, 0.4, 0.7, 1], [-1, 0, 1, 2, 2]],
    ['logistics', [-3, -2, -1, 0, 0.29, 0.3, 0.7], [0, 1, 2, 3, 4, 5, 6]],
  ];
  for (const [layer, values, expected] of cases) {
    const { groups, counts } = classify(layer, Float32Array.from(values));
    assert.deepEqual([...groups], expected, layer);
    assert.deepEqual(counts, counts.map((_, i) => expected.filter(n => n === i).length));
  }
});

test('read each plot effect separately and keep unknown distinct from zero', () => {
  const values = Float32Array.of(-1, -1, 0, 0, 0.03, 0.1, 1, 0.1, -1);
  assert.deepEqual([...classify('access', values).groups], [0, 1, 2]);
  assert.deepEqual([...classify('noise', values).groups], [0, 2, 3]);
  assert.deepEqual([...classify('air', values).groups], [1, 3, 0]);
});
