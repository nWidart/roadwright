// Run with node --test app/test/levels.test.mjs after building the game.
import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';
import tuning from '../../tuning/buildings.json' with { type: 'json' };
import { Sim } from './hamlet.mjs';

const root = fileURLToPath(new URL('../', import.meta.url));
const load = async (path) => (await runnerImport(path, { root, configFile: false })).module;
const { drawBuildings } = await load('./src/map/buildings.ts');
const { Faces } = await load('./src/map/solids.ts');
const streets = await load('./src/map/streets.ts');
const catalogue = Object.values(tuning.models).map((model, i) => ({ ...model, kind: Math.min(3, Math.floor(i / 3)) }));

const graphics = () => ({ clear() {}, poly() { return this; }, stroke() { return this; }, fill() { return this; } });

// The highest point of every design of a model, chimneys included.
function tallest(model) {
  const { width, depth } = catalogue[model];
  let top = 0;
  for (let design = 0; design < 200; design++) {
    const faces = new Faces();
    drawBuildings(graphics(), graphics(), new Float32Array([0, 0, 0, model, width, depth]), catalogue, 2,
      { faces, ends: [], closed: new Set() }, [design]);
    for (let i = 2; i < faces.vertices.length; i += 3) top = Math.max(top, faces.vertices[i]);
  }
  return top;
}

test('a road one level up passes above the roof of every one-floor home and shop', () => {
  const level = new Sim().level_height();
  // Small homes, then the corner shop.
  for (const model of [0, 3]) {
    const top = tallest(model);
    assert.ok(top > 5, `model ${model} has walls and a roof`);
    assert.ok(top < level, `model ${model} stands ${top.toFixed(2)} m, a level is ${level} m`);
  }
});

test('piers grow thicker the higher the road they hold', () => {
  const { viaduct } = streets;
  const level = 9;
  /** The widest foot of a pier on the north side of a deck along x, m from its middle. */
  const foot = height => {
    const deck = Float32Array.of(2, 0, 8, 30, 30, 0, 0, height, 200, 0, height);
    const faces = viaduct(deck, new Float32Array(), level, 3.5);
    let widest = 0;
    for (let i = 0; i < faces.vertices.length; i += 3) {
      // Feet stand on the ground. Soft shades round them lie there too.
      if (faces.vertices[i + 2] !== 0 || faces.light[i] < 0 || faces.vertices[i + 1] < 0) continue;
      widest = Math.max(widest, Math.abs(faces.vertices[i + 1] - (4 - 0.3)));
    }
    return widest;
  };
  const [one, two] = [foot(1), foot(2)];
  assert.ok(one > 0.5, `${one} m`);
  assert.ok(two > one + 0.15, `a pier two levels up is ${two} m across its foot, one level up ${one} m`);
});
