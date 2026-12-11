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
    sim.set_road_lanes(1, ['two','branch','bend'].includes(layout) ? 1 : 0);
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
  for (const [model, x] of [[0,105],[0,140],[0,175],[0,210],[0,245],[3,285],[3,325],[6,365],[9,440]]) {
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
  assert(sim.grid_build(40,150,424,534,24,4,false,speed));
  assert(sim.grid_build(465,50,705,290,15,4,false,speed));
  assert(sim.build_place(180,95,0));
  sim.build_end();
  report(sim, 180, 95);
  console.log(sim.road_levels().length, 'segments');
  for (const [name, run] of [
    ['step', () => sim.step()],
    ['mission', () => sim.mission_numbers()],
    ['step + mission + open panel', () => {
      sim.step();
      JSON.parse(sim.mission_card());
      JSON.parse(sim.inspect_building());
    }],
  ]) {
    for (let i = 0; i < 10; i++) run();
    const samples = [];
    for (let j = 0; j < 5; j++) {
      const start = performance.now();
      for (let i = 0; i < 20; i++) run();
      samples.push((performance.now() - start) / 20);
    }
    console.log(name, samples.sort((a,b) => a-b)[2].toFixed(3), 'ms median');
  }
  sim.free();
}

function pending(sim) {
  const { numbers } = JSON.parse(sim.mission_card());
  assert.equal(numbers[4], 0);
  assert.equal(numbers[13], 0);
  assert(numbers[14] > 0);
  assert.equal(numbers[15], 0, 'new level needs fresh measurements');
}

if (process.argv.includes('--bench')) benchmark();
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
}
else for (const layout of ['west', 'east', 'cut', 'two', 'branch', 'bend']) {
  const sim = hamlet(layout);
  assert.equal(sim.building_effects().length, 27);
  assert.equal(sim.lane_usage().length, sim.lane_delays().length);
  assert(sim.pick(85,425,2));
  assert.match(sim.inspect(), /residents tried/);
  if (layout === 'branch') {
    const node = sim.junction_at(265,425,4);
    assert.match(sim.junction_demand(node,-1), /west 0.*east 0|east 0.*west 0/);
    assert.equal(sim.junction_demand(-1,-1),'');
    sim.set_lights(node,true);
    const plan = JSON.parse(sim.light_plan(node));
    assert.deepEqual(plan.waiting,plan.phases.map(()=>0));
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
  } else if (['branch','bend'].includes(layout)) {
    assert.equal(sim.city_level(), 2, layout);
    pending(sim);
  }
  else {
    assert.equal(sim.city_level(), 1);
    assert.equal(sim.building_effects()[0], 1);
    assert(home.satisfaction < 0.5);
    assert(home.needs.some(n => n.title === 'Way to work' && n.cost > 0 && n.focus));
    assert(home.needs.some(n => n.title === 'Shop nearby' && n.cost > 0));
    if (layout === 'cut') assert.equal(Math.round(home.satisfaction * 100), 37);
    else {
      sim.set_road_lanes(1, 1);
      assert(sim.upgrade_build(new Float32Array([90,425,480,425]), 5, speed));
      assert(report(sim).satisfaction > 0.8);
      assert(report(sim).people.every(p => !p.doing.includes("No road")));
      assert.equal(sim.building_effects()[0], 0);
      assert(sim.undo());
      assert.equal(sim.building_effects()[0], 1);
      assert(report(sim).satisfaction < 0.5);
      assert(sim.redo());
      assert(report(sim).satisfaction > 0.8);
      assert(report(sim).people.every(p => !p.doing.includes("No road")));
    }
  }
  sim.free();
}
