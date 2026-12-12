// Build the bindings with npm --prefix app run wasm before running these helpers.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { initSync, Sim } from '../src/pkg/sim_wasm.js';

initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
export const speed = 30 / 3.6;
export function street(sim, a, b, y = 425) {
  for (const x of [a, b]) sim.road_click(x, y, 3, false, true, speed);
  sim.road_stop();
}

export function hamlet(layout) {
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

export function report(sim, x = 105, y = 440) {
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

export { Sim };

export function hamletSave(layout) {
  const sim = hamlet(layout);
  try {
    for (let i = 0; i < 12000; i++) {
      if (layout === 'branch' && sim.mission_numbers()[12] > 0) break;
      sim.step();
    }
    const game = Buffer.from(sim.save()).toString('base64');
    return JSON.stringify({ map: 'hamlet', camera: null, people: 15, game });
  } finally {
    sim.free();
  }
}

if (import.meta.main) {
  if (process.argv.includes('--bench')) benchmark();
  else if (process.argv.includes('--saves')) {
    for (const layout of ['west', 'branch']) console.log(hamletSave(layout));
  }
}
