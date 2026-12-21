import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { floats_per_vehicle, initSync, Sim, step_seconds, steps_per_day } from '../src/pkg/sim_wasm.js';

const { memory } = initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

function loadPlaytest(level) {
  const file = new URL(`../src/towns/playtests/level-${level}.json`, import.meta.url);
  const { game, people } = JSON.parse(readFileSync(file, 'utf8'));
  return { sim: Sim.load(Buffer.from(game, 'base64')), people };
}

// Count the passenger cars the player sees, excluding freight and buses.
function passengerCars(sim) {
  const stride = floats_per_vehicle();
  const frame = new Float32Array(memory.buffer, sim.frame_ptr(), stride * sim.draw_count());
  let cars = 0;
  for (let base = 0; base < frame.length; base += stride) {
    if (frame[base + 8] === 0) cars++;
  }
  return cars;
}

for (const level of [5, 10, 18, 25, 100]) {
  test(`level ${level} opens in progress with traffic and the next building batch`, () => {
    const { sim, people } = loadPlaytest(level);
    assert.equal(sim.free_build(), false);
    assert(sim.deck_enabled() && sim.budget() > 0);
    assert(sim.vehicle_count() > 0);
    if (level === 25) assert(passengerCars(sim) >= 60, 'Millwater opens in rush hour');
    const [city, , remaining, built, , , , , target, flow, , , , , total] = sim.mission_numbers();
    assert.equal(city, level);
    assert(built > remaining && remaining > 0);
    assert.equal(total, remaining);
    assert(flow >= target);
    if (level >= 18) {
      const roads = sim.roads();
      let motorways = 0;
      for (let i = 0; i < roads.length; i += 3 + 2 * roads[i]) {
        if (Math.round(roads[i + 1] * 3.6) === 120) motorways++;
      }
      assert(motorways >= 2 && sim.raised_roads().length > 0);
    }
    for (let i = 0; i < 50; i++) sim.step();
    assert.deepEqual([...sim.glance().slice(0, 2)], [people, level]);
    sim.free();
  });
}

const days = process.env.ROADWRIGHT_SOAK === '1' ? 50 : 3;
for (const [level, population] of [[10, 275], [25, 951]]) {
  test(`level ${level} uses curved streets, avenues, boulevards and public transport`, () => {
    const { sim } = loadPlaytest(level);
    try {
      const roads = sim.roads();
      const types = new Set();
      let curves = 0;
      for (let i = 0; i < roads.length; i += 3 + 2 * roads[i]) {
        types.add(Math.round(roads[i + 1] * 3.6));
        if (roads[i] > 2) curves++;
      }
      for (const speed of [30, 50, 70]) assert(types.has(speed), `missing ${speed} km/h roads`);
      assert(curves >= 8);
      assert(JSON.parse(sim.bus_lines()).length > 0);
    } finally {
      sim.free();
    }
  });

  test(`level ${level} keeps traffic moving through ${days} days of rush hours`, () => {
    const { sim } = loadPlaytest(level);
    try {
      // Check every lane against the simulation's jam threshold once a second.
      const perSecond = Math.round(1 / step_seconds());
      const perDay = steps_per_day();
      const rides = JSON.parse(sim.bus_lines())[0].completed;
      for (let day = 1; day <= days; day++) {
        let cars = 0;
        const deliveries = sim.delivery_count();
        for (let step = 1; step <= perDay; step++) {
          sim.step();
          if (step % perSecond) continue;
          if (level === 25) cars += passengerCars(sim);
          assert.equal(sim.queue_advice(), undefined, `unexpected advice on day ${day}, step ${step}`);
          const delay = Math.max(...sim.lane_delays());
          assert(delay < 30, `day ${day}, step ${step} lost ${delay}s on one lane`);
        }
        if (level === 25) {
          const average = cars / (perDay / perSecond);
          assert(average >= 35, `day ${day} averaged only ${average} passenger cars`);
        }
        assert.equal(sim.glance()[0], population);
        assert(sim.last_day()[2] > 0, `day ${day} had no on-time workers`);
        assert(sim.delivery_count() > deliveries, `day ${day} had no deliveries`);
        const [, , , , , , , , target, flow] = sim.mission_numbers();
        assert(flow >= target, `day ${day} flow ${flow} fell below ${target}`);
      }
      assert(JSON.parse(sim.bus_lines())[0].completed > rides, 'commuters used the bus');
    } finally {
      sim.free();
    }
  });
}

test('the level 100 city has residents and workplaces across the whole map', () => {
  const { sim } = loadPlaytest(100);
  const [, x, y, size, radius] = sim.tile_info();
  const tiles = sim.unlocked_tiles();
  assert.equal(tiles.length, 2 * (2 * radius + 1) ** 2);
  const buildings = sim.buildings();
  for (let t = 0; t < tiles.length; t += 2) {
    let homes = 0, jobs = 0;
    for (let i = 0; i < buildings.length; i += 6) {
      if (Math.round((buildings[i] - x) / size) !== tiles[t] ||
          Math.round((buildings[i + 1] - y) / size) !== tiles[t + 1]) continue;
      if (buildings[i + 3] < 3) homes++;
      else jobs++;
    }
    assert(homes >= 10 && jobs >= 10, `too few homes or jobs in ${tiles[t]},${tiles[t + 1]}`);
  }
  sim.free();
});

test('both carriageways in Alderhaven connect through to the ring', () => {
  const { sim } = loadPlaytest(100);
  const roads = sim.roads();
  const ends = new Map();
  const motorway = new Set();
  for (let i = 0; i < roads.length; i += 3 + 2 * roads[i]) {
    // Each end of a motorway must meet another road or a pair of ramps.
    for (const j of [i + 3, i + 1 + 2 * roads[i]]) {
      const point = [Math.round(roads[j]), Math.round(roads[j + 1])].join(',');
      ends.set(point, (ends.get(point) ?? 0) + 1);
      if (Math.round(roads[i + 1] * 3.6) === 120) motorway.add(point);
    }
  }
  assert(motorway.size > 0);
  for (const point of motorway) assert(ends.get(point) >= 2, `motorway ends at ${point}`);
  sim.free();
});

test('running ahead agrees with local driving and never replays over edits', () => {
  const { sim } = loadPlaytest(100);
  const ahead = Sim.load(sim.save());
  const local = Sim.load(sim.save());
  const revision = sim.edit_revision();
  for (let i = 0; i < 80; i++) {
    const plan = ahead.plan_step();
    assert(sim.follow_step(revision, plan));
    local.step();
    assert(!sim.follow_step(revision, plan), 'a step cannot be used twice');
  }
  assert(Buffer.from(sim.save()).equals(local.save()));
  assert.equal(sim.mission_card(), local.mission_card());
  const pending = ahead.plan_step();
  const roads = sim.roads();
  const id = sim.road_at(roads[3], roads[4], 4);
  assert(id >= 0);
  sim.demolish(id);
  const after = sim.save();
  assert(!sim.follow_step(revision, pending));
  assert(Buffer.from(sim.save()).equals(after));
  const cut = sim.edit_revision();
  assert(sim.undo());
  assert(!sim.follow_step(cut, pending));
  assert(!sim.follow_step(revision, pending));
  const undone = sim.edit_revision();
  assert(sim.redo());
  assert(!sim.follow_step(undone, pending));
  const redone = sim.edit_revision();
  sim.clear_traffic();
  assert(!sim.follow_step(redone, pending));
  for (const game of [sim, ahead, local]) game.free();
});

test('Look traces the remaining trip of a freight truck and a delivery van in Millbrook', () => {
  const { sim } = loadPlaytest(5);
  try {
    sim.set_generated_play(true);
    // Both deliveries end at shops on the same street, by different driveways.
    for (const [x, y, kind, stopX] of [
      [-32, 49, 'Freight truck', 51],
      [-202, 134, 'Delivery van', -129],
    ]) {
      assert(sim.pick(x, y, 3));
      assert.ok(sim.inspect().startsWith(kind));
      const route = sim.route_at(0, 0);
      assert.ok(route.length >= 4, kind);
      assert.ok(Math.hypot(route[0] - x, route[1] - y) < 6);
      assert.ok(Math.hypot(route.at(-2) - stopX, route.at(-1) - 49) < 1);
      sim.deselect();
      assert.equal(sim.inspect_route().length, 0);
    }
    assert(sim.pick(-32, 49, 3));
    for (let i = 0; i < steps_per_day() && sim.inspect(); i++) sim.step();
    assert.equal(sim.inspect(), '');
    assert.equal(sim.inspect_route().length, 0);
  } finally {
    sim.free();
  }
});

test('compact freight sites describe every supply link in Alderhaven', () => {
  const { sim } = loadPlaytest(100);
  const sites = sim.supply_sites();
  const links = sim.supply_links();
  let n = 0;
  for (let i = 0; i < sites.length; i += 5) {
    for (let j = 0; j < sites.length; j += 5) {
      if (i !== j && (sites[i + 2] & sites[j + 3])) {
        for (const k of [i, i + 1, j, j + 1, i + 4]) assert.equal(sites[k], links[n++]);
      }
    }
  }
  assert(n > 0 && n === links.length);
  sim.free();
});

test('the mission survey shares exact building effects only until a tick or edit', () => {
  const { sim } = loadPlaytest(100);
  const original = sim.building_effects();
  sim.mission_card();
  const matches = data => assert(Buffer.from(sim.building_effects().buffer).equals(Buffer.from(data.buffer)));
  matches(original);
  const [x,y] = sim.buildings();
  assert(sim.demolish_building(x, y));
  const copy = Sim.load(sim.save());
  matches(copy.building_effects());
  sim.mission_card();
  sim.step();
  copy.step();
  matches(copy.building_effects());
  copy.free();
  sim.free();
});

test('Millbrook commuters ride a line and finish their trips after a save', () => {
  const { sim } = loadPlaytest(5);
  const stops = new Float32Array([...sim.bus_stop(51, -182, 35), ...sim.bus_stop(51, 75, 35)]);
  const plan = JSON.parse(sim.bus_plan(stops));
  assert.equal(plan.problem, null);
  assert.ok(plan.demand > 0);
  sim.set_bus_line(0, stops, 3, 10);
  let carrying;
  for (let i = 0; i < steps_per_day(); i++) {
    sim.step();
    if (i % 20) continue;
    carrying = JSON.parse(sim.bus_lines())[0].buses.find(b => b.load && b.moving);
    if (carrying) break;
  }
  assert.ok(carrying, 'someone boarded a moving bus');
  assert.ok(sim.pick(...carrying.pos, 3));
  assert.match(sim.inspect(), /Line 1 · Bus .*\n\d+ of 16 seats .*\n.+ · Stop [12]/);
  const copy = Sim.load(sim.save());
  assert.equal(copy.bus_lines(), sim.bus_lines());
  const before = JSON.parse(copy.bus_lines())[0].completed;
  for (let i = 0; i < steps_per_day() / 2; i++) copy.step();
  assert.ok(JSON.parse(copy.bus_lines())[0].completed > before);
  sim.free();
  copy.free();
});

test('Millbrook riders make the change that the line preview promises', () => {
  const { sim } = loadPlaytest(5);
  const north = sim.bus_stop(51, -163, 35);
  const market = sim.bus_stop(124, -55, 35);
  const works = sim.bus_stop(51, 47, 35);
  const hub = sim.place_bus_stop(...market);
  sim.rename_bus_stop(hub, 'Market Square');
  sim.set_bus_line(0, [...north, ...market], 4, 5);
  const second = [...market, ...works];
  assert.ok(JSON.parse(sim.bus_plan(second)).connections > 0);
  sim.set_bus_line(0, second, 4, 5);
  assert.equal(JSON.parse(sim.bus_stops()).length, 3);
  for (let i = 0; i < 3000; i++) sim.step();
  const copy = Sim.load(sim.save());
  const stop = JSON.parse(copy.bus_stops()).find(s => s.id === hub);
  assert.equal(stop.name, 'Market Square');
  assert.ok(stop.transfers > 0);
  assert.ok(JSON.parse(copy.bus_lines())[1].completed > 0);
  copy.free();
  sim.free();
});

test('background bus routes follow the saved geometry across edits and removal', () => {
  const { sim } = loadPlaytest(5);
  try {
    const homes = sim.bus_stop(51, -163, 35);
    const jobs = sim.bus_stop(51, 47, 35);
    const hub = sim.bus_stop(124, -55, 35);
    const id = sim.set_bus_line(0, [...homes, ...jobs], 3, 10);
    const paths = () => JSON.parse(sim.bus_paths(id));
    const direct = paths();
    assert.deepEqual(direct, JSON.parse(sim.bus_plan([...homes, ...jobs], id)).paths);
    sim.set_bus_line(id, [...homes, ...hub, ...jobs], 3, 10);
    assert.equal(paths().length, 4);
    assert.notDeepEqual(paths(), direct);
    sim.remove_bus_line(id);
    assert.deepEqual(paths(), []);
  } finally {
    sim.free();
  }
});

test('Millbrook can run a surplus, but too many buses cost more than they earn', () => {
  function operatingResult(fleet, peakEnd = 0) {
    const { sim } = loadPlaytest(5);
    try {
      const stops = [...sim.bus_stop(51, -163, 35), ...sim.bus_stop(81, 47, 35)];
      if (peakEnd) {
        const morning = [...sim.bus_stop(0, -266, 35), ...sim.bus_stop(-108, -273, 35)];
        sim.set_bus_service(0, morning, [3, fleet, peakEnd, 0, 20, 0], 5);
      } else {
        sim.set_bus_line(0, stops, fleet, 5);
      }
      for (let tick = 0; tick < steps_per_day() * 7; tick++) sim.step();
      // Compare only full days, excluding purchases and the day in progress.
      const days = JSON.parse(sim.bus_history(1)).slice(0, -1);
      assert.equal(days.length, 6);
      return days.reduce((sum, d) => sum + d.fares + d.funding - d.costs, 0);
    } finally {
      sim.free();
    }
  }
  // Two buses cover their costs through 09:00. An extra bus or hour loses
  // money: the tenth hour about breaks even, so it earns less than it costs.
  const two = operatingResult(2, 9);
  assert(two > 0);
  assert(operatingResult(3, 9) < 0);
  assert(operatingResult(2, 10) < two);
  assert(operatingResult(3, 10) < 0);
  const six = operatingResult(6);
  assert(six < 0 && six < operatingResult(3));
});

test('two named settlements report actual shopping arrivals and current work links', () => {
  const { sim } = loadPlaytest(5);
  try {
    const initial = JSON.parse(sim.area_report());
    assert.deepEqual(initial.region, []);
    // Visits are recorded only while the map has named areas.
    const cells = new Map(initial.plots.map(({ pos }) => {
      const cell = pos.map(v => Math.floor(v / 25));
      return [cell.join(), cell];
    }));
    const first = { name: 'West', id: 1, parent: 0, market: 0, cells: [...cells.values()] };
    assert.equal(sim.set_areas(JSON.stringify([first])), '');
    for (let tick = 0, day = steps_per_day(); tick < day; tick++) sim.step();
    const before = JSON.parse(sim.area_report());
    // Find a street division crossed by both shoppers and workers.
    const column = ([x]) => Math.floor(x / 25);
    const crosses = (cut) => ([a, b]) => (column(a) < cut) !== (column(b) < cut);
    const cut = before.plots.map(p => column(p.pos)).find(x =>
      before.visits.some(crosses(x)) && before.commutes.some(crosses(x)));
    assert.notEqual(cut, undefined);
    const plan = ['West', 'East'].map((name, i) => ({
      ...first, name, id: i + 1,
      cells: first.cells.filter(([x]) => (x < cut) === (i === 0)),
    }));
    assert.equal(sim.set_areas(JSON.stringify(plan)), '');
    const { region, visits, commutes } = JSON.parse(sim.area_report());
    assert.equal(region.length, 2);
    assert.equal(region[0].residents + region[1].residents, sim.glance()[0]);
    assert.deepEqual(visits, before.visits);
    assert.deepEqual(commutes, before.commutes);
    assert(region.some(row => ['workers', 'industry'].includes(row.idea?.kind)));
  } finally {
    sim.free();
  }
});
