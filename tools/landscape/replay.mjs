import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { builder } from "./layout.mjs";
import { terrainScreen } from "./screen.mjs";

const pkg = new URL(
  process.env.STOCK === "1" ? "../../app/src/pkg/" : "../../target/landscape/",
  import.meta.url,
);
const { Sim, initSync, steps_per_day, step_seconds } = await import(
  new URL("sim_wasm.js", pkg)
);
initSync({ module: readFileSync(new URL("sim_wasm_bg.wasm", pkg)) });
const second = Math.round(1 / step_seconds());
const day = steps_per_day();
export const screen = () => terrainScreen(Sim);
const percent = (n) => +(n * 100).toFixed(2);
const edits = () => ({ roads: 0, buildings: 0, refusedSites: 0, tiles: 0 });

function state(s) {
  const n = s.mission_numbers();
  return {
    clock: s.clock(),
    level: s.city_level(),
    people: s.glance()[0],
    cash: s.budget(),
    active: n[13],
    total: n[14],
    flow: percent(n[9]),
    satisfaction: percent(n[11]),
    assignments: JSON.parse(s.area_report()).commutes.length,
  };
}

function transit(s) {
  const lines = JSON.parse(s.bus_lines());
  return ["completed", "missed", "boarded"].map((key) =>
    lines.reduce((sum, line) => sum + line[key], 0),
  );
}

// One observation window without edits. Re-read geometry after every intervention.
export function observe(s, previousQueues = new Map(), sample = () => {}) {
  const lanes = s.lanes(),
    ends = [];
  for (let i = 0; i < lanes.length;) {
    i += 1 + 2 * lanes[i];
    ends.push([lanes[i - 2], lanes[i - 1]]);
  }
  const deliveries = s.delivery_count(),
    buses = transit(s),
    level = s.city_level();
  const result = {
    from: s.clock(),
    watchSeconds: day / second,
    peak: 0,
    peakWaiting: 0,
    delayedSamples: 0,
    readings: 0,
    below: 0,
  };
  const seen = new Map();
  for (let tick = 1; tick <= day; tick++) {
    s.step();
    const seconds = tick / second;
    if (!result.promotion && s.city_level() > level)
      result.promotion = { clock: s.clock(), seconds };
    if (tick % second) continue;
    // The label expires at the one-day boundary.
    if (tick === day - second && s.road_report) {
      s.new_roads();
      result.roadNotes = s.new_road_notes();
    }
    const n = s.mission_numbers(),
      delays = s.lane_delays(),
      waiting = s.queued_vehicles();
    const max = Math.max(0, ...delays),
      delay = +max.toFixed(1),
      at = ends[delays.indexOf(max)];
    if (n[4] && n[1] && n[0] === level) result.lastActive ??= seconds;
    if (!result.promotion) {
      result.readings++;
      if (n[9] < n[8]) result.below++;
    }
    if (delay >= 30) result.delayedSamples++;
    if (delay > result.peak)
      Object.assign(result, { peak: delay, peakAt: { seconds, at } });
    if (waiting > result.peakWaiting) {
      result.peakWaiting = waiting;
      result.peakWaitingAt = seconds;
    }
    const q = waiting >= 3 && s.queue_advice();
    if (q) {
      const key = [q.x, q.y].join(",");
      if (!seen.has(key)) {
        const event = {
          from: result.from,
          seconds,
          at: [q.x, q.y],
          evidence: q.evidence,
        };
        seen.set(key, event);
        if (previousQueues.has(key))
          result.recurring ??= {
            previous: previousQueues.get(key),
            current: event,
          };
      }
      q.free();
    }
    sample([percent(n[9]), delay, percent(n[11]), n[0], waiting], seconds, at);
  }
  previousQueues.clear();
  for (const [key, event] of seen) previousQueues.set(key, event);
  const [payDay, workers, onTime] = s.last_day();
  const statement = JSON.parse(s.city_finances()).days.find(
    (row) => row.day === payDay,
  );
  const [rides, missed, boardings] = transit(s).map(
    (value, i) => value - buses[i],
  );
  const counts = s.take_replay_counts
    ? JSON.parse(s.take_replay_counts())
    : null;
  if (counts?.firstWork != null) counts.firstWork /= second;
  return {
    ...result,
    ...state(s),
    payDay,
    workers,
    onTime,
    grants: statement?.activity.grants,
    operating: statement?.operating,
    deliveries: s.delivery_count() - deliveries,
    rides,
    missed,
    boardings,
    ...counts,
    comparison: s.commute_change(),
    ...(s.road_report ? { roadReport: JSON.parse(s.road_report()) } : {}),
  };
}

export function compare(save, plans, windows, sample, source) {
  const runs = {};
  if (Object.hasOwn(plans, "wait"))
    throw Error("The control must remain untouched");
  for (const [name, edit] of Object.entries({ wait: () => {}, ...plans })) {
    const s = Sim.load(save);
    s.set_generated_play(true);
    try {
      if (source) s.replay_baseline?.(source);
      const start = state(s),
        days = [],
        queues = new Map();
      const run = (runs[name] = {
        start,
        days,
        promotion: null,
        beforePromotion: { readings: 0, below: 0 },
      });
      try {
        edit(s);
      } catch (error) {
        run.rejected = error.message;
        continue;
      }
      run.cost = start.cash - s.budget();
      for (let d = 0; d < windows; d++) {
        const row = observe(s, queues, (...args) => sample?.(name, d, ...args));
        days.push(row);
        if (!run.promotion) {
          run.beforePromotion.readings += row.readings;
          run.beforePromotion.below += row.below;
          if (row.promotion)
            run.promotion = {
              clock: row.promotion.clock,
              seconds: (d * day) / second + row.promotion.seconds,
            };
        }
      }
      run.timeout = !run.promotion;
    } finally {
      s.free();
    }
  }
  return runs;
}

function play(seed, limit, plans, windows, sample) {
  const s = Sim.made_up(seed),
    opening = [],
    log = edits(),
    queues = new Map();
  s.set_generated_play(true);
  const { develop } = builder(s, seed, log);
  let built = 0;
  try {
    if (s.free_build() || !s.deck_enabled())
      throw Error("Expected normal money and finite batches");
    for (let d = 0; d < limit; d++) {
      Object.assign(log, edits());
      if (s.city_level() > built) {
        built = s.city_level();
        try {
          develop(built);
        } catch (error) {
          return {
            seed,
            opening,
            rejected: { ...state(s), ...log, reason: error.message },
          };
        }
      }
      opening.push({
        ...log,
        ...(d === 0 ? { firstRoad: 0 } : {}),
        ...observe(s, queues),
      });
      if (seed === 2 && built >= 16) break;
    }
    const start = state(s);
    if (seed === 2 && built < 16)
      return { seed, opening, start, timeout: true };
    const save = s.save();
    const roundabout =
      seed === 3733755443
        ? s.roundabout_preview(45, 0, 5, 0).split("\t")[5]
        : undefined;
    return {
      seed,
      opening,
      start,
      roundabout,
      runs: compare(save, plans, windows, sample, s),
    };
  } finally {
    s.free();
  }
}

const road =
  (...points) =>
  (s) =>
    builder(s, null, edits()).road(...points);
export const control = (sample) =>
  play(
    3733755443,
    12,
    {
      crossing: road(-470, 290, -180, 290),
      loop: road(450, -145, 450, 435),
      lights(s) {
        const junction = s.junction_at(45, 0, 5);
        s.set_lights(junction, true);
        if (!s.has_lights(junction)) throw Error("Lights unavailable");
      },
      priority(s) {
        const street = s.road_at(45, 75, 5);
        s.set_priority_road(street, true);
        if (!s.is_priority(street)) throw Error("Priority unavailable");
      },
    },
    3,
    sample,
  );
export const lateTown = (limit = 40, sample) =>
  play(2, limit, { crossing: road(400, 400, 400, 1040) }, 5, sample);

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  const run = new Map([
    ["control", control],
    ["late", lateTown],
    ["screen", screen],
  ]).get(process.argv[2]);
  if (!run) throw Error("Choose control, late or screen");
  console.log(JSON.stringify(run()));
}
