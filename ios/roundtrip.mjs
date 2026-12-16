// Use the web game's actual file writer and reader on both sides of Swift.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { initSync, Sim } from '../app/src/pkg/sim_wasm.js';
import { townFile, readFile } from '../app/src/towns/file.ts';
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
  const areas = readFile(readFileSync(output + '.areas.json', 'utf8'));
  const planned = Sim.load(areas.town.game);
  const [west, port] = JSON.parse(planned.area_report()).areas;
  assert.equal(west.name, 'Île');
  assert.equal(west.market, 1);
  assert.equal(west.cells.length, 8);
  assert.deepEqual(port, { id: 2, name: 'District 1', parent: west.id, market: 3, cells: [[0, 0]] });
  const original = Sim.scenario('river');
  assert.equal(original.set_areas(JSON.stringify([west, port])), '');
  assert.deepEqual(planned.save(), original.save());
  assert.deepEqual(areas.town.camera, camera);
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
