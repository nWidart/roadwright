import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { initSync, Sim } from '../src/pkg/sim_wasm.js';

initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

function loadPlaytest(level) {
  const file = new URL(`../src/towns/playtests/level-${level}.json`, import.meta.url);
  const { game, people } = JSON.parse(readFileSync(file, 'utf8'));
  return { sim: Sim.load(Buffer.from(game, 'base64')), people };
}

for (const level of [5, 10, 18, 25, 100]) {
  test(`level ${level} opens in progress with traffic and the next building batch`, () => {
    const { sim, people } = loadPlaytest(level);
    assert.equal(sim.free_build(), false);
    assert(sim.deck_enabled() && sim.budget() > 0);
    assert(sim.vehicle_count() > 0);
    const [city, , remaining, built, , , , , target, flow, , , , , total] = sim.mission_numbers();
    assert.equal(city, level);
    assert(built > remaining && remaining > 0);
    assert.equal(total, remaining);
    assert(flow >= target);
    if (level >= 18) {
      const roads = sim.roads();
      let motorways = 0;
      for (let i = 0; i < roads.length; i += 3 + 2 * roads[i]) {
        if (Math.round(roads[i + 1] * 3.6) === 120) motorways++;
      }
      assert(motorways >= 2 && sim.raised_roads().length > 0);
    }
    for (let i = 0; i < 50; i++) sim.step();
    assert.deepEqual([...sim.glance().slice(0, 2)], [people, level]);
    sim.free();
  });
}

test('the level 100 city has residents and workplaces across the whole map', () => {
  const { sim } = loadPlaytest(100);
  const [, x, y, size, radius] = sim.tile_info();
  const tiles = sim.unlocked_tiles();
  assert.equal(tiles.length, 2 * (2 * radius + 1) ** 2);
  const buildings = sim.buildings();
  for (let t = 0; t < tiles.length; t += 2) {
    let homes = 0, jobs = 0;
    for (let i = 0; i < buildings.length; i += 6) {
      if (Math.round((buildings[i] - x) / size) !== tiles[t] ||
          Math.round((buildings[i + 1] - y) / size) !== tiles[t + 1]) continue;
      if (buildings[i + 3] < 3) homes++;
      else jobs++;
    }
    assert(homes >= 10 && jobs >= 10, `too few homes or jobs in ${tiles[t]},${tiles[t + 1]}`);
  }
  sim.free();
});

test('both carriageways in Alderhaven connect through to the ring', () => {
  const { sim } = loadPlaytest(100);
  const roads = sim.roads();
  const ends = new Map();
  const motorway = new Set();
  for (let i = 0; i < roads.length; i += 3 + 2 * roads[i]) {
    // Each end of a motorway must meet another road or a pair of ramps.
    for (const j of [i + 3, i + 1 + 2 * roads[i]]) {
      const point = [Math.round(roads[j]), Math.round(roads[j + 1])].join(',');
      ends.set(point, (ends.get(point) ?? 0) + 1);
      if (Math.round(roads[i + 1] * 3.6) === 120) motorway.add(point);
    }
  }
  assert(motorway.size > 0);
  for (const point of motorway) assert(ends.get(point) >= 2, `motorway ends at ${point}`);
  sim.free();
});
