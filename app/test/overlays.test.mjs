import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';
import { Container } from 'pixi.js';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: { TrafficOverlay } } = await runnerImport('./src/map/traffic.ts', { root, configFile: false });
const { module: { Logistics } } = await runnerImport('./src/map/logistics.ts', { root, configFile: false });

test('traffic recolours retained lanes, putting the slow one on top, and drops removed roads', () => {
  const layer = new Container();
  const traffic = new TrafficOverlay(layer, 2);
  traffic.setLanes(Float32Array.of(2, 0, 0, 10, 0, 2, 10, 0, 0, 0));
  traffic.draw([0, 100], 1);
  const first = layer.children[1], last = layer.children.at(-1);
  const original = first.geometry.indices.slice();
  const other = last.geometry.indices.slice();
  assert(original.length && other.length);
  assert.notDeepEqual(original, other);
  const vertices = first.vertices;
  traffic.draw([100, 0], 1);
  assert.deepEqual(first.geometry.indices, other);
  assert.deepEqual(last.geometry.indices, original);
  assert.equal(first.vertices, vertices);
  const width = Math.abs(vertices[1] - vertices[3]);
  traffic.draw([100, 0], 0.1);
  assert.equal(first, layer.children[1]);
  assert(Math.abs(first.vertices[1] - first.vertices[3]) > width);
  traffic.setLanes(new Float32Array());
  traffic.draw([], 1);
  assert.equal(layer.children.length, 0);
});

test('supply stays exact for small networks, culls distant lines and tints without rebuilding', () => {
  const supply = new Logistics();
  const sites = Float32Array.of(0,0,1,0,1, 100,0,0,1,0, 100,100,0,2,0);
  supply.update(sites, 1, 1);
  assert(!supply.grouped);
  assert.equal(supply.layer.children.length, 1);
  const line = supply.layer.children[0];
  const colour = line.tint;
  sites[4] = 0;
  supply.update(sites, 1, 1);
  assert.equal(line, supply.layer.children[0]);
  assert.notEqual(line.tint, colour);
  supply.cull({left: 20, right: 80, top: -20, bottom: 20});
  assert(line.visible);
  supply.cull({left: 400, right: 500, top: 0, bottom: 20});
  assert(!line.visible);
  supply.update(new Float32Array(), 2, 1);
  assert.equal(supply.layer.children.length, 0);
});

test('districts limit dense supply graphs and keep the worst health per resource', () => {
  const data = [];
  for (let i=0; i<200; i++) data.push(i,0,1,0,1, 1000+i,0,0,1,0);
  data[4] = 0;
  const supply = new Logistics();
  supply.update(new Float32Array(data), 0, 0.2);
  assert(supply.grouped);
  assert(supply.layer.children.length < 500);
  assert(supply.layer.children.some(line => line.tint === 0xee4a3c));
});
