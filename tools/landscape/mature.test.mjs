import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { Sim, initSync, steps_per_day } from '../../app/src/pkg/sim_wasm.js';
import { builder } from './layout.mjs';

initSync({ module: readFileSync(new URL('../../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

test('a mature generated town follows the same driving plans across a full day and reload', t => {
  const town = Sim.generated(2);
  town.set_generated_play(true);
  const day = steps_per_day();
  const log = { roads: 0, buildings: 0, tiles: 0, refusedSites: 0 };
  const layout = builder(town, 2, log);
  let built = 0;
  try {
    for (let d = 0; d < 40 && built < 16; d++) {
      if (town.city_level() > built) layout.develop(built = town.city_level());
      for (let tick = 0; tick < day; tick++) town.step();
    }
    assert.equal(built, 16, 'Level 16 batch not placed within 40 days');
    t.diagnostic(JSON.stringify({ clock: town.clock(), people: town.glance()[0], ...log }));
    const bytes = town.save();
    const planner = Sim.load(bytes);
    const follower = Sim.load(bytes);
    try {
      for (const copy of [planner, follower]) {
        assert.equal(copy.generated_play(), false);
        copy.set_generated_play(true);
        assert.deepEqual(copy.save(), bytes);
      }
      const revision = follower.edit_revision();
      for (let tick = 0; tick < day; tick++) {
        town.step();
        assert(follower.follow_step(revision, planner.plan_step()));
      }
      // Compare both copies with the uninterrupted simulation.
      assert.deepEqual(follower.save(), planner.save());
      assert.deepEqual(follower.save(), town.save());
      t.diagnostic(JSON.stringify({ clock: town.clock(), payroll: Array.from(town.last_day()).slice(0, 3) }));
    } finally {
      planner.free();
      follower.free();
    }
  } finally { town.free(); }
});
