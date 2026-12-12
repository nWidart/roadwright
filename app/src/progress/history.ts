import type { Sim } from '../pkg/sim_wasm.js';

export type Sample = {
  clock: string;
  trips: number | null;
  queues: number;
  money: number;
  happiness: number | null;
};

// A day of half-hour readings, including both ends. Each town starts its
// own record when opened, even when it came from a save.
const INTERVALS = 48;

export class TownHistory {
  readonly samples: Sample[] = [];
  private readonly sim: Sim;
  private readonly interval: number;
  private steps = 0;

  constructor(sim: Sim, stepsPerDay: number) {
    this.sim = sim;
    this.interval = Math.round(stepsPerDay / INTERVALS);
    this.record();
  }

  // Called once after each simulation step, however many run in a frame.
  step() {
    if (++this.steps < this.interval) return false;
    this.steps = 0;
    this.record();
    return true;
  }

  private record() {
    const [, , , , drive, happy] = this.sim.glance();
    this.samples.push({
      clock: this.sim.clock(),
      trips: drive < 0 ? null : Math.round(drive * 10) / 10,
      queues: this.sim.queued_vehicles(),
      money: this.sim.budget(),
      happiness: happy < 0 ? null : Math.round(100 * happy),
    });
    if (this.samples.length > INTERVALS + 1) this.samples.shift();
  }
}

export type Point = { x: number; y: number };

// All four graphs share the same horizontal scale. Leave a gap wherever
// the town had no reading, and put a steady line halfway up the graph.
export function plot(values: (number | null)[]) {
  const known = values.filter(value => value !== null);
  if (!known.length) return null;
  const low = Math.min(...known);
  const high = Math.max(...known);
  const lines: Point[][] = [];
  values.forEach((value, i) => {
    if (value === null) return;
    if (i === 0 || values[i - 1] === null) lines.push([]);
    const x = values.length === 1 ? 200 : 200 * i / (values.length - 1);
    const y = high === low ? 16 : 32 * (high - value) / (high - low);
    lines.at(-1)!.push({ x, y });
  });
  return { low, high, lines };
}
