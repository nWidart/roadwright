import assert from 'node:assert/strict';
import { pathToFileURL } from 'node:url';
import { readFileSync } from 'node:fs';
import { Sim, initSync, steps_per_day } from '../../target/landscape/sim_wasm.js';
import { builder } from './layout.mjs';
import { developNetwork, seed } from './network-start.mjs';

export function adjustment(plan, level, grant, onTime) {
  if (plan === 'grants' && level >= 6) return -Math.floor(grant / 4);
  return plan === 'pay' ? Math.max(0, onTime - 50) : 0;
}

// A shadow ledger only. The site survives renaming and a change of writer.
// A denied episode cannot be claimed again by waiting out the cooldown.
export function restore(ledger, { site, issue, day, episode, product, evidence }, amount) {
  const required = issue === 'noise' ? 'quiet with service' : 'received ' + product;
  if (evidence !== required) return 0;
  const account = ledger[site + '/' + issue] ??= { episode: -1, paid: -3 };
  if (episode <= account.episode) return 0;
  account.episode = episode;
  if (day - account.paid < 3) return 0;
  account.paid = day;
  return amount;
}

// Replay the successful outcomes of the service tests, then deliberately
// cause another outage. The game has no durable ID for the underlying fault.
export function rewards(issue, amount) {
  let ledger = {};
  const event = { issue, site: '80,17', episode: 1, day: 1, product: 'food',
    evidence: issue === 'noise' ? 'quiet with service' : 'received food' };
  const claim = change => restore(ledger, { ...event, ...change }, amount);
  const first = claim({});
  ledger = JSON.parse(JSON.stringify(ledger));
  const duplicate = claim({ day: 4 });
  const repeat = claim({ day: 4, episode: 2 });
  return { issue, amount, first, duplicate, repeat, total: first + duplicate + repeat };
}

const books = sim => JSON.parse(sim.city_finances());
const road = (sim, ...points) => builder(sim, seed, { roads: 0 }).road(...points);

// Each window begins at 06:00. Post adjustments after the corresponding
// game transaction, before the next step or purchase.
function advance(sim, plan) {
  sim.sample_private_drives();
  let level = sim.city_level(), delta = 0;
  const loads = sim.delivery_count();
  const day = steps_per_day();
  for (let tick = 1; tick <= day; tick++) {
    sim.step();
    if (sim.city_level() !== level) {
      level = sim.city_level();
      const f = books(sim);
      const grant = tick === 3 * day / 4 ? f.days.at(-1).activity.grants + f.today.grants : f.today.grants;
      const change = adjustment(plan, level, grant, 0);
      if (change) sim.add_budget(change);
      delta += change;
    }
    if (tick === 3 * day / 4 && plan === 'pay') {
      delta = adjustment(plan, level, 0, sim.last_day()[2]);
      if (delta) sim.add_budget(delta);
    }
  }
  const [date, workers, onTime] = sim.last_day();
  const report = books(sim).days.at(-1);
  assert.equal(report.day, date);
  const { drives } = JSON.parse(sim.take_replay_counts());
  return { level, date, workers, onTime, missed: sim.missed_pay(), delta,
    operating: report.operating + (plan === 'pay' ? delta : 0),
    cash: sim.budget(), loads: sim.delivery_count() - loads, report, drives };
}

function copy(bytes) {
  const town = Sim.load(bytes);
  town.set_generated_play(true);
  assert.deepEqual(town.save(), bytes);
  return town;
}

function branch(bytes, plan, points, edit) {
  const sim = copy(bytes);
  try {
    const start = sim.budget();
    if (edit) road(sim, ...points);
    const price = start - sim.budget();
    const days = Array.from({ length: 3 }, () => advance(sim, plan));
    const result = { price, days };
    if (edit && plan === 'control') {
      const [x, y, a, b] = points;
      const id = sim.road_at(x + (a - x) * 0.1, y + (b - y) * 0.1, 4);
      assert.ok(id >= 0);
      const cash = sim.budget();
      sim.demolish(id);
      assert.equal(sim.road_at(x + (a - x) * 0.1, y + (b - y) * 0.1, 4), -1);
      result.refund = sim.budget() - cash;
      result.broken = advance(sim, plan);
    }
    return result;
  } finally { sim.free(); }
}

function prices(bytes) {
  const town = copy(bytes);
  try {
    town.interchange_preview(180, 820, 4, 0, 0);
    const diamond = town.preview_cost();
    assert.ok(diamond > 0);
    town.set_road_lanes(1, 1);
    const pieces = [];
    town.road_click(-470, 290, 4, false, true, 30 / 3.6);
    for (const [x, level] of [[-430, 0], [-365, 1], [-265, 1], [-220, 0], [-180, 0]]) {
      const cash = town.budget();
      town.set_road_level(level);
      assert.ok(town.road_click(x, 290, 4, false, true, 30 / 3.6), town.preview_note());
      pieces.push(cash - town.budget());
    }
    town.road_stop();
    return { diamond, pieces, bridge: pieces.reduce((a, b) => a + b), maintenance: books(town).forecast.assessment.maintenance };
  } finally { town.free(); }
}

function trial(regional, plan) {
  const town = Sim.generated(seed);
  town.set_generated_play(true);
  const opening = [];
  try {
    assert.equal(town.budget(), 3000);
    developNetwork(town, regional, sim => opening.push(advance(sim, plan)));
    const points = regional ? [-470, 290, -180, 290] : [-160, 145, -160, 290];
    const bytes = town.save();
    const quotes = regional ? prices(bytes) : null;
    const wait = branch(bytes, plan, points, false);
    const link = branch(bytes, plan, points, true);
    // Stress only. Drain the balance after buying the unsuccessful edit.
    road(town, ...points);
    town.add_budget(80 - town.budget());
    const recovery = [];
    while (town.budget() < (quotes?.diamond ?? link.price) && recovery.length < 14) {
      recovery.push(advance(town, plan));
    }
    const paused = books(town).unfunded;
    const recoveryDays = price => {
      const index = recovery.findIndex(day => day.cash >= price);
      return index < 0 ? null : index + 1;
    };
    const daysToAfford = { link: recoveryDays(link.price), bridge: quotes && recoveryDays(quotes.bridge),
      diamond: quotes && recoveryDays(quotes.diamond) };
    if (regional && town.budget() >= quotes.diamond) {
      assert.ok(town.interchange_build(180, 820, 4, 0, 0));
    }
    return { regional, plan, opening, wait, link, recovery, quotes, paused, daysToAfford };
  } catch (error) {
    throw new Error(JSON.stringify({ regional, plan, cash: town.budget() }), { cause: error });
  } finally { town.free(); }
}

// A short street avoids a 290 m detour. Keep the same jobs and doors.
function shortcut() {
  const town = Sim.generated(seed);
  town.set_generated_play(true);
  try {
    for (const points of [[-175, 0, 35, 0], [35, 0, 35, 145], [35, 145, 145, 145],
      [145, 145, 145, 0], [145, 0, 450, 0]]) road(town, ...points);
    for (const [model, x] of [[0, -140], [0, -105], [0, -70], [0, -35], [0, 0],
      [6, 185], [3, 235], [3, 275], [9, 330]]) {
      assert.ok(town.build_place(x, model === 9 ? -20 : 16, model));
      town.build_end();
    }
    const opening = Array.from({ length: 3 }, () => advance(town, 'control'));
    const bytes = town.save();
    const points = [35, 0, 145, 0];
    const wait = branch(bytes, 'control', points, false);
    const link = branch(bytes, 'control', points, true);
    const key = drive => drive.slice(0, 3).join('/');
    const before = new Set(opening.flatMap(d => d.drives.map(key)));
    const seen = new Set();
    for (const day of link.days) {
      const users = new Set(day.drives.filter(d => d[3]).map(key));
      day.adoption = { users: users.size, new: [...users].filter(id => !seen.has(id)).length,
        matched: [...users].filter(id => before.has(id)).length };
      users.forEach(id => seen.add(id));
    }
    assert.ok(seen.size > 0);
    assert.ok(link.broken.drives.every(drive => !drive[3]));
    const returned = new Set(link.broken.drives.map(key).filter(id => seen.has(id)));
    return { shortcut: true, opening, wait, link, distinct: seen.size, returned: returned.size };
  } finally { town.free(); }
}

function mature() {
  const town = Sim.generated(2);
  town.set_generated_play(true);
  try {
    const layout = builder(town, 2, { roads: 0, buildings: 0, refusedSites: 0, tiles: 0 });
    let built = 0;
    const opening = [];
    while (built < 16 && opening.length < 40) {
      if (town.city_level() > built) layout.develop(built = town.city_level());
      opening.push(advance(town, 'control'));
    }
    assert.equal(built, 16);
    const bytes = town.save();
    const points = [400, 400, 400, 1040];
    return { seed: 2, opening, wait: branch(bytes, 'control', points, false),
      link: branch(bytes, 'control', points, true) };
  } finally { town.free(); }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  initSync({ module: readFileSync(new URL('../../target/landscape/sim_wasm_bg.wasm', import.meta.url)) });
  for (const issue of ['noise', 'delivery']) {
    for (const amount of [0, 75, 100]) console.log(JSON.stringify(rewards(issue, amount)));
  }
  for (const regional of [false, true]) {
    for (const plan of ['control', 'grants', 'pay']) console.log(JSON.stringify(trial(regional, plan)));
  }
  console.log(JSON.stringify(shortcut()));
  console.log(JSON.stringify(mature()));
}
