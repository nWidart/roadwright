// Run after npm --prefix app run wasm. Exercise the live bindings, including undo.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { initSync, Sim } from '../app/src/pkg/sim_wasm.js';

initSync({ module: readFileSync(new URL('../app/src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const speed = 30 / 3.6;
function street(sim, a, b, y = 425) {
  for (const x of [a, b]) sim.road_click(x, y, 3, false, true, speed);
  sim.road_stop();
}

function hamlet(layout) {
  const sim = new Sim();
  if (layout === 'cut') {
    street(sim, 75, 260);
    street(sim, 270, 500);
  } else {
    sim.set_road_lanes(1, ['two', 'branch', 'bend'].includes(layout) ? 1 : 0);
    if (layout === 'east') street(sim, 75, 500);
    else if (layout === 'bend') {
      street(sim, 75, 500);
      for (const y of [425, 590]) sim.road_click(500, y, 4, false, true, speed);
      sim.road_stop();
    } else street(sim, 500, 75);
    if (layout === 'branch') {
      for (const y of [425, 295]) sim.road_click(265, y, 4, false, true, speed);
      sim.road_stop();
    }
  }
  for (const [model, x] of [
    [0, 105],
    [0, 140],
    [0, 175],
    [0, 210],
    [0, 245],
    [3, 285],
    [3, 325],
    [6, 365],
    [9, 440],
  ]) {
    if (layout === 'bend' && model === 6) assert(sim.build_place(515, 520, model));
    else assert(sim.build_place(x, model === 9 ? 410 : 440, model));
    sim.build_end();
  }
  return sim;
}

function report(sim, x = 105, y = 440) {
  assert(sim.pick(x, y, 1));
  return JSON.parse(sim.inspect_building());
}

function benchmark() {
  const sim = new Sim();
  sim.set_free_build(true);
  street(sim, 55, 340, 80);
  assert(sim.grid_build(40, 150, 424, 534, 24, 4, false, speed));
  assert(sim.grid_build(465, 50, 705, 290, 15, 4, false, speed));
  assert(sim.build_place(180, 95, 0));
  sim.build_end();
  measure(sim);
  // Join both ends of the first grid to streets with homes and jobs.
  sim.set_deck_enabled(false);
  street(sim, 55, 416, 615);
  for (const [x, a, b] of [
    [256, 80, 150],
    [328, 534, 615],
  ]) {
    for (const y of [a, b]) sim.road_click(x, y, 5, false, true, speed);
    sim.road_stop();
  }
  for (const x of [75, 110, 145, 215, 295, 325]) {
    if (sim.build_place(x, 95, 0)) sim.build_end();
    if (sim.build_place(x, 630, 6)) sim.build_end();
  }
  for (let i = 0; i < 3800; i++) sim.step();
  assert(sim.vehicle_count() > 0);
  measure(sim);
  sim.free();
}

function measure(sim) {
  report(sim, 180, 95);
  console.log(
    sim.road_levels().length,
    'segments,',
    sim.buildings().length / 6,
    'buildings,',
    sim.vehicle_count(),
    'vehicles',
  );
  for (const [name, run] of [
    ['step', () => sim.step()],
    ['mission', () => sim.mission_numbers()],
    [
      'step + mission + open panel',
      () => {
        sim.step();
        JSON.parse(sim.mission_card());
        JSON.parse(sim.inspect_building());
      },
    ],
  ]) {
    for (let i = 0; i < 10; i++) run();
    const samples = [];
    for (let j = 0; j < 5; j++) {
      const start = performance.now();
      for (let i = 0; i < 20; i++) run();
      samples.push((performance.now() - start) / 20);
    }
    console.log(name, samples.sort((a, b) => a - b)[2].toFixed(3), 'ms median');
  }
}

function pending(sim) {
  const { numbers } = JSON.parse(sim.mission_card());
  assert.equal(numbers[4], 0);
  assert.equal(numbers[13], 0);
  assert(numbers[14] > 0);
  assert.equal(numbers[15], 0, 'new level needs fresh measurements');
}

if (process.argv.includes('--pacing')) pacing();
else if (process.argv.includes('--editor')) editorChecks();
else if (process.argv.includes('--bench')) benchmark();
else if (process.argv.includes('--saves')) {
  for (const layout of ['west', 'branch']) {
    const sim = hamlet(layout);
    for (let i = 0; i < 12000; i++) {
      if (layout === 'branch' && sim.mission_numbers()[12] > 0) break;
      sim.step();
    }
    const save = { map: 'hamlet', camera: null, people: 15, game: Buffer.from(sim.save()).toString('base64') };
    console.log(JSON.stringify(save));
    sim.free();
  }
} else
  for (const layout of ['west', 'east', 'cut', 'two', 'branch', 'bend']) {
    const sim = hamlet(layout);
    assert.equal(sim.building_effects().length, 27);
    assert.equal(sim.lane_usage().length, sim.lane_delays().length);
    assert(sim.pick(85, 425, 2));
    assert.match(sim.inspect(), /residents tried/);
    if (layout === 'branch') {
      const node = sim.junction_at(265, 425, 4);
      assert.match(sim.junction_demand(node, -1), /west 0.*east 0|east 0.*west 0/);
      assert.equal(sim.junction_demand(-1, -1), '');
      sim.set_lights(node, true);
      const plan = JSON.parse(sim.light_plan(node));
      assert.deepEqual(
        plan.waiting,
        plan.phases.map(() => 0),
      );
      assert(sim.undo());
    }
    pending(sim);
    for (let i = 0; i < 12000 && sim.city_level() === 1; i++) sim.step();
    const home = report(sim);
    console.log(layout, sim.clock(), sim.city_level(), home.satisfaction, sim.mission_numbers()[11], sim.budget());
    if (layout === 'two') {
      assert(sim.last_day()[3] === 200 + 8 * sim.last_day()[2]);
      assert(sim.delivery_count() > 0);
    }
    const loaded = Sim.load(sim.save());
    assert.equal(loaded.budget(), sim.budget());
    assert.equal(loaded.city_level(), sim.city_level());
    loaded.free();
    if (layout === 'two') {
      assert(home.satisfaction > 0.8);
      assert.equal(sim.city_level(), 1, 'a straight road alone does not clear the level');
      assert.equal(JSON.parse(sim.mission_card()).challenge.done, false);
    } else if (['branch', 'bend'].includes(layout)) {
      assert.equal(sim.city_level(), 2, layout);
      pending(sim);
    } else {
      assert.equal(sim.city_level(), 1);
      assert.equal(sim.building_effects()[0], 1);
      assert(home.satisfaction < 0.5);
      assert(home.needs.some((n) => n.title === 'Way to work' && n.cost > 0 && n.focus));
      assert(home.needs.some((n) => n.title === 'Shop nearby' && n.cost > 0));
      if (layout === 'cut') assert.equal(Math.round(home.satisfaction * 100), 37);
      else {
        sim.set_road_lanes(1, 1);
        assert(sim.upgrade_build(new Float32Array([90, 425, 480, 425]), 5, speed));
        assert(report(sim).satisfaction > 0.8);
        assert(report(sim).people.every((p) => !p.doing.includes('No road')));
        assert.equal(sim.building_effects()[0], 0);
        assert(sim.undo());
        assert.equal(sim.building_effects()[0], 1);
        assert(report(sim).satisfaction < 0.5);
        assert(sim.redo());
        assert(report(sim).satisfaction > 0.8);
        assert(report(sim).people.every((p) => !p.doing.includes('No road')));
      }
    }
    sim.free();
  }
function editorChecks() {
  const town = hamlet('two');
  for (let i = 0; i < 12000; i++) town.step();
  const home = report(town);
  const cards = town.deck_counts();
  const people = home.people.map((p) => p.id);
  assert.equal(people.length, 3);
  assert.equal(town.move_preview(home.id, 140, 440)[5], 0);
  assert(!town.move_building(home.id, 140, 440));
  assert(!town.move_building('missing', 105, 410));
  assert.equal(town.move_preview(home.id, 105, 410)[5], 1);
  assert.equal(report(town).id, home.id);
  assert(town.move_building(home.id, 105, 410));
  assert.deepEqual(town.deck_counts(), cards);
  assert.equal(report(town, 105, 410).id, home.id);
  assert.deepEqual(
    report(town, 105, 410).people.map((p) => p.id),
    people,
  );
  const loaded = Sim.load(town.save());
  assert.equal(report(loaded, 105, 410).people.length, 3);
  loaded.free();
  assert(town.undo());
  assert.equal(report(town).id, home.id);
  assert(town.redo());
  assert.equal(report(town, 105, 410).id, home.id);
  const plots = town.buildings();
  const access = (game) => game.building_effects().filter((_, i) => i % 3 === 0);
  const routes = access(town);
  const traffic = town.vehicle_count();
  assert(traffic > 0 && routes.includes(0));
  town.reshape_preview(250, 425, 250, 424, 5);
  assert(town.preview_buildable(), town.preview_note());
  assert(town.reshape_build(250, 425, 250, 424, 5));
  assert.deepEqual(town.buildings(), plots);
  assert.deepEqual(town.deck_counts(), cards);
  const reopened = Sim.load(town.save());
  for (const game of [town, reopened]) {
    assert.equal(game.vehicle_count(), traffic);
    assert.deepEqual(access(game), routes);
    const moved = report(game, 105, 410);
    assert.equal(moved.id, home.id);
    assert.deepEqual(moved.people.map((p) => p.id), people);
  }
  reopened.free();
  assert(town.undo());
  assert.equal(town.vehicle_count(), traffic);
  assert(!town.reshape_build(250, 425, 250, 460, 5));
  assert(town.redo());
  town.free();

  const sim = new Sim();
  street(sim, 75, 500);
  const money = sim.budget();
  assert(sim.pick(250, 425, 5));
  assert.deepEqual(sim.inspect_route(), sim.road_line(sim.road_at(250, 425, 5)));
  sim.reshape_preview(250, 425, 287.5, 475, 5);
  assert(sim.preview_buildable(), sim.preview_note());
  assert.equal(sim.budget(), money);
  assert(sim.road_at(285, 425, 5) >= 0);
  assert(sim.reshape_build(250, 425, 287.5, 475, 5));
  assert(sim.budget() < money);
  assert.equal(sim.inspect_route().length, 0, 'retire the selected line when its road changes');
  assert(sim.road_at(285, 475, 5) >= 0);
  assert(sim.undo());
  assert.equal(sim.budget(), money);
  assert(sim.road_at(285, 425, 5) >= 0);
  assert(sim.redo());
  assert(sim.road_at(285, 475, 5) >= 0);
  assert(sim.undo());
  street(sim, 90, 480, 455);
  assert(!sim.reshape_build(250, 425, 287.5, 475, 5), 'avoid introducing crossings');
  sim.free();

  const join = new Sim();
  street(join, 75, 500);
  for (const y of [425, 295]) join.road_click(265, y, 4, false, true, speed);
  join.road_stop();
  const node = join.junction_at(265, 425, 4);
  assert(node >= 0);
  join.set_lights(node, true);
  join.set_phase_green(node, 0, 27);
  const links = join.junction_links(node);
  join.reshape_preview(265, 425, 285, 410, 5);
  assert(join.preview_buildable(), join.preview_note());
  const price = join.preview_cost();
  const balance = join.budget();
  const checkJunction = () => {
    assert.equal(join.junction_at(285, 410, 4), node);
    assert.equal(join.budget(), balance - price);
    assert.deepEqual(join.junction_links(node), links);
    assert(JSON.parse(join.light_plan(node)).phases.some((p) => p.green === 27));
  };
  assert(price < 0, 'shorter arms refund the difference');
  assert(join.reshape_build(265, 425, 285, 410, 5), join.preview_note());
  checkJunction();
  assert(join.undo());
  assert.equal(join.junction_at(265, 425, 4), node);
  assert.equal(join.budget(), balance);
  assert(join.redo());
  checkJunction();
  join.free();

  // Replay an edit after the queues have changed, including trips that
  // started before the move and ended after the save.
  const busy = hamlet('branch');
  const crossing = busy.junction_at(265, 425, 5);
  busy.set_lights(crossing, true);
  busy.set_phase_green(crossing, 0, 29);
  busy.phase_move(crossing, 0, 1);
  for (let i = 0; i < 12000; i++) busy.step();
  const cars = busy.vehicle_count();
  assert(cars > 0);
  assert(busy.reshape_build(265, 425, 265, 424, 5), busy.preview_note());
  assert.equal(busy.vehicle_count(), cars);
  assert(JSON.parse(busy.light_plan(crossing)).byHand);
  const samples = () => JSON.parse(busy.light_plan(crossing)).history[0].samples;
  assert.equal(samples(), 0, 'reshaping starts a new signal history');
  const resumed = Sim.load(busy.save());
  for (let i = 0; i < 300; i++) {
    busy.step();
    resumed.step();
  }
  const later = resumed.vehicle_count();
  assert(later > 0 && later !== cars);
  assert.equal(busy.vehicle_count(), later);
  assert.equal(busy.light_plan(crossing), resumed.light_plan(crossing));
  assert(busy.undo());
  assert.equal(samples(), 0);
  assert.equal(busy.vehicle_count(), later);
  busy.step();
  const beforeRedo = busy.vehicle_count();
  assert.equal(samples(), 1);
  assert(busy.redo());
  assert.equal(samples(), 0);
  assert.equal(busy.vehicle_count(), beforeRedo);
  resumed.free();
  busy.free();
}

// Keep expanding the small T-junction. Pay normal prices and use the tile
// earned by the town to reach the eastern mountain for the copper mine.
function pacing() {
  const sim = hamlet('branch');
  const advance = (level) => {
    for (let i = 0; i < 20000 && sim.city_level() === level; i++) sim.step();
    assert.equal(sim.city_level(), level + 1);
    assert(sim.budget() > 0);
    pending(sim);
    console.log('Level', level + 1, sim.clock(), sim.budget());
  };
  const vertical = (x, y) => {
    for (const end of [425, y]) sim.road_click(x, end, 5, false, true, speed);
    sim.road_stop();
  };
  const place = (y, plots) => {
    for (const [model, x] of plots) {
      assert(sim.build_place(x, y, model));
      sim.build_end();
    }
  };
  advance(1);
  street(sim, -80, 75);
  street(sim, 500, 680);
  for (const x of [25, 550]) vertical(x, 190);
  street(sim, 25, 550, 190);
  place(410, [
    [12, -70],
    [9, 234],
    [0, -14],
    [0, 26],
    [0, 82],
    [0, 122],
    [0, 154],
    [1, 266],
    [3, 186],
    [3, 314],
    [6, 346],
    [6, 378],
  ]);
  advance(2);
  for (const x of [150, 440]) vertical(x, 190);
  place(410, [
    [9, 410],
    [9, 442],
    [13, 538],
    [0, 554],
    [1, 602],
    [1, 642],
  ]);
  place(440, [
    [1, -70],
    [1, -22],
    [3, 26],
    [3, 394],
    [7, 442],
  ]);
  advance(3);
  assert(sim.unlock_tile(1, 0));
  street(sim, 550, 910, 190);
  for (const x of [25, 550]) vertical(x, 620);
  street(sim, 25, 550, 620);
  place(205, [[10, 778]]);
  place(440, [
    [14, 538],
    [0, 18],
    [1, 554],
    [1, 602],
    [1, 642],
  ]);
  place(205, [
    [1, -30],
    [4, 26],
    [6, 82],
    [6, 114],
  ]);
  advance(4);
  sim.free();
}
