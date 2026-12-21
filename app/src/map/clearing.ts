// The room that roads and buildings take from the country: trees and the
// plants on the ground keep out of it. Roads and buildings change as the
// player builds, so the room is worked out again after each change, and
// what stands outside it comes back by itself. Each change also notes the
// ground it reached, so that trees and plants far from it need no second
// look.

import { Grid, eachLine, inside, keyOf } from './draw';
import type { Box } from './land';

/** Side of the squares that roads and plots are filed under, m. */
const BLOCK = 32;
/** The widest margin that anything keeps from a road or a plot, m. */
export const REACH = 8;

/** The speed given to a sidewalk, which is not a road. */
export const SIDEWALK = -1;

/** A margin that depends on the road: its speed limit in m/s, or
 *  `SIDEWALK`. */
type Margin = number | ((speed: number) => number);

/** Width of the shoulder beside a road, m, by its speed limit in m/s: a
 *  gravel shoulder on fast roads, a thin worn strip beside town streets.
 *  The kerb line covers the first half metre of it. */
export function shoulderWidth(speed: number) {
  const kmh = Math.round(speed * 3.6);
  return kmh >= 100 ? 2.4 : kmh >= 70 ? 1.9 : 1.2;
}
/** Width of the worn strip at the foot of a sidewalk, m. */
export const WALK_SHOULDER = 0.6;

/** A straight piece of road: where it starts, how far it goes, half its
 *  width, and its speed limit. */
interface Piece { x: number; y: number; dx: number; dy: number; half: number; speed: number }

/** Where roads meet, as an outline, and the highest speed limit there. */
interface Patch { corners: number[]; speed: number }

/** The most boxes of changed ground to remember. Past that, an old change
 *  counts as everywhere. */
const LOG = 256;

/** Each thing that takes room, by a number made from its place and size,
 *  with the ground it can reach and how many of it there are. */
type Things = Map<number, { box: Box; count: number }>;

export class Clearing {
  private roads = new Grid<Piece>(BLOCK);
  private plots = new Grid<number[]>(BLOCK);
  private patches = new Grid<Patch>(BLOCK);
  /** Goes up on every change, so that what stands is checked again only
   *  after a change. */
  revision = 0;
  private roadThings: Things = new Map();
  private plotThings: Things = new Map();
  /** The ground each change reached, oldest first. */
  private log: { revision: number; box: Box }[] = [];
  /** The log holds every change made after this revision. */
  private logged = 0;

  /** Takes the room that roads need. `roads` is as the simulation lays
   *  them out: for each, the number of points, a speed, the width, then
   *  the points. `beside` adds the sidewalks, which run along the kerb
   *  with their slabs `pavement` wide on the right, and the patches where
   *  roads meet, as the simulation lays them out. */
  clearRoads(roads: Float32Array, beside?: { sidewalks: Float32Array; pavement: number; junctions: Float32Array }) {
    this.roads.clear();
    this.patches.clear();
    const things: Things = new Map();
    const add = (line: ArrayLike<number>, from: number, to: number, half: number, speed: number) => {
      for (let i = from; i + 3 < to; i += 2) {
        const [x, y, endX, endY] = [line[i], line[i + 1], line[i + 2], line[i + 3]];
        this.roads.add({ x, y, dx: endX - x, dy: endY - y, half, speed }, [x, y, endX, endY], half + REACH);
        note(things, [x, y, endX, endY, half, speed], [x, y, endX, endY], half + REACH);
      }
    };
    eachLine(roads, 2, (from, to, at) => add(roads, from, to, roads[at + 2] / 2, roads[at + 1]));
    if (beside) {
      const { sidewalks, pavement, junctions } = beside;
      // Half the slabs' width either side of the kerb covers them: the
      // other half lies on the road.
      eachLine(sidewalks, 0, (from, to) => add(sidewalks, from, to, pavement, SIDEWALK));
      eachLine(junctions, 4, (from, to, at) => {
        const corners = Array.from(junctions.subarray(from, to));
        if (corners.length < 6) return;
        this.patches.add({ corners, speed: junctions[at + 2] }, corners, REACH);
        note(things, [...corners, junctions[at + 2]], corners, REACH);
      });
    }
    this.record(this.roadThings, things);
    this.roadThings = things;
  }

  /** Takes the room that buildings need: the corners of the ground that
   *  each stands on. */
  clearBuildings(plots: number[][]) {
    this.plots.clear();
    const things: Things = new Map();
    for (const plot of plots) {
      this.plots.add(plot, plot, REACH);
      note(things, plot, plot, REACH);
    }
    this.record(this.plotThings, things);
    this.plotThings = things;
  }

  /** The ground that changed after `revision`, as boxes, or null when
   *  that is too long ago to know. Only what lies in the boxes can stand
   *  or fall since then. */
  changes(revision: number): Box[] | null {
    if (revision < this.logged) return null;
    const boxes: Box[] = [];
    for (let i = this.log.length - 1; i >= 0 && this.log[i].revision > revision; i--) boxes.push(this.log[i].box);
    return boxes;
  }

  /** Counts a change and notes the ground of what came or went. */
  private record(before: Things, after: Things) {
    this.revision++;
    const boxes: Box[] = [];
    for (const [key, { box, count }] of after) if (before.get(key)?.count !== count) boxes.push(box);
    for (const [key, { box }] of before) if (!after.has(key)) boxes.push(box);
    for (const box of boxes) this.log.push({ revision: this.revision, box });
    if (this.log.length > LOG) {
      this.logged = this.log[this.log.length - LOG - 1].revision;
      this.log = this.log.filter(({ revision }) => revision > this.logged);
    }
  }

  /** Whether a point is on a road, a sidewalk or a plot, or nearer to
   *  one than `margin` metres. The margin from a road may depend on the
   *  road. Margins are at most `REACH`. */
  taken(x: number, y: number, margin: Margin, plotMargin = typeof margin === 'number' ? margin : 0): boolean {
    const room = typeof margin === 'number' ? () => margin : margin;
    for (const { x: startX, y: startY, dx, dy, half, speed } of this.roads.at(x, y)) {
      if (near(startX, startY, dx, dy, x, y, half + room(speed))) return true;
    }
    for (const { corners, speed } of this.patches.at(x, y)) {
      if (onPlot(corners, x, y, room(speed))) return true;
    }
    for (const plot of this.plots.at(x, y)) {
      if (onPlot(plot, x, y, plotMargin)) return true;
    }
    return false;
  }
}

/** Counts a thing in `things` by the numbers that make it, with the box
 *  round `points` that it can reach. */
function note(things: Things, numbers: ArrayLike<number>, points: ArrayLike<number>, reach: number) {
  const key = keyOf(numbers);
  const known = things.get(key);
  if (known) known.count++;
  else things.set(key, { box: boxOf(points, reach), count: 1 });
}

/** The box round x, y pairs, `reach` metres wider on every side. */
export function boxOf(points: ArrayLike<number>, reach = 0): Box {
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let i = 0; i < points.length; i += 2) {
    [left, right] = [Math.min(left, points[i]), Math.max(right, points[i])];
    [top, bottom] = [Math.min(top, points[i + 1]), Math.max(bottom, points[i + 1])];
  }
  return { left: left - reach, top: top - reach, right: right + reach, bottom: bottom + reach };
}

/** Whether two boxes overlap. */
export function overlaps(a: Box, b: Box) {
  return a.left <= b.right && a.right >= b.left && a.top <= b.bottom && a.bottom >= b.top;
}

/** Whether a point is inside an outline, or within `margin` of its edge. */
function onPlot(plot: number[], x: number, y: number, margin: number): boolean {
  for (let i = 0, j = plot.length - 2; i < plot.length; j = i, i += 2) {
    if (near(plot[i], plot[i + 1], plot[j] - plot[i], plot[j + 1] - plot[i + 1], x, y, margin)) return true;
  }
  return inside(plot, x, y);
}

/** Whether a point is within `reach` of a straight piece from `x`, `y`
 *  going `dx`, `dy`. */
function near(startX: number, startY: number, dx: number, dy: number, x: number, y: number, reach: number) {
  const length = dx * dx + dy * dy;
  const t = length > 0 ? Math.max(0, Math.min(1, ((x - startX) * dx + (y - startY) * dy) / length)) : 0;
  const [awayX, awayY] = [startX + dx * t - x, startY + dy * t - y];
  return awayX * awayX + awayY * awayY <= reach * reach;
}
