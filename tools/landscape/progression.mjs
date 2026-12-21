// Shadow readings only. Never feed an alternate score back to the game.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { builder } from './layout.mjs';

export function periods(hours) {
  function window(start, length = 4) {
    const sums = Array(6).fill(0);
    for (let i = 0; i < length; i++)
      hours[(start + i) % 24].forEach((value, j) => sums[j] += value);
    const [total, onTime, fresh, freshOnTime, office, production] = sums;
    return { start, total, onTime, fresh, freshOnTime, office, production };
  }
  const busiest = hours.map((_, h) => window(h))
    .reduce((a, b) => b.total > a.total ? b : a);
  return { morning: window(6), evening: window(16), busiest, all: window(0, 24) };
}

export function trial(n, sample, fixed) {
  const { history, live, hours, blocked, challenge } = sample;
  const { busiest, all } = periods(hours);
  const blend = history == null || live == null ? n[9] : Math.fround(.8 * history + .2 * live);
  function common(flow) {
    if (!n[1]) return 'placement';
    if (!n[4]) return 'trips';
    if (!n[15]) return 'pending';
    if (n[11] < n[10]) return 'satisfaction';
    if (flow < n[8]) return 'flow';
    return 'pass';
  }
  const current = challenge && !challenge.done ? 'challenge' : common(n[9]);
  function rush(period) {
    if (n[0] < 5 && n[0] !== 2) return current;
    if (common(n[9]) !== 'pass') return common(n[9]);
    if (blocked) return 'access';
    if (n[0] === 2)
      return !all.fresh ? 'sparse' : all.freshOnTime * 5 >= all.fresh * 2 ? 'pass' : 'new shifts';
    if (live != null && live < n[8]) return 'queue';
    if (!period || period.total < 4) return 'sparse';
    return period.onTime / period.total >= n[8] ? 'pass' : 'shifts';
  }
  return { current, history: n[0] >= 5 ? common(blend) : current,
    rolling: rush(busiest), completed: rush(fixed) };
}

async function run() {
  const { Sim, initSync, steps_per_day, step_seconds } = await import('../../target/landscape/sim_wasm.js');
  initSync({ module: readFileSync(new URL('../../target/landscape/sim_wasm_bg.wasm', import.meta.url)) });
  const second = Math.round(1 / step_seconds()), day = steps_per_day();
  for (const seed of [3733755443, 2]) {
    const s = Sim.generated(seed);
    s.set_generated_play(true);
    const layout = builder(s, seed, { roads: 0, buildings: 0, tiles: 0, refusedSites: 0 });
    let built = 0, fixed, previous, follow;
    const streak = {};
    try {
      for (let d = 0; d < (seed === 2 ? 40 : 12); d++) {
        if (s.city_level() > built) {
          follow = undefined;
          layout.develop(built = s.city_level());
        }
        for (let i = 1; i <= day; i++) {
          const before = s.city_level();
          s.step();
          if (before !== s.city_level())
            console.log(JSON.stringify({ seed, tick: d * day + i, promoted: before }));
          // Once the last trip has arrived, observe every step until promotion.
          // Otherwise no rule can pass. Keep one-second demand samples.
          if (i % second && (before !== built || !s.mission_numbers()[4])) continue;
          const n = s.mission_numbers(), sample = JSON.parse(s.progression_sample());
          const windows = periods(sample.hours);
          const elapsed = i / second;
          if (elapsed === 45 || elapsed === 145) {
            const period = elapsed === 45 ? windows.morning : windows.evening;
            if (period.total >= 4) fixed = { ...period, tick: d * day + i };
          }
          if (fixed && d * day + i - fixed.tick >= day) fixed = undefined;
          if (elapsed === 95 && [2, 5, 9, 16].includes(built)) {
            const copy = Sim.load(s.save());
            try {
              copy.set_generated_play(true);
              const restored = JSON.parse(copy.progression_sample());
              console.log(JSON.stringify({ seed, tick: d * day + i, reload: n[0],
                shiftsAgree: JSON.stringify(restored.hours) === JSON.stringify(sample.hours),
                before: trial(n, sample, fixed), after: trial(copy.mission_numbers(), restored) }));
            } finally { copy.free(); }
          }
          const result = trial(n, sample, fixed);
          // Do the traffic conditions recover during the same no-edit interval?
          // This is a reading after promotion, never another level decision.
          if (follow && n[0] !== follow.level && sample.live != null && sample.live >= follow.target) {
            console.log(JSON.stringify({ seed, tick: d * day + i, recoveredLive: follow.level,
              ticksSince: d * day + i - follow.tick, waiting: s.queued_vehicles(),
              live: sample.live, busiest: windows.busiest }));
            follow = undefined;
          }
          const passed = [];
          for (const [key, reason] of Object.entries(result)) {
            streak[key] = reason === 'pass' ? (streak[key] || 0) + 1 : 0;
            if (streak[key] === 3 * second) passed.push(key);
          }
          if (passed.includes('current') && result.rolling === 'queue')
            follow = { tick: d * day + i, level: n[0], target: n[8] };
          const state = JSON.stringify([n[0], result]);
          if (state !== previous || passed.length || [45, 145, 240].includes(elapsed)) {
            const { hours, ...evidence } = sample;
            console.log(JSON.stringify({ seed, tick: d * day + i, clock: s.clock(),
              level: n[0], result, passed, ...windows, fixed, ...evidence,
              satisfaction: n[11], targetSatisfaction: n[10],
              hint: JSON.parse(s.mission_card()).shift_hint,
              flow: n[9], target: n[8], waiting: s.queued_vehicles(), active: n[13], total: n[14] }));
          }
          previous = state;
        }
        if (built >= 16) break;
      }
    } finally { s.free(); }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await run();
