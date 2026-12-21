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

/** A straight piece of road: where it starts, how far it goes, and half
 *  its width. */
interface Piece { x: number; y: number; dx: number; dy: number; half: number }

export class Clearing {
  private roads = new Map<number, Piece[]>();
  private plots = new Map<number, number[][]>();
  /** Goes up on every change, so that what stands is checked again only
   *  after a change. */
  revision = 0;

  /** Takes the room that roads need. `roads` is as the simulation lays
   *  them out: for each, the number of points, a speed, the width, then
   *  the points. */
  clearRoads(roads: Float32Array) {
    this.roads.clear();
    this.revision++;
    eachLine(roads, 2, (from, to, at) => {
      const half = roads[at + 2] / 2;
      for (let i = from; i + 3 < to; i += 2) {
        const [x, y, endX, endY] = [roads[i], roads[i + 1], roads[i + 2], roads[i + 3]];
        file(this.roads, { x, y, dx: endX - x, dy: endY - y, half }, [x, endX], [y, endY], half);
      }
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

  /** Whether a point is on a road or a plot, or nearer to one than
   *  `margin` metres. `margin` is at most `REACH`. */
  taken(x: number, y: number, margin: number, plotMargin = margin): boolean {
    const key = blockKey(Math.floor(x / BLOCK), Math.floor(y / BLOCK));
    for (const { x: startX, y: startY, dx, dy, half } of this.roads.get(key) ?? []) {
      if (near(startX, startY, dx, dy, x, y, half + margin)) return true;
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
