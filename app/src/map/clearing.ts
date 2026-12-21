// The room that roads and buildings take from the country: trees and the
// plants on the ground keep out of it. Roads and buildings change as the
// player builds, so the room is worked out again after each change, and
// what stands outside it comes back by itself.

import { eachLine } from './draw';

/** Side of the squares that roads and plots are filed under, m. */
const BLOCK = 32;
/** The widest margin that anything keeps from a road or a plot, m. */
export const REACH = 8;

// Small whole numbers make quick keys: up to 130 km either way of the middle.
const blockKey = (column: number, row: number) => (column + 4096) * 8192 + row + 4096;

/** The speed given to a sidewalk, which is not a road. */
export const SIDEWALK = -1;

/** A margin that depends on the road: its speed limit in m/s, or
 *  `SIDEWALK`. */
export type Margin = number | ((speed: number) => number);

/** A straight piece of road: where it starts, how far it goes, half its
 *  width, and its speed limit. */
interface Piece { x: number; y: number; dx: number; dy: number; half: number; speed: number }

/** Where roads meet, as an outline, and the highest speed limit there. */
interface Patch { corners: number[]; speed: number }

export class Clearing {
  private roads = new Map<number, Piece[]>();
  private plots = new Map<number, number[][]>();
  private patches = new Map<number, Patch[]>();
  /** Goes up on every change, so that what stands is checked again only
   *  after a change. */
  revision = 0;

  /** Takes the room that roads need. `roads` is as the simulation lays
   *  them out: for each, the number of points, a speed, the width, then
   *  the points. `beside` adds the sidewalks, which run along the kerb
   *  with their slabs `pavement` wide on the right, and the patches where
   *  roads meet, as the simulation lays them out. */
  clearRoads(roads: Float32Array, beside?: { sidewalks: Float32Array; pavement: number; junctions: Float32Array }) {
    this.roads.clear();
    this.patches.clear();
    this.revision++;
    const add = (line: ArrayLike<number>, from: number, to: number, half: number, speed: number) => {
      for (let i = from; i + 3 < to; i += 2) {
        const [x, y, endX, endY] = [line[i], line[i + 1], line[i + 2], line[i + 3]];
        file(this.roads, { x, y, dx: endX - x, dy: endY - y, half, speed }, [x, endX], [y, endY], half);
      }
    };
    eachLine(roads, 2, (from, to, at) => add(roads, from, to, roads[at + 2] / 2, roads[at + 1]));
    if (!beside) return;
    const { sidewalks, pavement, junctions } = beside;
    // Half the slabs' width either side of the kerb covers them: the
    // other half lies on the road.
    eachLine(sidewalks, 0, (from, to) => add(sidewalks, from, to, pavement, SIDEWALK));
    eachLine(junctions, 4, (from, to, at) => {
      const corners = Array.from(junctions.subarray(from, to));
      if (corners.length < 6) return;
      file(this.patches, { corners, speed: junctions[at + 2] },
        corners.filter((_, i) => i % 2 === 0), corners.filter((_, i) => i % 2 === 1), 0);
    });
  }

  /** Takes the room that buildings need: the corners of the ground that
   *  each stands on. */
  clearBuildings(plots: number[][]) {
    this.plots.clear();
    this.revision++;
    for (const plot of plots) {
      file(this.plots, plot, plot.filter((_, i) => i % 2 === 0), plot.filter((_, i) => i % 2 === 1), 0);
    }
  }

  /** Whether a point is on a road, a sidewalk or a plot, or nearer to
   *  one than `margin` metres. The margin from a road may depend on the
   *  road. Margins are at most `REACH`. */
  taken(x: number, y: number, margin: Margin, plotMargin = typeof margin === 'number' ? margin : 0): boolean {
    const key = blockKey(Math.floor(x / BLOCK), Math.floor(y / BLOCK));
    const room = typeof margin === 'number' ? () => margin : margin;
    for (const { x: startX, y: startY, dx, dy, half, speed } of this.roads.get(key) ?? []) {
      if (near(startX, startY, dx, dy, x, y, half + room(speed))) return true;
    }
    for (const { corners, speed } of this.patches.get(key) ?? []) {
      if (onPlot(corners, x, y, room(speed))) return true;
    }
    for (const plot of this.plots.get(key) ?? []) {
      if (onPlot(plot, x, y, plotMargin)) return true;
    }
    return false;
  }
}

/** Files a thing under every block that its box, grown by `half` and
 *  `REACH`, reaches into. */
function file<T>(blocks: Map<number, T[]>, thing: T, xs: number[], ys: number[], half: number) {
  const grow = half + REACH;
  const [left, right] = [Math.floor((Math.min(...xs) - grow) / BLOCK), Math.floor((Math.max(...xs) + grow) / BLOCK)];
  const [top, bottom] = [Math.floor((Math.min(...ys) - grow) / BLOCK), Math.floor((Math.max(...ys) + grow) / BLOCK)];
  for (let column = left; column <= right; column++) {
    for (let row = top; row <= bottom; row++) {
      const key = blockKey(column, row);
      const filed = blocks.get(key);
      if (filed) filed.push(thing);
      else blocks.set(key, [thing]);
    }
  }
}

/** Whether a point is inside an outline, or within `margin` of its edge. */
function onPlot(plot: number[], x: number, y: number, margin: number): boolean {
  let inside = false;
  for (let i = 0, j = plot.length - 2; i < plot.length; j = i, i += 2) {
    const [ax, ay, bx, by] = [plot[i], plot[i + 1], plot[j], plot[j + 1]];
    if ((ay > y) !== (by > y) && x < ax + (bx - ax) * (y - ay) / (by - ay)) inside = !inside;
    if (near(ax, ay, bx - ax, by - ay, x, y, margin)) return true;
  }
  return inside;
}

/** Whether a point is within `reach` of a straight piece from `x`, `y`
 *  going `dx`, `dy`. */
function near(startX: number, startY: number, dx: number, dy: number, x: number, y: number, reach: number) {
  const length = dx * dx + dy * dy;
  const t = length > 0 ? Math.max(0, Math.min(1, ((x - startX) * dx + (y - startY) * dy) / length)) : 0;
  const [awayX, awayY] = [startX + dx * t - x, startY + dy * t - y];
  return awayX * awayX + awayY * awayY <= reach * reach;
}
