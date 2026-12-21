import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { initSync, Sim, steps_per_day, step_seconds } from '../app/src/pkg/sim_wasm.js';
import { queues } from './measured-report.mjs';

initSync({ module: readFileSync('app/src/pkg/sim_wasm_bg.wasm') });
const [mode, dir] = process.argv.slice(2);
const levels = mode === 'traffic' ? [10, 25] : [5, 10, 18, 25, 100];
for (const level of levels) {
  const town = JSON.parse(readFileSync('app/src/towns/playtests/level-' + level + '.json'));
  const file = dir + '/level-' + level;
  // Loading bytes alone does not restore the web session's map type.
  // The same harness also measures older builds without this switch.
  function load(bytes) {
    const sim = Sim.load(bytes);
    sim.set_generated_play?.(typeof town.map === 'number' && !town.sandbox);
    return sim;
  }
  const sim = load(mode === 'restore' ? readFileSync(file) : Buffer.from(town.game, 'base64'));
  if (mode === 'traffic') {
    const days = [];
    const sample = queues();
    const rides = () => JSON.parse(sim.bus_lines()).reduce((sum, line) => sum + line.completed, 0);
    const second = Math.round(1 / step_seconds());
    const ticks = steps_per_day();
    for (let day = 0; day < 50; day++) {
      const deliveries = sim.delivery_count(), buses = rides();
      const hourly = Array(24).fill(null);
      let delay = 0, jam = 0;
      for (let tick = 1; tick <= ticks; tick++) {
        sim.step();
        if (tick % second) continue;
        if (tick % (ticks / 24) === 0) {
          const hour = Number(sim.clock().match(/(\d+):/)[1]);
          // A completed drive guarantees the mission flow has a reading
          // even when the new batch of buildings has no occupants yet.
          if (sim.glance()[3] >= 0) hourly[hour] = 100 * sim.mission_numbers()[9];
        }
        const lanes = sim.lane_delays();
        delay = Math.max(delay, ...lanes);
        jam = Math.max(jam, sample(lanes));
      }
      const [people, , , commute, drive, happy] = sim.glance();
      const mission = sim.mission_numbers();
      days.push({
        hourly, people, drive: drive < 0 ? null : drive, happiness: happy < 0 ? null : happy * 100,
        workers: sim.last_day()[2], deliveries: sim.delivery_count() - deliveries,
        rides: rides() - buses, flow: commute >= 0 || mission[15] ? mission[9] * 100 : null, delay, jam,
      });
    }
    writeFileSync(file + '.json', JSON.stringify(days));
  } else {
    if (mode === 'save') {
      for (let i = 0; i < 50; i++) sim.step();
      writeFileSync(file, sim.save());
      writeFileSync(file + '.json', JSON.stringify([...sim.glance().slice(0, 2)]));
    } else {
      assert.deepEqual([...sim.glance().slice(0, 2)], JSON.parse(readFileSync(file + '.json')));
      const copy = load(sim.save());
      sim.step();
      copy.step();
      assert.deepEqual(copy.save(), sim.save());
      copy.free();
    }
  }
  sim.free();
}
