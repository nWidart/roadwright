// Fixed sites relative to the starting tile, with no free roads or forced trips.
import assert from 'node:assert/strict';
import { Sim } from '../../target/landscape/sim_wasm.js';
import { builder } from './layout.mjs';
import { observe } from './replay.mjs';

function develop(seed, layout) {
  const town = Sim.generated(seed);
  town.set_generated_play(true);
  const [, x, y] = town.tile_info();
  const rows = [0, 120, -120, 240, -240, 360, -360];
  const log = { roads: 0 };
  const { road } = builder(town, seed, log);
  const streets = [];
  const days = [];
  const queues = new Map();
  function street(a, b, c, d) {
    try {
      road(x + a, y + b, x + c, y + d);
      if (b === d) streets.push([a, b, c]);
      return true;
    } catch (error) {
      if (!error.message.startsWith('Road refused')) throw error;
      return false;
    }
  }
  function place(model) {
    // Put shops across town from farms. The spread layouts move offices too.
    const east = layout !== 'compact' && model >= 3 && model < (layout === 'freight' ? 6 : 9);
    for (const [left, row, right] of streets) {
      for (let i = left + 18; i < right - 12; i += 6) {
        const site = east ? -i : i;
        for (const offset of [-16, 16, -20, 20]) {
          if (town.build_place(x + site, y + row + offset, model)) {
            town.build_end();
            return true;
          }
        }
      }
    }
    return false;
  }
  try {
    assert.equal(town.budget(), 3000);
    assert.ok(town.deck_enabled() && !town.free_build());
    const result = { seed, layout, days };
    for (const row of rows) {
      if (!street(-320, row, 320, row)) continue;
      if (row && !street(0, 0, 0, row)) continue;
      if (streets.length >= 2) break;
    }
    let built = 0;
    for (let day = 1; day <= 9; day++) {
      if (town.city_level() > built) {
        built = town.city_level();
        if (built > 1) {
          const row = rows.find(r => !streets.some(s => s[1] === r));
          if (row !== undefined && street(-320, row, 320, row)) street(0, 0, 0, row);
        }
        result.unplaced = [];
        for (const model of [10, 11, 12, 9, 0, 1, 2, 3, 4, 5, 6, 7, 8, 13, 14, 15]) {
          while (town.deck_counts()[model]) {
            if (place(model)) continue;
            result.unplaced.push(model);
            break;
          }
        }
      }
      if (day === 5 && layout === 'bus') {
        const stops = [...town.bus_stop(x - 240, y, 35), ...town.bus_stop(x + 240, y, 35)];
        if (stops.length === 4) result.line = town.set_bus_service(0, stops, [4, 2, 11, 1, 16, 2, 23, 1], 5);
      }
      const { level, people, deliveries, cash, peakWaiting, rides, workers, onTime, recurring } = observe(town, queues);
      days.push({ level, people, deliveries, cash, peakWaiting, rides, workers, onTime });
      if (recurring && !result.repair) {
        const node = town.junction_at(x, y, 4);
        if (node >= 0) {
          town.set_lights(node, true);
          if (town.has_lights(node)) result.repair = day;
        }
      }
    }
    result.roads = log.roads;
    result.challenge = JSON.parse(town.mission_card()).challenge;
    return result;
  } finally { town.free(); }
}

for (let seed = 1; seed <= 10; seed++) {
  for (const layout of ['compact', 'freight', 'spread', 'bus']) console.log(JSON.stringify(develop(seed, layout)));
}
