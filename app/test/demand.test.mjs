import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { Sim } from './hamlet.mjs';
import { survey, districtSize } from '../src/map/demand-survey.ts';

const buildings = new Float32Array([10,10,0,0,0,0, 40,20,0,0,0,0, 225,20,0,0,0,0, -5,20,0,0,0,0]);
const workers = new Int32Array([3,2,0,0, 0,2,1,-1, 1,2,1,1, 0,2,2,2]);

test('rank nearby commutes together by direction and access while keeping exact building counts', () => {
  const { counts, corridors, sites } = survey(buildings, workers, false);
  assert.deepEqual(counts, [1,2,1]);
  assert.equal(corridors.length, 3);
  assert.equal(corridors[0].count, 2);
  // Overview markers are averages. A focused arrow joins actual buildings.
  assert.deepEqual(corridors[0].home, [10,10]);
  assert.deepEqual(corridors[0].work, [225,20]);
  assert.equal(corridors[0].band, 1);
  assert.deepEqual(sites.get(0).access, [0,1,1]);
  assert.deepEqual(sites.get(2).access, [1,2,1]);
  assert.deepEqual(sites.get(2).live, [1,1,1]);
});

test('the live map excludes idle workers without changing the coverage details', () => {
  const { counts, corridors, sites } = survey(buildings, workers, true);
  assert.deepEqual(counts, [1,1,1]);
  assert.equal(corridors.length, 3);
  assert.deepEqual(sites.get(0).live, [0,0,1]);
  assert.deepEqual(sites.get(0).access, [0,1,1]);
});

test('overview colours show the most common trip and filters reveal smaller groups', () => {
  const overview = survey(buildings, workers, false);
  const jobs = overview.markers.find(m => !m.home);
  assert.equal(jobs.band, 1);
  assert.equal(jobs.count, 4);
  // A tie should be independent of which worker was surveyed first.
  const mixed = Int32Array.of(0,2,2,1, 0,2,0,2);
  assert.deepEqual(survey(buildings, mixed, false).markers.map(m => m.band), [0,0]);
  assert.deepEqual(survey(buildings, mixed, true).markers.map(m => m.band), [1,1]);
  const filtered = survey(buildings, workers, false, 100, 2);
  assert.deepEqual(filtered.markers.map(m => [m.band,m.count]), [[2,1],[2,1]]);
  assert.deepEqual(filtered.counts, overview.counts);
});

test('Millbrook coverage matches the bus preview, with no change to the save', () => {
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-5.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  const stops = new Float32Array([...sim.bus_stop(51, -182, 35), ...sim.bus_stop(51, 75, 35)]);
  const { demand } = JSON.parse(sim.bus_plan(stops));
  assert(demand > 0);
  const line = sim.set_bus_line(0, stops, 3, 10);
  const before = sim.save();
  const read = live => survey(sim.buildings(), sim.bus_demand(), live).counts;
  assert.equal(read(false)[2], demand);
  assert.equal(read(true)[2], 0);
  assert.deepEqual(sim.save(), before);
  sim.pause_bus_line(line, true);
  assert.equal(read(false)[2], 0);
  sim.pause_bus_line(line, false);
  assert.equal(read(false)[2], demand);
  sim.demolish(sim.road_at(stops[0], stops[1], 1));
  assert(JSON.parse(sim.bus_lines())[0].broken);
  assert.equal(read(false)[2], 0);
  assert(sim.undo());
  assert.equal(read(false)[2], demand);
  sim.remove_bus_line(line);
  assert.equal(read(false)[2], 0);
  sim.free();
});

test('town markers combine nearby homes but a focused corridor stays within walking range', () => {
  const town = new Float32Array([10,0,0,0,0,0, 170,0,0,0,0,0, 900,0,0,0,0,0, 1000,0,0,0,0,0, 20,0,0,0,0,0]);
  const trips = Int32Array.of(0,2,0,1, 1,2,0,1, 3,4,0,1);
  assert.equal(survey(town, trips, false).corridors.length, 3);
  const area = survey(town, trips, false, 600);
  assert.equal(area.markers.length, 4);
  assert.deepEqual(area.corridors.map(c => c.count), [1,1,1]);
  assert.deepEqual(area.counts, [3,0,0]);
});

test('zoom splits home and job markers and corridors without changing the worker totals', () => {
  const overview = survey(buildings, workers, false, 100);
  const close = survey(buildings, workers, false, 0);
  assert.deepEqual(overview.counts, close.counts);
  assert.equal(overview.markers.length, 3);
  assert.equal(close.markers.length, 4);
  assert.equal(close.corridors.length, 4);
  assert.equal(overview.markers.find(m => !m.home).count, 4);
  assert.equal(overview.markers.find(m => m.home && m.at[0] > 0).count, 3);
  const filtered = survey(buildings, workers, false, 100, 1);
  assert.deepEqual(filtered.markers.map(m => m.count), [2,2]);
  assert.deepEqual(filtered.counts, close.counts);
});

test('draft gains and losses match changes to the demand map across a shared stop', () => {
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-5.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  try {
    const home = sim.bus_stop(51, -163, 35);
    const hub = sim.bus_stop(124, -55, 35);
    const work = sim.bus_stop(51, 47, 35);
    const access = () => survey(sim.buildings(), sim.bus_demand(), false).counts;
    const edit = (id, stops) => {
      const [before] = access();
      const plan = JSON.parse(sim.bus_plan(stops, id));
      const saved = sim.set_bus_line(id, stops, 4, 5);
      assert.equal(before - access()[0], plan.gained - plan.lost);
      return saved;
    };
    edit(0, [...home, ...hub]);
    const second = edit(0, [...hub, ...work]);
    assert(access()[1] > 0);
    const direct = edit(0, [...home, ...work]);
    sim.pause_bus_line(direct, true);
    const [before] = access();
    edit(second, [...home, ...hub]);
    assert(access()[0] > before);
    sim.pause_bus_line(direct, false);
    edit(second, [...hub, ...work]);
  } finally {
    sim.free();
  }
});

test('city scale groups thousands of workers into a readable overview', () => {
  const town = JSON.parse(readFileSync(new URL('../src/towns/playtests/level-100.json', import.meta.url)));
  const sim = Sim.load(Buffer.from(town.game, 'base64'));
  try {
    const workers = sim.bus_demand();
    const overview = survey(sim.buildings(), workers, false, districtSize(0.08));
    assert(overview.markers.length <= 60);
    assert.equal(overview.markers.reduce((sum, m) => sum + m.count, 0), 2 * (workers.length / 4));
    for (const flow of overview.corridors) {
      for (const site of flow.members.keys()) {
        const [x,y] = site.home ? flow.home : flow.work;
        assert(Math.hypot(site.at[0] - x, site.at[1] - y) <= 100);
      }
    }
    assert.equal(districtSize(2), 0);
  } finally {
    sim.free();
  }
});
