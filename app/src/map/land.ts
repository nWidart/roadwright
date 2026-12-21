// What kind of ground lies where: water and its beach, mountains, fertile
// fields and open meadow. The terrain never changes, so this is worked out
// once for each map.

import { noise } from './draw';

/** Kinds of shape the simulation gives for the terrain. */
export const LAKE = 0;
export const MOUNTAIN = 1;
export const RIVER = 2;
export const FERTILE_ZONE = 3;

/** Width of the beach round water, m. */
export const BEACH = 9;
/** Width of the bank beyond the beach where reeds grow, m. */
const BANK = 5;
/** How far a hedgerow plant is from the next, m. */
const HEDGE_STEP = 2.6;

/** What grows on a piece of ground. */
export const BARE = -1;
export const OPEN = 0;
export const FIELD = 1;
export const SHORE = 2;

export interface Shape {
  kind: number;
  /** Width of a river, m. */
  width: number;
  points: number[];
}

export function shapesIn(terrain: Float32Array): Shape[] {
  const shapes: Shape[] = [];
  for (let at = 0; at < terrain.length; ) {
    const [kind, width, count] = [terrain[at], terrain[at + 1], terrain[at + 2]];
    shapes.push({ kind, width, points: Array.from(terrain.subarray(at + 3, at + 3 + 2 * count)) });
    at += 3 + 2 * count;
  }
  return shapes;
}

export interface Box { left: number; top: number; right: number; bottom: number }

export interface Area extends Box { kind: number; points: number[]; half: number }

/** A number from 0 up to 1 that changes smoothly across the ground, in
 *  patches about `size` metres across. */
export function field(x: number, y: number, size: number, seed: number): number {
  const [u, v] = [x / size, y / size];
  const [column, row] = [Math.floor(u), Math.floor(v)];
  const smooth = (t: number) => t * t * (3 - 2 * t);
  const [s, t] = [smooth(u - column), smooth(v - row)];
  const at = (i: number, j: number) => noise(seed + cell(column + i, row + j));
  return (at(0, 0) * (1 - s) + at(1, 0) * s) * (1 - t) + (at(0, 1) * (1 - s) + at(1, 1) * s) * t;
}

/** A seed for a square of a grid. */
export function cell(column: number, row: number): number {
  return Math.imul(column, 73856093) ^ Math.imul(row, 19349663);
}

/** The hedgerows round fields, less the stretches inside another field
 *  that overlaps: x, y and a seed for each plant. */
export function hedgerows(fields: number[][]) {
  return fields.flatMap((points, index) => hedgerow(points)
    .filter(({ x, y }) => !fields.some((other, i) => i !== index && inside(other, x, y))));
}

/** The places of the plants of a hedgerow round a field, with gaps of open
 *  ground in it: x, y and a seed for each. */
function hedgerow(points: number[]): { x: number; y: number; seed: number }[] {
  const plants = [];
  const count = points.length / 2;
  let along = 0;
  for (let i = 0; i < count; i++) {
    const j = (i + 1) % count;
    const [ax, ay] = [points[2 * i], points[2 * i + 1]];
    const [dx, dy] = [points[2 * j] - ax, points[2 * j + 1] - ay];
    const length = Math.hypot(dx, dy);
    for (let step = Math.ceil(along / HEDGE_STEP) * HEDGE_STEP - along; step < length; step += HEDGE_STEP) {
      const [x, y] = [ax + dx * step / length, ay + dy * step / length];
      const seed = cell(Math.round(x * 4), Math.round(y * 4));
      if (field(along + step, 0, 10, 901) < 0.51) continue;
      plants.push({ x: x + (noise(seed) - 0.5) * 0.9, y: y + (noise(seed + 1) - 0.5) * 0.9, seed });
    }
    along += length;
  }
  return plants;
}

/** The terrain of a map, and how far the map reaches. */
export class Land {
  readonly bounds: Box;
  readonly fields: number[][];
  readonly hedges: { x: number; y: number; seed: number }[];
  private areas: Area[];

  /** `trees` are x, y and size of each tree, and show how far the map
   *  reaches. */
  constructor(terrain: Float32Array, trees: Float32Array) {
    const shapes = shapesIn(terrain);
    this.areas = shapes.map(({ kind, width, points }) => {
      const xs = points.filter((_, i) => i % 2 === 0), ys = points.filter((_, i) => i % 2 === 1);
      const reach = kind === RIVER ? width / 2 + BEACH + BANK : kind === LAKE ? BEACH + BANK : 2;
      return {
        kind, points, half: width / 2,
        left: Math.min(...xs) - reach, right: Math.max(...xs) + reach,
        top: Math.min(...ys) - reach, bottom: Math.max(...ys) + reach,
      };
    });
    this.fields = shapes.filter(({ kind }) => kind === FERTILE_ZONE).map(({ points }) => points);
    this.hedges = hedgerows(this.fields);
    const bounds = { left: Infinity, top: Infinity, right: -Infinity, bottom: -Infinity };
    for (let at = 0; at < trees.length; at += 3) {
      bounds.left = Math.min(bounds.left, trees[at]);
      bounds.right = Math.max(bounds.right, trees[at]);
      bounds.top = Math.min(bounds.top, trees[at + 1]);
      bounds.bottom = Math.max(bounds.bottom, trees[at + 1]);
    }
    this.bounds = bounds;
  }

  /** The shapes that reach into a box, so that many points in the box are
   *  quick to look up with `at`. */
  near(box: Box): Area[] {
    return this.areas.filter(area =>
      area.left <= box.right && area.right >= box.left && area.top <= box.bottom && area.bottom >= box.top);
  }

  /** Whether a point is on the map. */
  onMap(x: number, y: number) {
    const { left, top, right, bottom } = this.bounds;
    return x >= left && x <= right && y >= top && y <= bottom;
  }

  /** What grows at a point: nothing in water, on a beach or on a
   *  mountain; reeds on the bank; lush plants in a field; else meadow. */
  at(x: number, y: number, areas = this.areas): number {
    let ground = OPEN;
    for (const area of areas) {
      if (x < area.left || x > area.right || y < area.top || y > area.bottom) continue;
      const { kind, points, half } = area;
      if (kind === RIVER) {
        const away = distance(points, x, y, false) - half;
        if (away <= BEACH) return BARE;
        if (away <= BEACH + BANK) ground = SHORE;
      } else if (kind === LAKE) {
        if (inside(points, x, y)) return BARE;
        const away = distance(points, x, y, true);
        if (away <= BEACH) return BARE;
        if (away <= BEACH + BANK) ground = SHORE;
      } else if (kind === MOUNTAIN) {
        if (inside(points, x, y) || distance(points, x, y, true) < 2) return BARE;
      } else if (ground === OPEN && inside(points, x, y)) {
        ground = FIELD;
      }
    }
    return ground;
  }
}

function inside(points: number[], x: number, y: number): boolean {
  let found = false;
  for (let i = 0, j = points.length - 2; i < points.length; j = i, i += 2) {
    const [ax, ay, bx, by] = [points[i], points[i + 1], points[j], points[j + 1]];
    if ((ay > y) !== (by > y) && x < ax + (bx - ax) * (y - ay) / (by - ay)) found = !found;
  }
  return found;
}

/** How far a point is from a line, or from an outline when `closed`. */
function distance(points: number[], x: number, y: number, closed: boolean): number {
  let best = Infinity;
  const count = points.length / 2;
  for (let i = 0; i < (closed ? count : count - 1); i++) {
    const j = (i + 1) % count;
    const [ax, ay] = [points[2 * i], points[2 * i + 1]];
    const [dx, dy] = [points[2 * j] - ax, points[2 * j + 1] - ay];
    const length = dx * dx + dy * dy;
    const t = length > 0 ? Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / length)) : 0;
    best = Math.min(best, Math.hypot(ax + dx * t - x, ay + dy * t - y));
  }
  return best;
}
