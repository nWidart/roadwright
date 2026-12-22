// Writes one made-up town as it grows, for the tests and the pictures:
// node android/grown.mjs <folder>. It has the goals of each early level,
// and after eleven days a morning whose next midnight has a queue to
// report. It grows as `morning` in app/browser/road-report.spec.mjs does.
// It also writes last-token.json, a second town with one token left and a
// copper mine that still needs a site, as in app/browser/land.spec.mjs.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import '../app/test/hamlet.mjs';
import { builder } from '../tools/landscape/layout.mjs';
import { recover } from '../tools/landscape/recovery.mjs';
import { Sim, steps_per_day } from '../app/src/pkg/sim_wasm.js';
import { townFile } from '../app/src/towns/file.ts';

// Each file with the hours the town has played. They start at 06:00.
const towns = { 'level-1': 1, 'level-2': 36, 'level-3': 56, 'level-4': 100, 'day-12': 264 };

const [folder] = process.argv.slice(2);
mkdirSync(folder, { recursive: true });
const write = (name, map, people, game) =>
  writeFileSync(join(folder, name + '.json'), townFile({ map, camera: null, people, game }, ''));

const survey = recover(Sim, steps_per_day(), false, false, true);
write('last-token', 2, Sim.load(survey).glance()[0], survey);

const map = 3733755443;
const sim = Sim.generated(map);
sim.set_generated_play(true);
const layout = builder(sim, map, { roads: 0, buildings: 0, tiles: 0, refusedSites: 0 });
let built = 0;
let hours = 0;
for (const [name, end] of Object.entries(towns)) {
  for (; hours < end; hours++) {
    if (sim.city_level() > built) layout.develop(built = sim.city_level());
    for (let i = 0; i < steps_per_day() / 24; i++) sim.step();
  }
  write(name, map, sim.glance()[0], sim.save());
}
