import assert from 'node:assert/strict';
import test from 'node:test';
import { hamlet, speed, street } from './hamlet.mjs';
import { builder } from '../../tools/landscape/layout.mjs';
import { Sim, steps_per_day } from '../src/pkg/sim_wasm.js';

const card = sim => JSON.parse(sim.mission_card());

test('only generated towns offer a cross-block worker, and undo removes the junction', () => {
  const sim = hamlet('two');
  for (let i = 0; i < 500; i++) sim.step();
  sim.set_generated_play(true);
  assert.equal(card(sim).journey, null);
  for (const y of [425, 295]) sim.road_click(265, y, 4, false, true, speed);
  sim.road_stop();
  const trip = card(sim).journey;
  assert.ok(trip.worker);
  assert.deepEqual(trip.junction.map(Math.round), [265, 425]);
  sim.set_generated_play(false);
  assert.equal(card(sim).journey, null);
  sim.set_generated_play(true);
  assert(sim.undo());
  assert.equal(card(sim).journey, null);
});

test('first arrival survives a missed hint and reload without changing the save', () => {
  const sim = hamlet('branch');
  sim.set_generated_play(true);
  let underway = false;
  for (let i = 0; i < 12000; i += 10) {
    for (let j = 0; j < 10; j++) sim.step();
    const { journey, challenge } = card(sim);
    if (journey?.state === 'driving') underway = true;
    if (!challenge.done) {
      assert.notEqual(journey?.state, 'arrived');
      continue;
    }
    assert(underway);
    assert.equal(journey.state, 'arrived');
    const bytes = sim.save();
    const loaded = Sim.load(bytes);
    loaded.set_generated_play(true);
    assert.equal(card(loaded).journey.state, 'arrived');
    assert.deepEqual(loaded.save(), bytes);
    return;
  }
  assert.fail('No drive to work');
});

test('a one-way return needs a repair even before the first departure', () => {
  const sim = hamlet('east');
  sim.set_generated_play(true);
  sim.set_road_lanes(1, 1);
  for (const y of [425, 295]) sim.road_click(265, y, 4, false, true, speed);
  sim.road_stop();
  for (let i = 0; i < 10; i++) sim.step();
  assert.equal(card(sim).journey.state, 'return');
  assert.equal(card(sim).challenge.done, false);
});

test('street suggestion leaves the live game untouched and reserves room for a branch and farm', async () => {
  const { suggestStreet } = await import('../src/progress/street.ts');
  const sim = Sim.made_up(3733755443);
  sim.set_generated_play(true);
  const bytes = sim.save();
  const { x, y, cost } = suggestStreet(sim);
  assert.deepEqual(sim.save(), bytes);
  const cash = sim.budget();
  street(sim, x - 175, x + 175, y);
  assert.equal(cash - sim.budget(), cost);
  for (const b of [y, y + 100]) sim.road_click(x, b, 4, false, true, speed);
  sim.road_stop();
  assert(sim.build_place(x + 110, y - 20, 9));
});

test('new shifts and shop deliveries use current placements and real trips', () => {
  const seed = 3733755443;
  const sim = Sim.made_up(seed);
  sim.set_generated_play(true);
  const layout = builder(sim, seed, { roads: 0, buildings: 0 });
  layout.develop(1);
  let shift = false, delivery = false;
  for (let i = 0; i < 15000; i++) {
    sim.step();
    if (sim.take_level_up().length) {
      if (sim.city_level() === 4) break;
      assert.equal(card(sim).journey, null);
      assert.deepEqual(card(sim).shops, []);
      layout.develop(sim.city_level());
    }
    if (i % 25) continue;
    const { journey, shops, challenge } = card(sim);
    if (sim.city_level() === 2 && journey?.shift) {
      assert.match(challenge.tally, /yesterday|Pending/);
      shift = true;
    }
    if (sim.city_level() === 3) {
      assert.equal(shops.length, 2);
      if (shops.some(s => s.incoming && !s.supplied)) delivery = true;
      if (delivery && shops.some(s => s.supplied)) break;
    }
  }
  assert(shift);
  assert(delivery);
  assert(card(sim).shops.some(s => s.supplied));
});

test('late placement points to the scheduled shift and a skipped hint still records the drive', () => {
  const seed = 3733755443;
  const sim = Sim.made_up(seed);
  sim.set_generated_play(true);
  for (let i = 0; i < steps_per_day() / 2; i++) sim.step();
  builder(sim, seed, { roads: 0, buildings: 0 }).develop(1);
  sim.step();
  const next = card(sim).journey;
  assert.equal(next.state, 'scheduled');
  assert.match(next.shift, /^Day 1 · 22:00$/);
  for (let i = 0; i < 500; i++) sim.step();
  assert.equal(card(sim).journey.state, 'arrived');
});
