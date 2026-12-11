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
    sim.set_road_lanes(1, layout === 'two' ? 1 : 0);
    if (layout === 'east') street(sim, 75, 500);
    else street(sim, 500, 75);
  }
  for (const [model, x] of [[0,105],[0,140],[0,175],[0,210],[0,245],[3,285],[3,325],[6,365],[9,440]]) {
    assert(sim.build_place(x, model === 9 ? 410 : 440, model));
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
  for (const layout of ['west', 'two']) {
    const sim = hamlet(layout);
    for (let i = 0; i < 12000; i++) {
      if (layout === 'two' && sim.mission_numbers()[12] > 0) break;
      sim.step();
    }
    const save = { map: 'hamlet', camera: null, people: 15, game: Buffer.from(sim.save()).toString('base64') };
    console.log(JSON.stringify(save));
    sim.free();
  }
}
else for (const layout of ['west', 'east', 'cut', 'two']) {
  const sim = hamlet(layout);
  pending(sim);
  for (let i = 0; i < 12000 && sim.city_level() === 1; i++) sim.step();
  const home = report(sim);
  console.log(layout, sim.city_level(), home.satisfaction, sim.mission_numbers()[11]);
  if (layout === 'two') {
    assert(home.satisfaction > 0.8);
    assert.equal(sim.city_level(), 2);
    pending(sim);
  }
  else {
    assert.equal(sim.city_level(), 1);
    assert(home.satisfaction < 0.5);
    assert(home.needs.some(n => n.title === 'Way to work' && n.cost > 0 && n.focus));
    assert(home.needs.some(n => n.title === 'Shop nearby' && n.cost > 0));
    if (layout === 'cut') assert.equal(Math.round(home.satisfaction * 100), 37);
    else {
      sim.set_road_lanes(1, 1);
      assert(sim.upgrade_build(new Float32Array([90,425,480,425]), 5, speed));
      assert(report(sim).satisfaction > 0.8);
      assert(report(sim).people.every(p => !p.doing.includes("No road")));
      assert(sim.undo());
      assert(report(sim).satisfaction < 0.5);
      assert(sim.redo());
      assert(report(sim).satisfaction > 0.8);
      assert(report(sim).people.every(p => !p.doing.includes("No road")));
    }
  }
  sim.free();
}
