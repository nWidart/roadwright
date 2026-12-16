// Use the web game's actual file writer and reader on both sides of Swift.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { initSync, Sim } from '../app/src/pkg/sim_wasm.js';
import { townFile, readFile } from '../app/src/towns/file.ts';
import { departures } from '../app/src/transit/timetable.ts';
import { layers } from '../app/src/map/overlay-bands.ts';

initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const sim = Sim.scenario('river');
const camera = { x: 250, y: 400, zoom: 1.05 };
const name = 'River crossing';
const file = townFile({
  map: 'hamlet', camera, people: sim.glance()[0], game: sim.save(),
  designs: Array.from(sim.building_designs()), boarding: Array.from(sim.boarding_ids()),
}, name);
const [input, output] = process.argv.slice(2);
if (!output) {
  writeFileSync(input, file);
} else {
  assert.equal(readFileSync(input, 'utf8'), file);
  const scales = JSON.parse(readFileSync(output + '.layers.json', 'utf8'));
  for (const layer of ['congestion', 'traffic', 'usage']) {
    const { bands } = layers[layer];
    assert.deepEqual(scales[layer], bands.map(({ color }, i) => [Math.fround(bands[i - 1]?.upTo ?? 0), color]));
  }
  const result = readFile(readFileSync(output, 'utf8'));
  assert.equal(result.name, name);
  assert.deepEqual(result.town.camera, camera);
  assert.equal(result.town.map, 'hamlet');
  sim.road_click(130, 400, 12, true, true, 30 / 3.6);
  assert(sim.road_click(370, 400, 12, true, true, 30 / 3.6));
  sim.road_stop();
  const copy = Sim.load(result.town.game);
  assert.equal(copy.scenario_name(), 'river');
  assert.equal(result.town.people, sim.glance()[0]);
  assert.deepEqual(result.town.designs, Array.from(sim.building_designs()));
  assert.deepEqual(result.town.boarding, Array.from(sim.boarding_ids()));
  assert.deepEqual(copy.save(), sim.save());
  for (let i = 0; i < 50; i++) {
    copy.step();
    sim.step();
  }
  assert.deepEqual(copy.save(), sim.save());
  const moved = readFile(readFileSync(output + '.buildings.json', 'utf8'));
  const edited = Sim.load(moved.town.game);
  assert.equal(moved.name, 'Unlimited buildings');
  assert.equal(edited.deck_enabled(), false);
  assert.equal(edited.building_at(146, 405).length, 0);
  assert.deepEqual(Array.from(edited.building_at(146, 470)).slice(3), [24, 20, 0]);
  assert.equal(moved.town.designs.length, edited.buildings().length / 6);
  const starts = [0, 0xffffffff, 'hamlet', 'river', 'freight', 'peak'];
  for (const [i, start] of starts.entries()) {
    const { town, name } = readFile(readFileSync(output + '.' + i + '.json', 'utf8'));
    const seeded = typeof start === 'number';
    const web = seeded ? Sim.made_up(start) : start === 'hamlet' ? new Sim() : Sim.scenario(start);
    assert.equal(name, 'École ' + i);
    assert.equal(town.map, seeded ? start : 'hamlet');
    assert.equal(town.camera, null);
    assert.equal(town.people, web.glance()[0]);
    assert.deepEqual(town.game, web.save());
    assert.deepEqual(town.designs, Array.from(web.building_designs()));
    assert.deepEqual(town.boarding, Array.from(web.boarding_ids()));
  }
  console.log('Native maps and scenarios match the web game.');
  console.log('Web → Swift → disk → Swift → web passed, including 50 more steps and a moved home.');
}

const shuttle = Sim.scenario('river');
const id = shuttle.set_bus_line(0, new Float32Array([130, 360, 130, 460]), 1, 10);
shuttle.label_bus_line(id, 'River shuttle', 3);
if (!output) {
  writeFileSync(input + '.shuttle', townFile({
    map: 'hamlet', camera, people: shuttle.glance()[0], game: shuttle.save(),
    designs: Array.from(shuttle.building_designs()), boarding: Array.from(shuttle.boarding_ids()),
  }, name));
} else {
  const { town } = readFile(readFileSync(output + '.shuttle', 'utf8'));
  const edited = Sim.load(town.game);
  const stops = new Float32Array([130, 360, 130, 460, 130, 500]);
  const periods = [[0, 0], [6, 2], [19, 1]];
  const plan = JSON.parse(shuttle.bus_plan(stops, id));
  const trips = JSON.parse(readFileSync(output + '.trips', 'utf8'));
  for (const [i, offset] of [0, plan.times.at(-1)].entries()) {
    const web = departures(periods, plan.seconds, 10, offset);
    assert.deepEqual(trips[i].map(Math.round), web.map(Math.round));
  }
  shuttle.set_bus_service(id, stops, new Uint8Array(periods.flat()), 10);
  assert.deepEqual(edited.save(), shuttle.save());
  for (let i = 0; i < 100; i++) {
    edited.step();
    shuttle.step();
  }
  assert.deepEqual(edited.save(), shuttle.save());
  console.log('Web line → Swift stop and schedule edits → web passed, including 100 ticks.');
}
