// The country round the town: grass, water, mountains and trees.

import type { Graphics } from 'pixi.js';
import { ring } from './architecture';
import { Faces, type Solids, type Vertex } from './solids';
import { waterSurface } from './water';
import { fieldSurface } from './fields';
import { BEACH, FERTILE_ZONE, LAKE, MOUNTAIN, RIVER, hedgerows, shapesIn } from './land';
import type { Clearing } from './clearing';
import { noise, polyline, type Points } from './draw';
import {
  FERTILE,
  HEDGE,
  INK,
  MEADOW,
  mix,
  ROCK,
  ROUGH,
  SAND,
  SHADE,
  TREES,
  SHALLOWS,
  WATER_EDGE,
} from '../theme';

/** How far the shadow of a mountain falls, m. */
const MOUNTAIN_SHADOW = 12;
/** Each level of a mountain above its foot: its size as a share of the
 *  foot, and how far towards the light it sits, as a share of the size. */
const LEVELS = [
  { size: 0.7, lean: 0.05 },
  { size: 0.45, lean: 0.09 },
  { size: 0.23, lean: 0.12 },
];
/** How far the crown of a tree stays from a road or a plot, m. */
const TREE_ROOM = 3;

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
      const x = left + (right - left) * noise(at), y = top + (bottom - top) * noise(at + 1);
      const width = 70 + 130 * noise(at + 2), height = 50 + 90 * noise(at + 3);
      const edge = [];
      for (let i = 0; i < 24; i++) {
        const angle = Math.PI * i / 12;
        const radius = 0.85 + 0.2 * Math.sin(3 * angle + at) + 0.12 * noise(at * 24 + i);
        edge.push(x + width * radius * Math.cos(angle), y + height * radius * Math.sin(angle));
      }
      ground.poly(edge);
    }
    ground.fill({ color, alpha: 0.5 });
  }
}

/** Lakes and rivers, with a beach round them, then the mountains. */
export function drawTerrain(water: Graphics, mountains: Graphics, terrain: Float32Array, peaks?: Solids) {
  const shapes = shapesIn(terrain);
  const lakes = shapes.filter((shape) => shape.kind === LAKE);
  const rivers = shapes.filter((shape) => shape.kind === RIVER);
  const meadows = shapes.filter((shape) => shape.kind === FERTILE_ZONE);

  // Fertile fields lie under the water and its beach, so that rivers cut
  // cleanly through them. The graphics card draws their ground with a soft
  // edge; the canvas fades the edge with a wider, paler coat.
  if (!peaks) {
    for (const meadow of meadows) {
      const [x, y, size] = middleOf(meadow.points);
      water.poly(scaled(meadow.points, x, y, 1 + 4 / size));
    }
    if (meadows.length) water.fill({ color: FERTILE, alpha: 0.35 });
    for (const meadow of meadows) water.poly(meadow.points);
    if (meadows.length) water.fill({ color: FERTILE, alpha: 0.8 });
  }
  drawHedgerows(water, meadows.map(({ points }) => points));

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
  coat(SHALLOWS, 0, 0);

  // Canvas keeps the shallows and the deeper channel without animation.
  if (!peaks) {
    for (const river of rivers) {
      polyline(water, river.points);
      water.stroke({ width: river.width * 0.72, color: WATER_EDGE, alpha: 0.36, cap: 'round', join: 'round' });
    }
    for (const lake of lakes) {
      const [x, y] = middleOf(lake.points);
      water.poly(scaled(lake.points, x, y, 0.72));
    }
    if (lakes.length) water.fill({ color: WATER_EDGE, alpha: 0.23 });
  }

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
    drawPeak(mountains, faces, hill.points, x, y, size);
  }
  peaks?.replace(faces);
  if (peaks) return { water: waterSurface(rivers, lakes), fields: fieldSurface(meadows.map(({ points }) => points)) };
}

/** The hedgerows round the fields, seen from above: round bushes with
 *  gaps between. In the tilted view the solid hedges stand on them, and
 *  roads and buildings drawn over the ground hide those in their way. */
function drawHedgerows(layer: Graphics, fields: number[][]) {
  const plants = hedgerows(fields);
  if (!plants.length) return;
  for (const { x, y } of plants) layer.circle(x + 0.7, y + 0.7, 2.1);
  layer.fill({ color: 0x000000, alpha: SHADE });
  for (const { x, y, seed } of plants) layer.circle(x, y, 1.75 + 0.4 * noise(seed + 3));
  layer.fill({ color: HEDGE });
  for (const { x, y } of plants) layer.circle(x - 0.55, y - 0.55, 0.9);
  layer.fill({ color: TREES[1].light });
}

/** Join the same ridges in both views. The uneven snow line follows the
 *  gullies between the higher spurs. */
function drawPeak(layer: Graphics, faces: Faces, points: number[], x: number, y: number, size: number) {
  function triangle(a: Vertex, b: Vertex, c: Vertex, color: number) {
    layer.poly([a[0], a[1], b[0], b[1], c[0], c[1]]).fill({ color });
    faces.face(color, [a, b, c]);
  }
  const seed = Math.round(x * 31 + y);
  let base: Vertex[] = [];
  for (let i = 0; i < points.length; i += 4) base.push([points[i], points[i + 1], 0]);
  LEVELS.forEach(({ size: share, lean }, level) => {
    const ridge = base.map((_, i): Vertex => {
      const spur = i % 2 === 0;
      const variation = noise(seed + level * 100 + i);
      const scale = share * (0.76 + 0.32 * variation + (spur ? 0.12 : 0));
      const twist = (noise(seed + 500 + i + level * 100) - 0.5) * 0.17;
      const dx = points[4 * i] - x, dy = points[4 * i + 1] - y;
      return [
        x + (dx - dy * twist) * scale - lean * size,
        y + (dy + dx * twist) * scale - lean * size,
        size * (0.18 * (level + 1) + (spur ? 0.045 : -0.025) * variation),
      ];
    });
    base.forEach((a, i) => {
      const j = (i + 1) % base.length, b = base[j];
      const light = (x - a[0] + y - a[1]) / Math.hypot(x - a[0], y - a[1]);
      const shade = 0.17 - light * 0.11 + 0.14 * noise(seed + i);
      const snow = level === LEVELS.length - 1;
      const rock = ROCK[level + 1];
      // Snow reaches farther down some faces than their neighbours.
      const lower = snow && noise(seed + 300 + i) < 0.65 ? ROCK[level] : rock;
      triangle(a, b, ridge[j], mix(lower, INK, shade + 0.06));
      triangle(a, ridge[j], ridge[i], mix(rock, INK, snow ? shade * 0.48 : shade));
    });
    base = ridge;
  });
  const summit: Vertex = [x - size * 0.12, y - size * 0.12, size * 0.65];
  base.forEach((a, i) => {
    const snow = a[0] + a[1] < summit[0] + summit[1] ? 0xfffdf5 : 0xe0e8f7;
    triangle(a, base[(i + 1) % base.length], summit, snow);
  });
}

function drawTree(faces: Faces, at: number, x: number, y: number, r: number) {
  const kind = Math.floor(noise(at) * TREES.length);
  const { crown, light } = TREES[kind];
  const high = r * ((kind === 2 ? 3.4 : 2.3) + noise(at + 1) * 0.6);
  faces.block(ring(x, y, r * 0.14, 0, 4), r, 0x855037);
  if (kind === 2) {
    // The upper boughs overhang the lower tier.
    for (let tier = 0; tier < 2; tier++) {
      const skirt = ring(x, y, r * (tier ? 0.76 : 1), high * (tier ? 0.48 : 0.21), 7);
      const tip: Vertex = [x, y, high * (tier ? 1 : 0.78)];
      skirt.forEach((point, i) => {
        const shade = (point[0] - x + point[1] - y) / r;
        faces.face(mix(tier ? light : crown, INK, 0.23 + shade * 0.13), [point, skirt[(i + 1) % 7], tip]);
      });
    }
  } else {
    const skirt = ring(x, y, r * 0.84, r * 0.76, 8).reverse();
    const upper = ring(x, y, r, high * 0.61, 8).reverse();
    const tip = ring(x - r * 0.16, y - r * 0.16, r * 0.56, high, 8).reverse();
    for (let i = 0; i < upper.length; i++) {
      upper[i][2] += r * (noise(at * 8 + i) - 0.5) * 0.65;
      tip[i][2] -= r * noise(at * 8 + i + 8) * 0.35;
    }
    faces.sides(skirt, upper, crown);
    faces.sides(upper, tip, light);
    faces.face(light, tip);
  }
}

/** The trees, less those that a road or a building has taken the place of. */
export class Trees {
  /** The trees that were standing when they were last drawn. */
  private drawn: number[] | null = null;

  constructor(
    private layer: Graphics,
    /** x, y and the radius of the crown of each tree. */
    private trees: Float32Array,
    private clearing: Clearing,
    private forest?: Solids,
  ) {}

  draw() {
    const { layer, trees } = this;
    const standing: number[] = [];
    for (let at = 0; at < trees.length; at += 3) {
      // A crown stays a few metres back from the kerb and the plot.
      if (!this.clearing.taken(trees[at], trees[at + 1], trees[at + 2] + TREE_ROOM)) standing.push(at);
    }
    // Most changes to the town fell no trees.
    const drawn = this.drawn;
    if (drawn?.length === standing.length && drawn.every((at, index) => at === standing[index])) return;
    this.drawn = standing;
    if (this.forest) {
      const faces = new Faces();
      for (const at of standing) {
        const [x, y, r] = [trees[at], trees[at + 1], trees[at + 2]];
        drawTree(faces, at, x, y, r);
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
          const edge = [];
          const phase = noise(at + 2) * Math.PI;
          for (let i = 0; i < 24; i++) {
            const angle = phase + i * Math.PI / 12;
            const size = r * (i % 3 ? 1 : 0.89);
            edge.push(x + size * Math.cos(angle), y + size * Math.sin(angle));
          }
          layer.poly(edge);
        }
        any = true;
      }
      if (any) layer.fill({ color, alpha });
    };
    coat(0x000000, SHADE, null, 1, 0.45);
    coat(INK, 1, null, 1.12, 0);
    TREES.forEach(({ crown }, kind) => coat(crown, 1, kind, 1, 0));
    TREES.forEach(({ light }, kind) => coat(light, 1, kind, 0.64, -0.2));
    for (const at of standing) {
      const [x, y, r] = [trees[at], trees[at + 1], trees[at + 2]];
      layer.circle(x - r * 0.42, y - r * 0.25, r * 0.18);
      layer.circle(x - r * 0.12, y - r * 0.5, r * 0.11);
    }
    if (standing.length) layer.fill({ color: 0xfffbc1, alpha: 0.42 });
  }
}
