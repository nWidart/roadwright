import test from 'node:test';
import assert from 'node:assert/strict';
import { periods, trial } from './progression.mjs';

const empty = () => Array.from({ length: 24 }, () => Array(6).fill(0));
test('overnight shifts can outweigh office hours, including missed shifts', () => {
  const hours = empty();
  hours[8] = [3, 3, 2, 1, 3, 0];
  hours[23] = [4, 1, 1, 0, 0, 4];
  hours[1] = [2, 1, 0, 0, 0, 2];
  const { morning, evening, busiest } = periods(hours);
  assert.equal(morning.total, 3);
  assert.equal(evening.total, 0);
  assert.equal(busiest.total, 6);
  assert.equal(busiest.onTime, 2);
  assert.equal(busiest.production, 6);
  hours[8][0] = 7;
  assert.equal(periods(hours).busiest.office, 3);
});

test('a lull cannot erase missed shifts, a queue or lost access', () => {
  const hours = empty();
  const sample = { history: 0.6, live: 1, hours, blocked: false };
  const n = [5, 1, 0, 0, 1, 0, 0, 0, 0.75, 0.78, 0.6, 0.8, 0, 1, 1, 1];
  assert.equal(trial(n, sample).rolling, 'sparse');
  hours[8] = [10, 4, 2, 0, 3, 7];
  assert.equal(trial(n, sample).rolling, 'shifts');
  assert.equal(trial(n, sample).history, 'flow');
  hours[8][1] = 10;
  assert.equal(trial(n, sample).rolling, 'pass');
  assert.equal(trial(n, { ...sample, live: 0.4 }).rolling, 'queue');
  assert.equal(trial(n, { ...sample, blocked: true }).rolling, 'access');
  n[0] = 2;
  sample.challenge = { done: true };
  assert.equal(trial(n, sample).current, 'pass');
  assert.equal(trial(n, sample).rolling, 'new shifts');
});

test('short commutes need no lane samples, sparse shifts expose a false stall', () => {
  const hours = empty();
  const sample = { history: 1, live: null, hours, blocked: false };
  const n = [8, 1, 0, 0, 1, 0, 0, 0, 0.72, 1, 0.85, 1, 0, 1, 1, 1];
  hours[22] = [2, 2, 0, 0, 0, 2];
  assert.deepEqual(trial(n, sample), {
    current: 'pass', history: 'pass', rolling: 'sparse', completed: 'sparse',
  });
  hours[23] = [3, 3, 0, 0, 0, 3];
  assert.equal(trial(n, sample).rolling, 'pass');
  assert.equal(trial(n, sample).completed, 'sparse');
  assert.equal(trial(n, sample, periods(hours).busiest).completed, 'pass');
});

test('two edits and a reload preserve compact attendance without issuing a new goal', async () => {
  const { Sim, initSync, steps_per_day } = await import('../../target/landscape/sim_wasm.js');
  const { readFileSync } = await import('node:fs');
  const { developNetwork, seed } = await import('./network-start.mjs');
  const { builder } = await import('./layout.mjs');
  initSync({ module: readFileSync(new URL('../../target/landscape/sim_wasm_bg.wasm', import.meta.url)) });
  const town = Sim.generated(seed);
  const shifts = sim => periods(JSON.parse(sim.progression_sample()).hours).all;
  try {
    town.set_generated_play(true);
    developNetwork(town, false, sim => {
      for (let i = 0; i < steps_per_day(); i++) sim.step();
    });
    const before = shifts(town);
    assert.ok(before.total > 0 && before.onTime / before.total > .9);
    const node = town.junction_at(45, 0, 4);
    town.set_phase_green(node, 0, 16);
    assert.equal(JSON.parse(town.light_plan(node)).phases[0].green, 16);
    builder(town, seed, { roads: 0 }).road(-160, 145, -160, 290);
    assert.deepEqual(shifts(town), before);
    const copy = Sim.load(town.save());
    try {
      copy.set_generated_play(true);
      assert.deepEqual(shifts(copy), before);
      assert.equal(copy.city_level(), town.city_level());
      if (copy.city_level() >= 5) assert.equal(JSON.parse(copy.mission_card()).challenge, null);
    } finally { copy.free(); }
  } finally { town.free(); }
});
