// Run with the two archived web builds described in decisions.md.
// Build from scratch in each version, then replay identical v25 bytes too.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { builder } from './layout.mjs';
import { developNetwork, incoming, seed } from './network-start.mjs';
import { observe } from './replay.mjs';
import * as current from '../../target/landscape/sim_wasm.js';

async function archived(revision) {
  const pkg = new URL('../../target/final/' + revision + '/pkg/', import.meta.url);
  const api = await import(new URL('sim_wasm.js', pkg));
  api.initSync({ module: readFileSync(new URL('sim_wasm_bg.wasm', pkg)) });
  assert.equal(api.steps_per_day(), current.steps_per_day());
  assert.equal(api.step_seconds(), current.step_seconds());
  return api.Sim;
}

const versions = {
  main: await archived('b0f9335c'),
  feedback: await archived('8e28a61f'),
  accepted: current.Sim,
};

function regular(sim, version) {
  if (version !== 'main') {
    sim.set_generated_play(true);
    assert(sim.generated_play());
  }
  assert(sim.deck_enabled() && !sim.free_build());
}

function state(sim) {
  return { clock: sim.clock(), level: sim.city_level(), people: sim.glance()[0], cash: sim.budget() };
}

function assets(sim) {
  // Older lines had no shopping trips or shopping column.
  const history = JSON.parse(sim.bus_history(1)).map(row => ({ shopping: 0, ...row }));
  return [sim.deck_counts(), sim.roads(), sim.buildings(), sim.tile_info(), sim.bus_lines(), history];
}

function opening(version, regional) {
  const Sim = versions[version];
  const sim = version === 'main' ? Sim.made_up(seed) : Sim.generated(seed);
  try {
    regular(sim, version);
    const days = [];
    const edits = developNetwork(sim, regional, town => days.push(observe(town)));
    return { bytes: sim.save(), start: state(sim), assets: assets(sim), days, edits };
  } finally { sim.free(); }
}

function replay(version, source, regional, plan) {
  const Sim = versions[version];
  const sim = Sim.load(source.bytes);
  try {
    regular(sim, version);
    assert.deepEqual(state(sim), source.start);
    assert.deepEqual(assets(sim), source.assets);
    const bytes = sim.save();
    if (version !== 'main') assert.throws(() => versions.main.load(bytes), /version/);
    const copy = Sim.load(bytes);
    try {
      regular(copy, version);
      assert.deepEqual(copy.save(), bytes);
    } finally { copy.free(); }
    const warm = observe(sim);
    const start = state(sim);
    const node = sim.junction_at(45, 0, 4);
    assert(sim.has_lights(node));
    if (plan === 'timing') sim.set_phase_green(node, 0, 16);
    assert.equal(JSON.parse(sim.light_plan(node)).phases[0].green, plan === 'timing' ? 16 : 12);
    if (plan === 'bypass') {
      const road = builder(sim, seed, { roads: 0 }).road;
      if (regional) road(-470, 290, -180, 290);
      else road(-160, 145, -160, 290);
    }
    const cost = start.cash - sim.budget();
    assert.equal(cost, plan === 'bypass' ? (regional ? 290 : 145) : 0);
    const queues = new Map();
    const days = Array.from({ length: 3 }, () => {
      const day = observe(sim, queues);
      const visits = JSON.parse(sim.area_report()).visits;
      day.marketVisits = incoming(visits);
      return day;
    });
    return { version, regional, plan, saveVersion: Buffer.from(bytes).readUInt32LE(), warm, start, cost, days };
  } finally { sim.free(); }
}

for (const regional of [false, true]) {
  const main = opening('main', regional);
  const protectedBytes = main.bytes.slice();
  assert.equal(Buffer.from(main.bytes).readUInt32LE(), 25);
  for (const version of Object.keys(versions)) {
    const sources = { original: main };
    if (version !== 'main') sources.fresh = opening(version, regional);
    for (const [origin, source] of Object.entries(sources)) {
      let start;
      for (const plan of ['wait', 'timing', 'bypass']) {
        const run = replay(version, source, regional, plan);
        start ??= run.start;
        assert.deepEqual(run.start, start);
        console.log(JSON.stringify({ origin, opening: source.days, edits: source.edits, ...run }));
      }
    }
  }
  assert.deepEqual(main.bytes, protectedBytes);
}
