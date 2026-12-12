import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { initSync, Sim } from '../src/pkg/sim_wasm.js';

initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

for (const level of [5, 10, 18, 25]) {
  test(`level ${level} opens in progress with traffic and the next building batch`, () => {
    const file = new URL(`../src/towns/playtests/level-${level}.json`, import.meta.url);
    const { game, people } = JSON.parse(readFileSync(file, 'utf8'));
    const sim = Sim.load(Buffer.from(game, 'base64'));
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
