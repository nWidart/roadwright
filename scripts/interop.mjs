// Take five towns across the three games and prove each arrives the same.
// scripts/interop.sh runs it. See android/README.md, "Round trip between
// the three games".
//
//   node scripts/interop.mjs towns <folder>
//     The web game makes the towns and writes them, as Export does.
//   node scripts/interop.mjs check <ticks> <web folder> <hop folder>...
//     The web game reads the files and summaries that each hop wrote,
//     where each hop read the files of the folder before it and played
//     <ticks> more ticks before it saved.
import assert from 'node:assert/strict';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { initSync, Sim } from '../app/src/pkg/sim_wasm.js';
import { generatedPlay, readFile, townFile } from '../app/src/towns/file.ts';
import { builder } from '../tools/landscape/layout.mjs';

initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

const kmh = (speed) => speed / 3.6;

// Each maker writes its towns with write(town, sim, name, camera, map).
const makers = {
  // River crossing with every kind of road, a roundabout, a diverging
  // diamond, a bus line and districts, under a name the phones must keep
  // letter for letter.
  named(write) {
    const sim = Sim.scenario('river');
    sim.unlock_everything();
    // Lay the roads for free. The bus line is paid for.
    sim.set_free_build(true);
    function road(points, speed, [forward, backward] = [1, 1], { pair = false, bus = 0 } = {}) {
      sim.set_road_lanes(forward, backward);
      sim.set_road_bus_lanes(bus);
      sim.set_highway_pair(pair);
      sim.road_click(...points[0], 8, true, true, kmh(speed));
      assert(sim.road_click(...points[1], 8, true, true, kmh(speed)), sim.preview_note());
      sim.road_stop();
      sim.set_highway_pair(false);
      sim.set_road_bus_lanes(0);
      sim.set_road_lanes(1, 1);
    }
    // A plain street with a parallel street and turn lanes, as in the
    // `parallel` part of ios/roundtrip.mjs.
    road([[470, 680], [750, 680]], 30);
    assert(sim.parallel_build(590, 675, 80, kmh(30)));
    assert(sim.turn_lanes_build(560, 681, 8, 0));
    assert(sim.turn_lanes_build(680, 684, 8, 1));
    // A one-way road that climbs on ramps to the second level, as in the
    // `ramps` part.
    sim.set_road_lanes(1, 0);
    for (const [from, to, start, end] of [[470, 550, 0, 1], [550, 630, 1, 2]]) {
      sim.set_road_level(start);
      sim.set_road_flipped(true);
      sim.road_click(from, 770, 0.5, true, true, kmh(30));
      sim.set_road_level(end);
      assert(sim.road_click(to, 770, 8, true, true, kmh(30)));
      sim.road_stop();
    }
    sim.set_road_level(0);
    sim.set_road_flipped(false);
    road([[300, 850], [640, 850]], 90, [2, 0], { pair: true });
    road([[300, 930], [640, 930]], 50, [2, 2], { bus: 2 });
    road([[-250, 300], [-250, 600]], 30, [1, 0]);
    road([[0, 300], [0, 600]], 30);
    road([[-300, 415], [130, 415]], 30);
    assert(sim.roundabout_build(0, 415, 12, 0));
    // A street that turns a quarter circle: the second click is not held
    // straight.
    sim.road_click(-300, 720, 8, true, true, kmh(30));
    assert(sim.road_click(-200, 720, 8, true, true, kmh(30)));
    assert(sim.road_click(-120, 800, 8, true, false, kmh(30)), sim.preview_note());
    sim.road_stop();
    assert(sim.road_line(sim.road_at(-143, 743, 6)).length > 20, 'The turn is not curved');
    // A motorway that bridges the river, with a diverging diamond from the
    // Layouts tool on it.
    const bridges = sim.bridges().length;
    road([[-400, 1300], [1100, 1300]], 120, [2, 0], { pair: true });
    assert(sim.bridges().length > bridges, 'The motorway has no bridge');
    const diverging = 4;
    assert(sim.interchange_build(550, 1300, 12, diverging, 0), sim.preview_note());
    sim.set_free_build(false);
    const stops = new Float32Array([...sim.bus_stop(130, 330, 35), ...sim.bus_stop(0, 550, 35),
      ...sim.bus_stop(-200, 415, 35)]);
    const line = sim.set_bus_line(0, stops, 2, 10);
    assert(sim.label_bus_line(line, 'Ligne Île', 4));
    sim.set_bus_service(line, stops, new Uint8Array([0, 0, 6, 2, 19, 1]), 10);
    assert.equal(sim.set_areas(JSON.stringify([
      { id: 1, name: 'Île-aux-Ponts Nord', parent: 0, market: 1, cells: [[0, 0], [0, 1], [1, 0], [1, 1]] },
      { id: 2, name: 'Quai Saint-Éloi', parent: 1, market: 3, cells: [[1, 1]] },
    ])), '');
    // Stop while a bus boards, so the file has boarding to restore.
    for (let i = 0; i < 300 || !sim.boarding_ids().length; i++) {
      assert(i < 20000, 'No bus ever boarded');
      sim.step();
    }
    // A whole x, so iOS writes 250 where Kotlin writes 250.0.
    write('named', sim, 'Île-aux-Ponts', { x: 250, y: 612.5, zoom: 0.75 });
  },

  // River crossing with its bridge, written twice. First on its first
  // level, once two of the six workers have crossed: the tally is partway
  // and shows on the phones as it is. Then on the second level, with the
  // reward in the town: money, a tile token and twelve buildings to
  // place, three of them placed. The phones show its tally before the
  // town is measured, as the web does. The notice that a reward waits is
  // never saved, so no file can carry one: Rust's save leaves out the
  // last level up.
  river(write) {
    const sim = Sim.scenario('river');
    const start = sim.budget();
    sim.road_click(130, 270, 12, true, true, kmh(30));
    assert(sim.road_click(370, 270, 12, true, true, kmh(30)));
    sim.road_stop();
    for (let i = 0; JSON.parse(sim.mission_card()).challenge.tally !== '2/6'; i++) {
      assert(i < 20000, 'Two workers never crossed');
      sim.step();
    }
    assert.notEqual(sim.budget(), start, 'The money never moved');
    write('crossing', sim, 'Halfway across', null);
    for (let i = 0; sim.city_level() === 1; i++) {
      assert(i < 20000, 'River crossing never reached level 2');
      sim.step();
    }
    const reward = Array.from(sim.take_level_up());
    assert(reward[1] > 0 && reward[2] > 0 && reward[3] > 0, 'Level 2 gave no reward: ' + reward);
    let placed = 0;
    for (const y of [300, 340, 380, 420, 460, 500]) {
      const model = Array.from(sim.deck_counts()).findIndex((count) => count > 0);
      if (placed < 3 && sim.build_place(146, y, model)) placed++;
    }
    assert.equal(placed, 3);
    write('scenario', sim, 'River crossing', { x: 250, y: 400, zoom: 1.05 });
  },

  // Alderhaven, the benchmark town, with bus lines and timetables added
  // between stops along its town roads.
  alderhaven(write) {
    const { town, name } = readFile(readFileSync('app/src/towns/playtests/level-100.json', 'utf8'));
    const sim = Sim.load(town.game);
    // A stop at the middle of each long town road.
    const roads = sim.roads();
    const stops = [];
    for (let i = 0; i < roads.length; i += 3 + 2 * roads[i]) {
      const last = i + 1 + 2 * roads[i];
      const [ax, ay, bx, by] = [roads[i + 3], roads[i + 4], roads[last], roads[last + 1]];
      if (Math.round(roads[i + 1] * 3.6) > 50 || Math.hypot(bx - ax, by - ay) < 150) continue;
      const stop = sim.bus_stop((ax + bx) / 2, (ay + by) / 2, 35);
      if (stop.length) stops.push(stop);
    }
    // Each line links three stops far apart in that list. Some have no
    // route between them: those are skipped.
    let made = 0;
    for (let k = 0; k < stops.length - 40 && made < 6; k += 7) {
      const line = [stops[k], stops[k + 20], stops[k + 40]].flatMap((stop) => Array.from(stop));
      let id;
      try {
        id = sim.set_bus_line(0, new Float32Array(line), 3, 10);
      } catch {
        continue;
      }
      sim.set_bus_service(id, new Float32Array(line), new Uint8Array([0, 0, 6, 3, 9, 1, 16, 3, 20, 1]), 10);
      assert(sim.label_bus_line(id, 'Line ' + (made + 1), made % 8));
      made++;
    }
    assert.equal(made, 6, 'Bus lines in Alderhaven');
    for (let i = 0; i < 200; i++) sim.step();
    write('alderhaven', sim, name, town.camera, town.map);
  },

  // A numbered map on its first morning, built up to its first level. Only
  // the map in the file says that it plays by the rules of numbered maps.
  numbered(write) {
    const map = 3733755443;
    const sim = Sim.generated(map);
    sim.set_generated_play(true);
    builder(sim, map, { roads: 0, buildings: 0, tiles: 0, refusedSites: 0 }).develop(1);
    sim.step();
    write('numbered', sim, 'Numbered', { x: 250, y: 400, zoom: 1.05 }, map);
  },
};

// Open a save by the rules that its map says, as the web session does.
function load(town) {
  const sim = Sim.load(town.game);
  sim.set_generated_play(generatedPlay(town.map, false));
  return sim;
}

// What each phone reads through its own app code right after Import.
// The phones write the same fields: see ios/Interop and InteropCheck.kt.
function summary(text) {
  const { town, name } = readFile(text);
  const sim = load(town);
  const { numbers, challenge } = JSON.parse(sim.mission_card());
  const scenario = sim.scenario_name();
  // The map titles of ios/Roadwright/Towns/StartMap.swift.
  const classic = { '': 'Hamlet', river: 'River crossing', freight: 'Freight district', peak: 'Morning peak' };
  return {
    name: name ?? null,
    generated_play: sim.generated_play(),
    map: town.map === 'hamlet' ? classic[scenario] ?? 'Hamlet' : 'Map ' + town.map,
    level: sim.city_level(),
    budget: sim.budget(),
    clock: sim.clock(),
    people: sim.glance()[0],
    roads: sim.road_levels().length,
    buildings: sim.buildings().length / 6,
    tokens: sim.tile_info()[5],
    lines: JSON.parse(sim.bus_lines()).length,
    stops: JSON.parse(sim.bus_stops()).length,
    goal: sim.deck_enabled() ? {
      unplaced: numbers[2], completed: numbers[13], total: numbers[14],
      tally: challenge?.tally ?? null,
    } : null,
  };
}

// The iOS app does not say yet which rules it plays by. Until it does it
// plays every map by the classic ones, so its copy plays by them too. The
// Android app and the web game must always say so.
const classicStill = (hop, read) => hop.endsWith('ios') && !('generated_play' in read);

// A phone leaves out a field that is none, where the web summary holds
// null. Drop the nulls, at any depth, before comparing.
const withoutNulls = (value) => JSON.parse(JSON.stringify(value, (_, field) => field ?? undefined));

// The web game's own copy of a town, opened as the web session opens one.
function open(text) {
  const { town } = readFile(text);
  const sim = load(town);
  if (town.designs) sim.restore_designs(Int32Array.from(town.designs));
  if (town.boarding?.length) sim.restore_boarding(Uint32Array.from(town.boarding));
  return sim;
}

const [command, ...args] = process.argv.slice(2);
if (command === 'towns') {
  const [folder] = args;
  mkdirSync(folder, { recursive: true });
  const write = (town, sim, name, camera, map = 'hamlet') => {
    const file = townFile({
      map, camera, people: sim.glance()[0], game: sim.save(),
      designs: Array.from(sim.building_designs()), boarding: Array.from(sim.boarding_ids()),
    }, name);
    writeFileSync(join(folder, town + '.json'), file);
    const made = summary(file);
    console.log(`${town}: ${made.name}, ${made.roads} roads, ${made.buildings} buildings, ${made.lines} lines, ` +
      `$${made.budget}, ${made.clock}, goal ${JSON.stringify(made.goal)}`);
  };
  for (const make of Object.values(makers)) make(write);
} else if (command === 'check') {
  const [ticks, web, ...hops] = args;
  assert(hops.length > 0 && Number(ticks) > 0, 'Usage: check <ticks> <web folder> <hop folder>...');
  const towns = readdirSync(web).filter((file) => file.endsWith('.json')).map((file) => file.slice(0, -5));
  for (const town of towns) {
    const start = readFileSync(join(web, town + '.json'), 'utf8');
    const first = readFile(start);
    const copy = open(start);
    let input = start;
    for (const [i, hop] of hops.entries()) {
      const where = `${town} after ${hop}`;
      // The summary the hop read from the file it was given.
      const read = JSON.parse(readFileSync(join(hop, town + '.summary.json'), 'utf8'));
      const expected = summary(input);
      const classic = classicStill(hop, read);
      copy.set_generated_play(!classic && expected.generated_play);
      if (classic) delete expected.generated_play;
      assert.deepEqual(withoutNulls(read), withoutNulls(expected), where + ': the summary on import');
      // The file it wrote after playing.
      const output = readFileSync(join(hop, town + '.json'), 'utf8');
      const { town: result, name } = readFile(output);
      for (let t = 0; t < Number(ticks); t++) copy.step();
      assert.equal(name, first.name, where + ': name');
      assert.deepEqual(result.camera, first.town.camera, where + ': camera');
      assert.equal(result.map, first.town.map, where + ': map');
      assert.equal(result.people, copy.glance()[0], where + ': people');
      assert.deepEqual(result.designs, Array.from(copy.building_designs()), where + ': designs');
      assert.deepEqual(result.boarding, Array.from(copy.boarding_ids()), where + ': boarding');
      assert(Buffer.from(result.game).equals(Buffer.from(copy.save())), where + `: the game after ${(i + 1) * ticks} ticks`);
      input = output;
    }
    copy.free();
  }
  console.log(`Web → ${hops.join(' → ')} → web: ${towns.length} towns arrive the same, ${ticks} ticks a hop.`);
} else {
  throw new Error('Usage: interop.mjs towns <folder> | check <ticks> <web folder> <hop folder>...');
}
