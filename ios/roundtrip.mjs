// Use the web game's actual file writer and reader on both sides of Swift.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { initSync, Sim, steps_per_day } from '../app/src/pkg/sim_wasm.js';
import { generatedPlay, townFile, readFile } from '../app/src/towns/file.ts';
import { departures } from '../app/src/transit/timetable.ts';
import { letterTowns } from '../app/browser/letter-towns.mjs';
import { builder } from '../tools/landscape/layout.mjs';
import { survey } from '../app/src/map/demand-survey.ts';
import { TownHistory } from '../app/src/progress/history.ts';
import { classify, layers, liveModes, supplierBands } from '../app/src/map/overlay-bands.ts';

initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const sim = Sim.scenario('river');
const camera = { x: 250, y: 400, zoom: 1.05 };
const name = 'River crossing';
const file = townFile({
  map: 'hamlet', camera, people: sim.glance()[0], game: sim.save(),
  designs: Array.from(sim.building_designs()), boarding: Array.from(sim.boarding_ids()),
}, name);
// Android names the parts its Kotlin can write so far, as --only=town,copy.
// Without it every part is checked, as iOS needs.
const args = process.argv.slice(2);
const flags = args.filter((arg) => arg.startsWith('--'));
assert(flags.length <= 1 && flags.every((flag) => flag.startsWith('--only=')),
  'The only flag is --only=part,part and it comes once: ' + flags.join(' '));
const only = flags[0]?.slice(7).split(',');
const parts = ['letters', 'layers', 'survey', 'copy', 'town', 'ramps', 'grid', 'lane', 'buildings', 'areas',
  'starts', 'shuttle', 'clipboard', 'parallel', 'goals'];
for (const part of only ?? []) assert(parts.includes(part), 'No part is called ' + part);
const has = (part) => !only || only.includes(part);
const [input, output, bundle] = args.filter((arg) => !arg.startsWith('--'));

// Open a town as the web game does. The file says which rules it plays by.
function opened(town) {
  const sim = Sim.load(town.game);
  sim.set_generated_play(generatedPlay(town.map, false));
  return sim;
}

// The town of that first morning an evening later, 60 steps before it
// reaches its second level in the very step that ends the day. The level
// waits for the first delivery to a shop, so where the shop stands along the
// street sets the step.
function levelAtMidnight(map, morning) {
  const copy = (sim) => opened({ map, game: sim.save() });
  const walk = (sim, steps) => { for (let i = 0; i < steps; i++) sim.step(); };
  const day = (sim) => sim.last_day()[0];
  walk(morning, 2300);
  const night = copy(morning);
  const before = day(night);
  let midnight = 0;
  for (; day(night) === before; midnight++) night.step();
  night.free();
  assert(morning.demolish_building(80, 17));
  walk(morning, midnight - 420);
  for (let x = -60; x <= 80; x += 2) {
    const town = copy(morning);
    if (town.build_place(x, -16, 3)) {
      const evening = copy(town);
      walk(town, 419);
      const level = town.city_level();
      town.step();
      if (level === 1 && town.city_level() === 2) {
        assert.equal(day(town), before + 1);
        town.free();
        walk(evening, 360);
        return evening;
      }
      evening.free();
    }
    town.free();
  }
  assert.fail('No shop brings the level at midnight');
}

// A numbered map on its first morning with a job to go to, then on its
// second level, once at midnight, then on its fifth, just before workers miss the start of
// their shift again, then on day 12, with a queue to report at midnight.
function numberedTowns() {
  const map = 3733755443;
  const sim = Sim.generated(map);
  sim.set_generated_play(true);
  const layout = builder(sim, map, { roads: 0, buildings: 0, tiles: 0, refusedSites: 0 });
  const towns = {};
  const write = (part, town = sim) => {
    towns[part] = townFile({
      map, camera: null, people: town.glance()[0], game: town.save(),
      designs: Array.from(town.building_designs()), boarding: Array.from(town.boarding_ids()),
    }, 'Numbered');
  };
  let built = 0;
  for (let day = 1; day <= 12; day++) {
    if (day === 8) write('shift');
    if (sim.city_level() > built) {
      layout.develop(built = sim.city_level());
      if (built === 1) {
        // Step a copy, so the later towns grow as if nobody looked.
        const morning = opened({ map, game: sim.save() });
        morning.step();
        write('first', morning);
        const evening = levelAtMidnight(map, morning);
        write('midnight', evening);
        evening.free();
        morning.free();
      }
      if (built === 2) write('second');
    }
    if (day < 12) for (let i = 0; i < steps_per_day(); i++) sim.step();
  }
  write('queue');
  sim.free();
  return towns;
}
if (!output) {
  writeFileSync(input, file);
  if (has('letters')) {
    const letters = await letterTowns();
    const nearly = readFile(letters.nearly).town;
    const free = Sim.load(nearly.game);
    free.set_free_build(true);
    writeFileSync(input + '.letters', JSON.stringify({ ...letters, free: townFile({ ...nearly, game: free.save() }) }));
  }
  if (has('survey')) {
    const { town } = readFile(readFileSync('app/src/towns/playtests/level-5.json', 'utf8'));
    const millbrook = Sim.load(town.game);
    const stops = new Float32Array([...millbrook.bus_stop(51, -182, 35), ...millbrook.bus_stop(51, 75, 35)]);
    millbrook.set_bus_line(0, stops, 3, 10);
    writeFileSync(input + '.bus', townFile({ ...town, game: millbrook.save(),
      boarding: Array.from(millbrook.boarding_ids()) }, 'Millbrook'));
  }
  if (has('goals')) writeFileSync(input + '.goals', JSON.stringify(numberedTowns()));
} else {
  assert.equal(readFileSync(input, 'utf8'), file);
  // Only the bundled starter should fit the screen. Keep testing a saved camera above.
  if (bundle) {
    const starter = townFile({ ...readFile(file).town, camera: null }, name);
    assert.equal(readFile(starter).town.camera, null);
    writeFileSync(bundle, starter);
    // Use the packaged town and the street ends suggested by the phone hint.
    const river = Sim.load(readFile(readFileSync(bundle, 'utf8')).town.game);
    river.road_click(130, 270, 12, true, true, 30 / 3.6);
    assert(river.road_click(370, 270, 12, true, true, 30 / 3.6));
    river.road_stop();
    for (let i = 0; i < 100; i++) river.step();
    const moving = JSON.parse(river.mission_card());
    assert.equal(moving.challenge.tally, '0/6');
    assert(moving.worker && river.pick_by_id(moving.worker));
    assert(river.inspect_marks().length >= 9 && river.inspect_route().length > 0);
    let first = 0;
    for (let i = 101; i <= 14400 && river.city_level() === 1; i++) {
      river.step();
      if (!first && i % 10 === 0 && JSON.parse(river.mission_card()).challenge?.tally === '1/6') first = i;
    }
    assert(first > 100 && first < 1200, `First arrival at tick ${first}`);
    assert.equal(river.city_level(), 2);
    console.log(`Bundled River reached 1/6 by tick ${first} and Level 2 at ${river.clock()}.`);
    river.free();
  }
  if (has('layers')) {
    const scales = JSON.parse(readFileSync(output + '.layers.json', 'utf8'));
    for (const layer of Object.keys(layers)) {
      const bands = layer === 'logistics' ? supplierBands : layers[layer].bands;
      const minimum = ['logistics', 'noise', 'air', 'access'].includes(layer) ? -1 : 0;
      assert.deepEqual(scales[layer], bands.map(({ color }, i) => [Math.fround(bands[i - 1]?.upTo ?? minimum), color]));
    }
    assert.deepEqual(scales.live, liveModes.map(({ color }, i) => [i, color]));
  }
  if (has('survey')) {
    const native = JSON.parse(readFileSync(output + '.survey', 'utf8'));
    const millbrook = opened(readFile(readFileSync(input + '.bus', 'utf8')).town);
    const history = new TownHistory(millbrook, steps_per_day());
    for (let i = 0; i < 2000; i++) {
      millbrook.step();
      history.step();
    }
    for (const layer of ['access', 'noise', 'air', 'mood']) {
      const values = layer === 'mood' ? millbrook.building_moods() : millbrook.building_effects();
      assert.deepEqual(native[layer], Array.from(classify(layer, values).groups));
    }
    for (const live of [false, true]) {
      const { counts, corridors } = survey(millbrook.buildings(), millbrook.bus_demand(), live);
      assert.ok(counts[2] > 0);
      assert.deepEqual(native[live ? 'live' : 'demand'], [counts, corridors.map(c => c.count)]);
    }
    assert.deepEqual(native.history, history.samples.map(s =>
      [s.clock, s.trips, s.queues, s.money, s.happiness, s.people, s.vehicles]));
  }
  if (has('copy')) {
    const named = readFile(readFileSync(output + '.copy.json', 'utf8'));
    const free = Sim.scenario('river');
    free.set_free_build(true);
    assert.equal(named.name, 'River copy');
    assert.deepEqual(named.town.camera, camera);
    assert.deepEqual(named.town.game, free.save());
    assert.equal(Sim.load(named.town.game).free_build(), true);
  }
  if (has('town')) {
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
  }
  if (has('ramps')) {
    const ramps = Sim.load(readFile(readFileSync(output + '.ramps.json', 'utf8')).town.game);
    assert.deepEqual(Array.from(ramps.road_levels()), [0, 0, 1, 2]);
    const expected = Sim.scenario('river');
    expected.unlock_everything();
    expected.set_road_lanes(1, 0);
    // Repeat the same edits, including the abandoned branch. The phone
    // pins each piece separately and restores the pin on Undo and Redo.
    function reversed(from, to, start, end) {
      expected.set_road_level(start);
      expected.set_road_flipped(true);
      expected.road_click(from, 680, 0.5, true, true, 30 / 3.6);
      expected.set_road_level(end);
      assert(expected.road_click(to, 680, 8, true, true, 30 / 3.6));
      expected.road_stop();
    }
    reversed(470, 550, 0, 1);
    reversed(550, 630, 1, 1);
    assert(expected.undo() && expected.undo() && expected.redo());
    reversed(550, 630, 1, 2);
    assert.deepEqual(ramps.save(), expected.save());
  }
  if (has('grid')) {
    const grid = Sim.load(readFile(readFileSync(output + '.grid.json', 'utf8')).town.game);
    for (const x of [470, 534, 598, 662]) assert(grid.road_at(x, 620, 3) >= 0);
  }
  if (has('lane')) {
    const lane = Sim.load(readFile(readFileSync(output + '.lane.json', 'utf8')).town.game);
    const kerb = new Float32Array([600, 685]);
    assert.equal(lane.bus_lane_preview(kerb, 8), false);
    assert(lane.bus_lane_build(kerb, 8));
    assert.equal(lane.bus_lane_preview(kerb, 8), true);
  }
  if (has('buildings')) {
    const moved = readFile(readFileSync(output + '.buildings.json', 'utf8'));
    const edited = Sim.load(moved.town.game);
    assert.equal(moved.name, 'Unlimited buildings');
    assert.equal(edited.deck_enabled(), false);
    assert.equal(edited.building_at(146, 405).length, 0);
    assert.deepEqual(Array.from(edited.building_at(146, 470)).slice(3), [24, 20, 0]);
    assert.equal(moved.town.designs.length, edited.buildings().length / 6);
  }
  if (has('areas')) {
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
  }
  if (has('starts')) {
    const starts = [0, 0xffffffff, 'hamlet', 'river', 'freight', 'peak'];
    for (const [i, start] of starts.entries()) {
      const { town, name } = readFile(readFileSync(output + '.' + i + '.json', 'utf8'));
      const seeded = typeof start === 'number';
      const web = seeded ? Sim.generated(start) : start === 'hamlet' ? new Sim() : Sim.scenario(start);
      web.set_generated_play(generatedPlay(town.map, false));
      assert.equal(web.generated_play(), seeded);
      assert.equal(name, 'École ' + i);
      assert.equal(town.map, seeded ? start : 'hamlet');
      assert.equal(town.camera, null);
      assert.equal(town.people, web.glance()[0]);
      assert.deepEqual(town.game, web.save());
      assert.deepEqual(town.designs, Array.from(web.building_designs()));
      assert.deepEqual(town.boarding, Array.from(web.boarding_ids()));
    }
    console.log('Native maps and scenarios match the web game.');
  }
  if (only) console.log('The web game agrees with: ' + only.join(', ') + '.');
  else console.log('Web → Swift → disk → Swift → web passed, including 50 more steps and a moved home.');
}

if (has('shuttle')) {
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
}

if (output && has('clipboard')) {
  const { town } = readFile(readFileSync(output + '.clipboard.json', 'utf8'));
  const web = Sim.scenario('river');
  web.set_deck_enabled(false);
  assert(web.copy_area(195, 590, 10, 200, true, true, false));
  assert(web.paste_area(500, 400));
  assert(web.paste_area(600, 400));
  assert.deepEqual(town.designs, Array.from(web.building_designs()));
  assert.deepEqual(town.game, web.save());
  console.log('Two native pastes match web saves and building designs.');
}

if (output && has('goals')) {
  // Swift opened each file and played on. The web game must do the same.
  const towns = JSON.parse(readFileSync(input + '.goals', 'utf8'));
  const played = JSON.parse(readFileSync(output + '.goals.json', 'utf8'));
  for (const [part, file] of Object.entries(towns)) {
    const web = opened(readFile(file).town);
    assert.equal(web.generated_play(), true);
    for (let i = 0; i < 1000; i++) web.step();
    const { town } = readFile(played[part]);
    assert.equal(town.map, readFile(file).town.map);
    assert.deepEqual(town.game, web.save(), part);
    web.free();
  }
  console.log('Numbered towns keep their rules through Swift for 1000 steps.');
}

if (output && has('parallel')) {
  const town = readFile(readFileSync(output + '.parallel.json', 'utf8')).town;
  const edited = Sim.load(town.game);
  const web = Sim.scenario('river');
  web.unlock_everything();
  web.road_click(470, 680, 8, true, true, 30 / 3.6);
  assert(web.road_click(750, 680, 8, true, true, 30 / 3.6));
  web.road_stop();
  // Match Swift's undo and redo too. Both advance the road revision.
  for (const build of [
    () => web.parallel_build(590, 675, 80, 30 / 3.6),
    () => web.turn_lanes_build(560, 681, 8, 0),
    () => web.turn_lanes_build(680, 684, 8, 1),
  ]) {
    assert(build());
    assert(web.undo());
    assert(web.redo());
  }
  assert.deepEqual(edited.save(), web.save());
  for (let i = 0; i < 50; i++) {
    edited.step();
    web.step();
  }
  assert.deepEqual(edited.save(), web.save());
  console.log('Parallel street and turn lanes match web edits and another 50 ticks.');
}
