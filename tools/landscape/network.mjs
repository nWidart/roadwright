import assert from 'node:assert/strict';
import { pathToFileURL } from 'node:url';
import { developNetwork, seed } from './network-start.mjs';
import { builder } from './layout.mjs';
import { observe } from './replay.mjs';

// Use the same initialized bindings as observe, including its optional counters.
const { Sim, initSync, floats_per_vehicle } = await import(process.env.STOCK === '1'
  ? '../../app/src/pkg/sim_wasm.js' : '../../target/landscape/sim_wasm.js');
const { memory } = initSync();
const stride = floats_per_vehicle();
const edits = () => ({ roads: 0, buildings: 0, tiles: 0, refusedSites: 0 });
const junction = sim => sim.junction_at(45, 0, 4);
const signal = sim => JSON.parse(sim.light_plan(junction(sim)));
const green = sim => signal(sim).phases[0].green;
const market = ([x, y]) => Math.floor(x / 25) === 3 && Math.floor(y / 25) === 0;
const incoming = pairs => pairs.filter(([from, to]) => !market(from) && market(to)).length;

function letters(sim) {
  sim.letters();
  return sim.letter_notes().map((note, i) => {
    assert(sim.pick_letter(i));
    const help = sim.letter_help();
    const points = sim.inspect_noise_route().length / 2;
    sim.deselect();
    return { note, help, points };
  });
}

// Observe front bumpers near the junction, not unique trips or throughput.
function traffic(sim, row) {
  const count = sim.draw_count();
  const frame = new Float32Array(memory.buffer, sim.frame_ptr(), count * stride);
  for (let i = 0; i < frame.length; i += stride) {
    if (Math.hypot(frame[i] - 45, frame[i + 1]) > 7) continue;
    const type = frame[i + 8];
    if (type === 1 || type === 2) row.freightSeen = true;
    if (type === 3) row.busSeen = true;
  }
}

function trial(sim, midnight) {
  const days = [], queues = new Map();
  for (let day = 0; day < 3; day++) {
    const row = { freightSeen: false, busSeen: false, staff: [], farm: [] };
    const result = observe(sim, queues, (_, seconds) => {
      traffic(sim, row);
      if (seconds === 180) {
        row.calendarLoads = sim.delivery_count() - midnight;
        midnight = sim.delivery_count();
        row.daily = JSON.parse(sim.road_report());
        row.dailyComparison = sim.commute_change();
        row.letters = letters(sim);
      }
      if (seconds % 10) return;
      assert(sim.pick_building(80, 17));
      const { taken, shop_staff, shoppers, shopping } = JSON.parse(sim.inspect_building());
      row.staff.push({ taken, shop_staff, shoppers, shopping });
      assert(sim.pick_building(215, -20));
      row.farm.push(JSON.parse(sim.inspect_building()).stock);
      sim.deselect();
    });
    const report = JSON.parse(sim.area_report());
    const west = report.areas.find(area => area.name === 'West');
    const fromWest = pairs => pairs.filter(([from, to]) => market(to) &&
      west?.cells.some(([x, y]) => Math.floor(from[0] / 25) === x && Math.floor(from[1] / 25) === y)).length;
    days.push({ ...result, ...row, westArrivals: fromWest(report.arrivals), westVisits: fromWest(report.visits),
      westJobs: fromWest(report.commutes), marketJobs: incoming(report.commutes),
      marketArrivals: incoming(report.arrivals), marketVisits: incoming(report.visits),
      busVisits: incoming(report.busVisits), history: signal(sim).history,
      line: JSON.parse(sim.bus_history(1)).find(r => r.day === result.payDay) });
  }
  return days;
}

export function network(regional, warm = true) {
  const town = Sim.generated(seed);
  town.set_generated_play(true);
  try {
    const opening = [];
    let lastMidnight;
    const log = developNetwork(town, regional, sim => {
      opening.push(observe(sim, new Map(), (_, seconds) => {
        if (seconds === 180) lastMidnight = sim.delivery_count();
      }));
    });
    const bytes = town.save();
    const start = { level: town.city_level(), cash: town.budget(), people: town.glance()[0],
      clock: town.clock(), green: green(town), version: Buffer.from(bytes).readUInt32LE(), letters: letters(town) };
    const runs = {};
    for (const plan of ['wait', 'timing', 'bypass']) {
      const sim = Sim.load(bytes);
      try {
        sim.set_generated_play(true);
        assert.deepEqual(sim.save(), bytes);
        // Recreate a complete day of session-only evidence before editing.
        // An immediate edit after reload has no earlier commute to compare.
        let midnight = lastMidnight;
        let firstDay;
        if (warm) observe(sim, new Map(), (_, seconds) => {
          if (seconds !== 180) return;
          const total = sim.delivery_count();
          firstDay = { calendarLoads: total - midnight, reportedLoads: JSON.parse(sim.road_report()).loads };
          midnight = total;
        });
        const cash = sim.budget();
        const clock = sim.clock();
        if (plan === 'timing') sim.set_phase_green(junction(sim), 0, start.green + 4);
        if (plan === 'bypass') {
          const road = builder(sim, seed, edits()).road;
          if (regional) road(-470, 290, -180, 290);
          else road(-160, 145, -160, 290);
        }
        runs[plan] = { firstDay, clock, cash, cost: cash - sim.budget(), green: green(sim), days: trial(sim, midnight) };
      } finally {
        sim.free();
      }
    }
    return { seed, regional, log, opening, start, runs };
  } finally {
    town.free();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  for (const regional of [false, true]) console.log(JSON.stringify(network(regional, !process.argv.includes('--cold'))));
}
