// Take only the drawing geometry from the demo town. The public site never
// needs to load a save or start the game engine.
import { readFileSync } from 'node:fs';
import { initSync, Sim } from '../src/pkg/sim_wasm.js';

const read = path => readFileSync(new URL(path, import.meta.url));

function points(values, start, count) {
  const result = [];
  for (let i = 0; i < count; i++) {
    const x = Math.round(values[start + i * 2] * 10) / 10;
    const y = Math.round(values[start + i * 2 + 1] * 10) / 10;
    // Keep both ends. The simulation samples bends more finely than we need.
    if (i && i < count - 1 && Math.hypot(x - result.at(-2), y - result.at(-1)) < 8) continue;
    result.push(x, y);
  }
  return result;
}

export function alderhaven() {
  const town = JSON.parse(read('../src/towns/playtests/level-100.json'));
  initSync({ module: read('../src/pkg/sim_wasm_bg.wasm') });
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  const roads = [], plots = [], water = [];
  const streets = sim.roads(), buildings = sim.buildings(), terrain = sim.terrain();
  sim.free();

  for (let i = 0; i < streets.length; i += 3 + 2 * streets[i]) {
    const speed = Math.round(streets[i + 1] * 3.6);
    roads.push([speed, Math.round(streets[i + 2]), points(streets, i + 3, streets[i])]);
  }
  for (let i = 0; i < buildings.length; i += 6) {
    plots.push(Array.from(buildings.subarray(i, i + 6), n => Math.round(n * 1000) / 1000));
  }
  for (let i = 0; i < terrain.length; i += 3 + 2 * terrain[i + 2]) {
    if (terrain[i] === 0 || terrain[i] === 2) {
      water.push([Math.round(terrain[i + 1]), points(terrain, i + 3, terrain[i + 2])]);
    }
  }
  return { roads, plots, water, people: town.people };
}
