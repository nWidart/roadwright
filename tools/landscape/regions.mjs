// Compare an ordinary shop and a speciality in the same small painted area.
// Keep every home outside it. Use the regular web bindings and finite batches.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { initSync, Sim, steps_per_day } from '../../app/src/pkg/sim_wasm.js';
import { builder } from './layout.mjs';

initSync({ module: readFileSync(new URL('../../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const day = steps_per_day();
function advance(sim) {
  for (let i = 0; i < day; i++) sim.step();
}
const cell = pos => pos.map(x => Math.floor(x / 25));
for (const seed of [3733755443, 2]) {
  const town = Sim.generated(seed);
  town.set_generated_play(true);
  try {
    const { develop } = builder(town, seed, { roads: 0, buildings: 0, refusedSites: 0, tiles: 0 });
    let built = 0, compared = false;
    for (let d = 0; d < 9; d++) {
      if (town.city_level() > built) {
        built = town.city_level();
        develop(built);
      }
      advance(town);
      const report = JSON.parse(town.area_report());
      const jobs = report.plots.filter(p => p.kind !== 'home').reduce((n, p) => n + p.places, 0);
      console.log(JSON.stringify({ seed, morning: d + 1, jobs, vacancies: jobs - report.commutes.length }));
      if (compared || built !== 3 || !report.focus) continue;
      assert(report.plan.includes('Food market'));
      const cells = [cell(report.focus)];
      const inside = pos => cell(pos).join() === cells[0].join();
      assert(!report.plots.some(p => p.kind === 'home' && inside(p.pos)));
      const save = town.save();
      for (const market of [0, 1]) {
        const sim = Sim.load(save);
        sim.set_generated_play(true);
        try {
          assert.equal(sim.set_areas(JSON.stringify([{ id: 1, name: 'Square', parent: 0, market, cells }])), '');
          const start = JSON.parse(sim.area_report());
          if (market) assert(start.plots.some(p => inside(p.pos) && p.open));
          for (let window = 1; window <= 3; window++) {
            advance(sim);
            const { plots, commutes, arrivals, visits } = JSON.parse(sim.area_report());
            const incoming = pairs => pairs.filter(([from, to]) => !inside(from) && inside(to)).length;
            const [, workers, onTime] = sim.last_day();
            console.log(JSON.stringify({ seed, market, window, jobs: incoming(commutes), arrivals: incoming(arrivals),
              visits: incoming(visits), workers, missed: workers - onTime,
              empty: plots.filter(p => p.kind !== 'home' && !p.taken).length,
              changedAssignments: JSON.stringify(commutes) !== JSON.stringify(start.commutes) }));
          }
        } finally {
          sim.free();
        }
      }
      compared = true;
    }
    assert(compared);
  } finally {
    town.free();
  }
}
