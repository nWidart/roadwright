// The country round the town: grass, water, mountains and trees.

import type { Graphics } from 'pixi.js';
import { ring } from './architecture';
import { Faces, type Solids, type Vertex } from './solids';
import { dashes, eachLine, noise, polyline, walk, type Points } from './draw';
import {
  FERTILE,
  FERTILE_EDGE,
  INK,
  MEADOW,
  RIPPLE,
  ROCK,
  ROUGH,
  SAND,
  SHADE,
  TREES,
  WATER,
  WATER_EDGE,
} from '../theme';

/** Kinds of shape the simulation gives for the terrain. */
const LAKE = 0;
const MOUNTAIN = 1;
const RIVER = 2;
const FERTILE_ZONE = 3;

/** Width of the beach round water, m. */
const BEACH = 9;
/** How far the shadow of a mountain falls, m. */
const MOUNTAIN_SHADOW = 12;
/** Each level of a mountain above its foot: its size as a share of the
 *  foot, and how far towards the light it sits, as a share of the size. */
const LEVELS = [
  { size: 0.7, lean: 0.05 },
  { size: 0.42, lean: 0.09 },
  { size: 0.19, lean: 0.12 },
];
/** Side of the squares that the room taken by roads and buildings is kept
 *  in, m, and how many squares round each place are taken. */
const CLEARING = 4;
const CLEARED = 2;
/** Group tree squares so road edits can skip open ground. */
const BLOCK = 16;
const blockKey = (column: number, row: number) => column * 32768 + row;

interface Shape {
  kind: number;
  /** Width of a river, m. */
  width: number;
  points: number[];
}

function shapesIn(terrain: Float32Array): Shape[] {
  const shapes: Shape[] = [];
  for (let at = 0; at < terrain.length; ) {
    const [kind, width, count] = [terrain[at], terrain[at + 1], terrain[at + 2]];
    shapes.push({ kind, width, points: Array.from(terrain.subarray(at + 3, at + 3 + 2 * count)) });
    at += 3 + 2 * count;
  }
  return shapes;
}

/** The middle of an outline, and its size: how far its points are from the
 *  middle on average. */
function middleOf(points: Points): [number, number, number] {
  let [x, y, size] = [0, 0, 0];
  const count = points.length / 2;
  for (let at = 0; at < points.length; at += 2) {
    x += points[at] / count;
    y += points[at + 1] / count;
  }
  for (let at = 0; at < points.length; at += 2) {
    size += Math.hypot(points[at] - x, points[at + 1] - y) / count;
  }
  return [x, y, size];
}

/** An outline made `size` times as big about a point, then moved. */
function scaled(points: Points, x: number, y: number, size: number, moveX = 0, moveY = 0): number[] {
  const result: number[] = [];
  for (let at = 0; at < points.length; at += 2) {
    result.push(x + (points[at] - x) * size + moveX, y + (points[at + 1] - y) * size + moveY);
  }
  return result;
}

/** Lighter and darker patches, so that the grass is not one flat colour,
 *  over the country that `trees` (x, y and size of each) stand in. */
export function drawGround(ground: Graphics, trees: Float32Array) {
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let at = 0; at < trees.length; at += 3) {
    [left, right] = [Math.min(left, trees[at]), Math.max(right, trees[at])];
    [top, bottom] = [Math.min(top, trees[at + 1]), Math.max(bottom, trees[at + 1])];
  }
  if (left > right) return;
  // As many patches as 34 of each colour in a square 2800 m across.
  const patches = Math.round((34 * (right - left) * (bottom - top)) / 2800 ** 2);
  for (const [color, seed] of [
    [MEADOW, 0],
    [ROUGH, 500],
  ]) {
    for (let patch = 0; patch < patches; patch++) {
      const at = seed + 4 * patch;
      ground.ellipse(
        left + (right - left) * noise(at),
        top + (bottom - top) * noise(at + 1),
        70 + 130 * noise(at + 2),
        50 + 90 * noise(at + 3),
      );
    }
    ground.fill({ color, alpha: 0.5 });
  }

  // Small clumps of long grass. Keep them faint under the fertile soil.
  for (let i = 0; i < patches * 3; i++) {
    const x = left + (right - left) * noise(3000 + 2 * i);
    const y = top + (bottom - top) * noise(3001 + 2 * i);
    ground.poly([x - 3, y - 2, x, y, x + 1, y - 4, x + 2, y, x + 5, y - 1, x + 2, y + 2, x - 1, y + 2]);
  }
  if (patches) ground.fill({ color: FERTILE_EDGE, alpha: 0.27 });
}

/** Lakes and rivers, with a beach round them, then the mountains. */
export function drawTerrain(water: Graphics, mountains: Graphics, terrain: Float32Array, peaks?: Solids) {
  const shapes = shapesIn(terrain);
  const lakes = shapes.filter((shape) => shape.kind === LAKE);
  const rivers = shapes.filter((shape) => shape.kind === RIVER);
  const meadows = shapes.filter((shape) => shape.kind === FERTILE_ZONE);

  // Vivid green fertile ground patches (drawn beneath water/beaches so rivers
  // cut cleanly through farmland).
  for (const meadow of meadows) {
    water.poly(meadow.points);
    water.fill({ color: FERTILE, alpha: 0.72 }).stroke({ width: 2.2, color: FERTILE_EDGE, alpha: 0.55, join: 'round' });
    // Furrows stop at the edge, even where the field curves back on itself.
    const { points } = meadow;
    const heights = points.filter((_, i) => i % 2);
    const bottom = Math.max(...heights);
    for (let y = Math.min(...heights) + 5; y < bottom; y += 10) {
      const cuts: number[] = [];
      for (let i = 0, j = points.length - 2; i < points.length; j = i, i += 2) {
        const a = points[i + 1], b = points[j + 1];
        if ((a > y) !== (b > y)) cuts.push(points[i] + (points[j] - points[i]) * (y - a) / (b - a));
      }
      cuts.sort((a, b) => a - b);
      for (let i = 1; i < cuts.length; i += 2) water.moveTo(cuts[i - 1], y).lineTo(cuts[i], y);
    }
    water.stroke({ color: FERTILE_EDGE, width: 2, alpha: 0.48 });
  }

  // Three coats, each over all the water at once, so that a river runs into
  // a lake with no line between them: beach, bank, water.
  const coat = (color: number, lakeEdge: number, riverExtra: number) => {
    for (const lake of lakes) water.poly(lake.points);
    if (lakes.length > 0) {
      water.fill({ color });
      if (lakeEdge > 0) water.stroke({ width: lakeEdge, color, join: 'round' });
    }
    for (const river of rivers) {
      polyline(water, river.points);
      water.stroke({ width: river.width + riverExtra, color, cap: 'round', join: 'round' });
    }
  };
  coat(SAND, 2 * BEACH, 2 * BEACH);
  coat(WATER_EDGE, 2.4, 2.4);
  coat(WATER, 0, 0);

  // Deeper blue offshore. Leave the bank and river mouths clear.
  for (const lake of lakes) {
    const [x, y] = middleOf(lake.points);
    water.poly(scaled(lake.points, x, y, 0.72));
  }
  if (lakes.length) water.fill({ color: WATER_EDGE, alpha: 0.23 });

  // Ripples: rings inside each lake, and a broken line down each river.
  for (const lake of lakes) {
    const [x, y] = middleOf(lake.points);
    for (const size of [0.8, 0.52]) {
      const ring = scaled(lake.points, x, y, size);
      dashes(water, [...ring, ring[0], ring[1]], 14, 22);
    }
  }
  for (const river of rivers) dashes(water, river.points, 7, 19);
  water.stroke({ width: 1.1, color: RIPPLE, alpha: 0.45, cap: 'round' });

  const faces = new Faces();
  const hills = shapes.filter((shape) => shape.kind === MOUNTAIN);
  for (const hill of hills) {
    mountains.poly(scaled(hill.points, 0, 0, 1, MOUNTAIN_SHADOW, MOUNTAIN_SHADOW));
  }
  mountains.fill({ color: 0x000000, alpha: SHADE });
  for (const hill of hills) {
    const [x, y, size] = middleOf(hill.points);
    mountains.poly(hill.points);
    mountains.fill({ color: ROCK[0] }).stroke({ width: 1.4, color: INK, join: 'round' });
    let previous: Vertex[] = [];
    for (let i = 0; i < hill.points.length; i += 8) previous.push([hill.points[i], hill.points[i + 1], 0]);
    LEVELS.forEach(({ size: share, lean }, level) => {
      // Break the smooth outline into uneven, angular rock faces. Keep the
      // foot exactly where the simulation puts it.
      const ridge: number[] = [];
      const stride = 8;
      for (let i = 0; i < hill.points.length; i += stride) {
        const scale = share * (0.85 + 0.3 * noise(x + y + i + level));
        ridge.push(
          x + (hill.points[i] - x) * scale - lean * size,
          y + (hill.points[i + 1] - y) * scale - lean * size,
        );
      }
      const next: Vertex[] = [];
      for (let i = 0; i < ridge.length; i += 2) {
        next.push([ridge[i], ridge[i + 1], size * (level + 1) * 0.19]);
      }
      faces.sides(previous, next, ROCK[level + 1]);
      previous = next;
      mountains.poly(ridge).fill({ color: ROCK[level + 1] });
      // The southeast side of each ledge is in shadow.
      if (level < LEVELS.length - 1) {
        const shift = -size * 0.035 * share;
        mountains.poly(scaled(ridge, x, y, 0.91, shift, shift));
        mountains.fill({ color: 0xffffff, alpha: 0.12 });
      }
    });
    faces.face(0xfffdf5, previous);
  }
  peaks?.replace(faces);
}

/** The trees, less those that a road or a building has taken the place of. */
export class Trees {
  private blocks = new Map<number, { column: number; row: number; square: number }[]>();
  private byRoads = new Set<number>();
  private byBuildings = new Set<number>();
  /** The trees that were standing when they were last drawn. */
  private drawn: number[] | null = null;

  constructor(
    private layer: Graphics,
    /** x, y and the radius of the crown of each tree. */
    private trees: Float32Array,
    private forest?: Solids,
  ) {
    for (let at = 0; at < trees.length; at += 3) {
      const column = Math.floor(trees[at] / CLEARING), row = Math.floor(trees[at + 1] / CLEARING);
      const key = blockKey(Math.floor(column / BLOCK), Math.floor(row / BLOCK));
      const block = this.blocks.get(key) ?? [];
      block.push({ column, row, square: squareAt(trees[at], trees[at + 1]) });
      this.blocks.set(key, block);
    }
  }

  /** Takes the room that roads need. `roads` is as the simulation lays
   *  them out: for each, the number of points, a speed, the width, then
   *  the points. */
  clearRoads(roads: Float32Array) {
    this.byRoads.clear();
    eachLine(roads, 2, (from, to, at) => {
      // Out to beyond the kerb of the road.
      const squares = Math.max(CLEARED, Math.ceil(roads[at + 2] / 2 / CLEARING) + 1);
      walk(roads, 0, CLEARING, (x, y) => {
        const column = Math.floor(x / CLEARING), row = Math.floor(y / CLEARING);
        for (let i = Math.floor((column - squares) / BLOCK); i <= Math.floor((column + squares) / BLOCK); i++) {
          for (let j = Math.floor((row - squares) / BLOCK); j <= Math.floor((row + squares) / BLOCK); j++) {
            const block = this.blocks.get(blockKey(i, j));
            if (!block) continue;
            for (const tree of block) {
              if (Math.abs(tree.column - column) <= squares && Math.abs(tree.row - row) <= squares)
                this.byRoads.add(tree.square);
            }
          }
        }
      }, from, to);
    });
  }

  /** Takes the room that buildings need: the corners of the ground that
   *  each stands on, four to a building. */
  clearBuildings(plots: number[][]) {
    this.byBuildings.clear();
    for (const [x1, y1, x2, y2, x3, y3] of plots) {
      // Places all over the plot, no further apart than a square is wide.
      const [across, down] = [Math.hypot(x2 - x1, y2 - y1), Math.hypot(x3 - x2, y3 - y2)];
      const [columns, rows] = [Math.ceil(across / CLEARING), Math.ceil(down / CLEARING)];
      for (let column = 0; column <= columns; column++) {
        for (let row = 0; row <= rows; row++) {
          const [alongX, alongY] = [((x2 - x1) * column) / columns, ((y2 - y1) * column) / columns];
          const [backX, backY] = [((x3 - x2) * row) / rows, ((y3 - y2) * row) / rows];
          clear(this.byBuildings, x1 + alongX + backX, y1 + alongY + backY, 1);
        }
      }
    }
  }

  draw() {
    const { layer, trees } = this;
    const standing: number[] = [];
    for (let at = 0; at < trees.length; at += 3) {
      const square = squareAt(trees[at], trees[at + 1]);
      if (!this.byRoads.has(square) && !this.byBuildings.has(square)) standing.push(at);
    }
    // Most changes to the town fell no trees.
    const drawn = this.drawn;
    if (drawn?.length === standing.length && drawn.every((at, index) => at === standing[index])) return;
    this.drawn = standing;
    if (this.forest) {
      const faces = new Faces();
      for (const at of standing) {
        const [x, y, r] = [trees[at], trees[at + 1], trees[at + 2]];
        const kind = Math.floor(noise(at) * TREES.length);
        const { crown, light } = TREES[kind];
        const high = r * (kind === 2 ? 3.6 : 2.6);
        faces.block(ring(x, y, r * 0.14, 0, 4), r, 0x855037);
        const skirt = ring(x, y, r, r * 0.8, 6);
        const upper = ring(x, y, r * (kind === 2 ? 0.55 : 0.92), high * 0.63, 6);
        const tip = ring(x, y, r * (kind === 2 ? 0.04 : 0.48), high, 6);
        faces.sides(skirt, upper, crown);
        faces.sides(upper, tip, light);
        faces.face(light, tip);
      }
      this.forest.replace(faces);
    }
    layer.clear();
    // One coat at a time over every tree: shadow, outline, crown, highlight.
    const coat = (
      color: number,
      alpha: number,
      only: number | null,
      size: number,
      moveBy: number,
    ) => {
      let any = false;
      for (const at of standing) {
        const kind = Math.floor(noise(at) * TREES.length);
        if (only !== null && kind !== only) continue;
        const radius = trees[at + 2];
        const x = trees[at] + moveBy * radius;
        const y = trees[at + 1] + moveBy * radius;
        const r = size * radius;
        if (kind === 2) {
          // Six points seen from above, within the same clearing as a round tree.
          const a = 0.86 * r, b = 0.5 * r, c = 0.32 * r, d = 0.64 * r;
          layer.poly([
            x, y - r, x + c, y - b, x + a, y - b, x + d, y, x + a, y + b, x + c, y + b,
            x, y + r, x - c, y + b, x - a, y + b, x - d, y, x - a, y - b, x - c, y - b,
          ]);
        } else {
          layer.circle(x, y, r);
        }
        any = true;
      }
      if (any) layer.fill({ color, alpha });
    };
    coat(0x000000, SHADE, null, 1, 0.45);
    coat(INK, 1, null, 1.12, 0);
    TREES.forEach(({ crown }, kind) => coat(crown, 1, kind, 1, 0));
    TREES.forEach(({ light }, kind) => coat(light, 1, kind, 0.55, -0.26));
  }
}

function squareAt(x: number, y: number): number {
  // Squares are numbered so that those of a map a hundred kilometres across
  // all differ.
  return (Math.floor(x / CLEARING) + 16384) * 32768 + Math.floor(y / CLEARING) + 16384;
}

function clear(taken: Set<number>, x: number, y: number, squares = CLEARED) {
  for (let column = -squares; column <= squares; column++) {
    for (let row = -squares; row <= squares; row++) {
      taken.add(squareAt(x + column * CLEARING, y + row * CLEARING));
    }
  }
}
