// Plants and stones that stand up from the ground in the tilted view:
// grass tufts, tall grass, bushes, wild flowers, rocks, reeds by the water
// and hedgerows round the fields. They grow in clumps with open ground
// between, from noise seeded by their place, so the same ground always
// grows the same plants. Only the ground near the camera is built, in
// square chunks, and only when the camera is close enough to see it.

import { Container, Point, type Rectangle } from 'pixi.js';
import { ring } from './architecture';
import { SIDEWALK, type Clearing } from './clearing';
import { shoulderWidth } from './roadside';
import { noise } from './draw';
import { BARE, FIELD, Land, SHORE, cell, field } from './land';
import { Faces, Solids, type Vertex } from './solids';
import { GRASS, HEDGE, INK, ROCK, TREES, mix } from '../theme';

export { Land } from './land';

/** Side of a chunk of cover, m. */
export const CHUNK = 128;
/** Plants grow at most one to a square this wide, m. */
const SPOT = 2;
/** Room beyond the kerb, m, for the sidewalk, its verge and the spread
 *  of the plant. Bushes, tall grass, rocks and flowers keep it. */
const VERGE = 7;
/** Grass tufts grow closer: just past the shoulder of a road, or the
 *  foot of a sidewalk. */
const tuftRoom = (speed: number) => speed === SIDEWALK ? 1.5 : Math.max(1.6, shoulderWidth(speed) + 0.5);
/** How deep the strip of thicker, lower grass along a road is, m. */
const VERGE_GRASS = 1.6;
/** Zoom, in pixels a metre, from which the larger plants show, and from
 *  which the small ones join them. */
const SHOW_FROM = 2.4;
const CLOSE_FROM = 4.5;
/** Most time to spend building chunks in one frame, ms. */
const BUDGET = 6;
/** Most chunks to keep built, shown or not: a screen full at the zoom
 *  where the cover first shows, and a few more. */
const KEEP = 30;

export const KINDS = { tuft: 0, tall: 1, flowers: 2, bush: 3, rock: 4, reeds: 5, hedge: 6 };

/** Small plants that only show close up. */
const SMALL = new Set([KINDS.tuft, KINDS.flowers]);

export interface Prop {
  kind: number;
  x: number;
  y: number;
  /** 0 to 1: from the smallest of its kind to the largest. */
  size: number;
  seed: number;
  /** Lush plants of a fertile field. */
  lush: boolean;
  /** An extra tuft that grows only in the unmown strip along a road. */
  verge?: boolean;
  /** A tuft kept low beside a road, so that it never hides the kerb. */
  low?: boolean;
}

/** Grass in open meadow and in fertile fields: a colour at the foot of a
 *  blade and one at its tip. */
const BLADES = [[0x91bd65, 0xb4db84], [0x87b761, 0xacd67c], [0x96c16a, 0xc0df8e]];
const LUSH = [[0x69a653, 0x96c971], [0x73ac56, 0xa0cf78], [0x65a155, 0x8bc46c]];
const REEDS = [0x6f9a43, 0xa9c868];
const CATTAIL = 0x9a7150;
/** Soft colours, so that flowers never draw the eye from the town. */
const FLOWERS = [0xf3edcd, 0xf1db94, 0xe9bec1, 0xd6c6e4];
/** Bushes a little paler than trees. */
export const SHRUBS = TREES.slice(0, 2).map(({ crown, light }) => ({ crown: mix(crown, GRASS, 0.45), light: mix(light, GRASS, 0.45) }));

const smoothstep = (from: number, to: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - from) / (to - from)));
  return t * t * (3 - 2 * t);
};

/** The plants and stones of one chunk, before roads and buildings clear
 *  any. With `verges`, also the extra tufts that grow only along a road. */
export function coverIn(land: Land, column: number, row: number, verges = false): Prop[] {
  const [left, top] = [column * CHUNK, row * CHUNK];
  const box = { left, top, right: left + CHUNK, bottom: top + CHUNK };
  const { bounds } = land;
  if (box.right < bounds.left || box.left > bounds.right || box.bottom < bounds.top || box.top > bounds.bottom) return [];
  const areas = land.near(box);
  const props: Prop[] = [];
  const spots = CHUNK / SPOT;
  for (let i = 0; i < spots; i++) {
    for (let j = 0; j < spots; j++) {
      const [u, v] = [column * spots + i, row * spots + j];
      const seed = cell(u, v);
      const x = (u + noise(seed)) * SPOT, y = (v + noise(seed + 1)) * SPOT;
      if (!land.onMap(x, y)) continue;
      const ground = land.at(x, y, areas);
      if (ground === BARE) continue;
      const roll = noise(seed + 2), size = noise(seed + 3), pick = noise(seed + 4);
      const lush = ground === FIELD;
      const add = (kind: number) => {
        if (kind === KINDS.tall && noise(seed + 5) < 1 / 3) return;
        props.push({ kind, x, y, size, seed, lush });
      };
      if (ground === SHORE && field(x, y, 15, 301) > 0.4 && roll < 0.6) {
        add(KINDS.reeds);
        continue;
      }
      // Clumps of plants, larger in the field, with open ground between.
      const clump = 0.65 * field(x, y, 27, 101) + 0.35 * field(x, y, 9, 102);
      const thick = lush ? 0.1 + 0.42 * smoothstep(0.32, 0.6, clump) : 0.6 * smoothstep(0.48, 0.7, clump);
      if (roll >= thick) {
        // A few stones lie about in some parts of the meadow.
        if (!lush && roll > 1 - 0.006 * smoothstep(0.62, 0.85, field(x, y, 70, 103))) add(KINDS.rock);
        // Grass grows thicker where a road passes and no one mows it.
        else if (verges && noise(seed + 6) < 0.5) props.push({ kind: KINDS.tuft, x, y, size, seed, lush, verge: true });
        continue;
      }
      // Each patch of meadow has its own mix of plants.
      const patch = field(x, y, 44, 104);
      // Flowers bloom in drifts across the field, among tall grass.
      if (lush) add(pick < 0.97 - 0.26 * smoothstep(0.5, 0.7, patch) ? (pick < 0.6 ? KINDS.tall : KINDS.tuft) : pick < 0.98 ? KINDS.flowers : KINDS.bush);
      else if (pick < 0.5) add(KINDS.tuft);
      else if (patch < 0.42) add(KINDS.tall);
      else if (patch < 0.58) add(pick < 0.8 ? KINDS.flowers : KINDS.tuft);
      else add(pick < 0.86 ? KINDS.tuft : KINDS.bush);
    }
  }
  for (const { x, y, seed } of land.hedges) {
    if (x < left || x >= box.right || y < top || y >= box.bottom) continue;
    if (!land.onMap(x, y) || land.at(x, y, areas) === BARE) continue;
    props.push({ kind: KINDS.hedge, x, y, size: noise(seed + 3), seed, lush: true });
  }
  return props;
}

/** The plants that roads and buildings leave standing. Tufts grow up to
 *  the shoulder, low and a little thicker there; larger plants keep a
 *  wider margin. */
export function standing(props: Prop[], clearing: Clearing): Prop[] {
  const left: Prop[] = [];
  const strip = (speed: number) => tuftRoom(speed) + VERGE_GRASS;
  for (const prop of props) {
    const { x, y, kind, verge } = prop;
    if (kind !== KINDS.tuft) {
      if (!clearing.taken(x, y, VERGE, kind === KINDS.hedge ? 4.5 : 3.5)) left.push(prop);
      continue;
    }
    if (clearing.taken(x, y, tuftRoom, 3.5)) continue;
    const beside = clearing.taken(x, y, strip, 0);
    if (beside) left.push({ ...prop, low: true });
    else if (!verge) left.push(prop);
  }
  return left;
}

/** A face with its own colour at each corner. */
function shaded(faces: Faces, points: Vertex[], colours: number[]) {
  const first = faces.vertices.length / 3;
  points.forEach((point, i) => {
    const colour = colours[i];
    faces.vertices.push(...point);
    faces.paint.push((colour >> 16) / 255, ((colour >> 8) & 255) / 255, (colour & 255) / 255);
    faces.windows.push(0, 0, 0);
    faces.light.push(0, 0, 0);
    if (i >= 2) faces.indices.push(first, first + i - 1, first + i);
  });
}

/** One blade of grass, leaning towards `angle`, darker on the side away
 *  from the light in the north west. */
function blade(faces: Faces, x: number, y: number, angle: number, height: number, width: number, lean: number,
  [foot, tip]: number[]) {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  const shade = 0.055 + 0.055 * (c + s) / Math.SQRT2;
  shaded(faces, [
    [x - s * width / 2, y + c * width / 2, 0],
    [x + s * width / 2, y - c * width / 2, 0],
    [x + c * lean * height, y + s * lean * height, height],
  ], [mix(foot, INK, shade + 0.025), mix(foot, INK, shade + 0.025), mix(tip, INK, shade * 0.5)]);
}

/** A clump of blades round a point. */
function clump(faces: Faces, { x, y, seed }: Prop, count: number, spread: number, height: number,
  width: number, lean: number, colours: number[][]) {
  for (let i = 0; i < count; i++) {
    const k = seed * 16 + i * 7;
    const angle = (i / count + 0.3 * noise(k)) * Math.PI * 2;
    const reach = spread * Math.sqrt(noise(k + 1));
    blade(faces, x + Math.cos(angle) * reach, y + Math.sin(angle) * reach, angle + 0.6 * (noise(k + 2) - 0.5),
      height * (0.7 + 0.45 * noise(k + 3)), width, lean, colours[Math.floor(noise(k + 4) * colours.length)]);
  }
}

/** A rounded shrub: a low ring, a wide middle and a smaller top towards
 *  the light. */
export function shrub(faces: Faces, x: number, y: number, r: number, high: number, seed: number, crown: number, light: number) {
  const foot = ring(x, y, r * 0.72, 0, 6).reverse();
  const middle = ring(x, y, r, high * 0.48, 6).reverse();
  const top = ring(x - r * 0.12, y - r * 0.12, r * 0.55, high, 6).reverse();
  for (let i = 0; i < 6; i++) {
    middle[i][2] += r * (noise(seed + i) - 0.5) * 0.4;
    top[i][2] -= r * noise(seed + i + 6) * 0.25;
  }
  faces.sides(foot, middle, crown);
  faces.sides(middle, top, light);
  faces.face(light, top);
}

function grow(faces: Faces, prop: Prop) {
  const { kind, x, y, size, seed, lush } = prop;
  const blades = lush ? LUSH : BLADES;
  switch (kind) {
    case KINDS.tuft:
      return clump(faces, prop, 4 + Math.floor(size * 2), 0.3, prop.low ? 0.32 + 0.06 * size : 0.85 + 0.4 * size, 0.4, 0.35, blades);
    case KINDS.tall:
      return clump(faces, prop, 5 + Math.floor(size * 3), 0.5, (lush ? 1.55 : 1.3) + 0.65 * size, 0.85, 0.32, blades);
    case KINDS.reeds: {
      clump(faces, prop, 6, 0.5, 2 + 0.7 * size, 0.24, 0.12, [REEDS]);
      for (let i = 0; i < 2; i++) {
        const angle = noise(seed + 9 + i) * Math.PI * 2;
        const [cx, cy] = [x + Math.cos(angle) * 0.35, y + Math.sin(angle) * 0.35];
        const base = 1.6 + 0.6 * size + 0.3 * i;
        faces.block(ring(cx, cy, 0.15, base, 4), 0.55, CATTAIL);
        faces.face(REEDS[0], [[cx - 0.04, cy, 0], [cx + 0.04, cy, 0], [cx, cy, base]]);
      }
      return;
    }
    case KINDS.flowers: {
      const colour = FLOWERS[Math.floor(field(x, y, 23, 105) * 4 * 0.999) % FLOWERS.length];
      clump(faces, prop, 3, 0.3, 0.7, 0.3, 0.3, blades);
      for (let i = 0; i < 3 + Math.floor(size * 2); i++) {
        const k = seed * 16 + i * 5 + 3;
        const angle = noise(k) * Math.PI * 2, reach = 0.55 * Math.sqrt(noise(k + 1));
        const [fx, fy, high] = [x + Math.cos(angle) * reach, y + Math.sin(angle) * reach, 0.75 + 0.45 * noise(k + 2)];
        blade(faces, fx, fy, angle, high, 0.16, 0.05, blades[0]);
        // Four petals round a raised middle, darker away from the light.
        const centre: Vertex = [fx, fy, high + 0.08];
        const turn = noise(k + 3) * Math.PI;
        for (let n = 0; n < 4; n++) {
          const [a, b] = [turn + (n - 0.33) * Math.PI * 0.5, turn + (n + 0.33) * Math.PI * 0.5];
          const shade = 0.06 + 0.1 * (Math.cos(a) + Math.sin(a)) / Math.SQRT2;
          faces.face(mix(colour, INK, shade), [centre,
            [fx + 0.36 * Math.cos(a), fy + 0.36 * Math.sin(a), high - 0.04],
            [fx + 0.36 * Math.cos(b), fy + 0.36 * Math.sin(b), high - 0.04]]);
        }
      }
      return;
    }
    case KINDS.bush: {
      const { crown, light } = SHRUBS[seed & 1];
      const r = (lush ? 1 : 0.85) + 0.6 * size;
      return shrub(faces, x, y, r, r * 1.15, seed, crown, light);
    }
    case KINDS.hedge: {
      const r = 1.2 + 0.55 * size;
      return shrub(faces, x, y, r, 1 + 0.65 * size, seed, mix(HEDGE, GRASS, 0.45), mix(TREES[1].light, GRASS, 0.35));
    }
    case KINDS.rock: {
      const r = 0.7 + 0.9 * size;
      const foot = ring(x, y, r, 0, 5).reverse();
      const top = ring(x - r * 0.15, y - r * 0.1, r * 0.58, r * (0.55 + 0.3 * noise(seed + 7)), 5).reverse();
      foot.forEach((point, i) => {
        const scale = 0.8 + 0.4 * noise(seed + 10 + i);
        point[0] = x + (point[0] - x) * scale;
        point[1] = y + (point[1] - y) * scale;
      });
      faces.sides(foot, top, mix(ROCK[1], 0xc8c2a8, 0.4));
      faces.face(mix(ROCK[2], 0xe0dbc4, 0.4), top);
      return;
    }
  }
}

/** The solid shapes of the plants. With `close`, the small tufts and
 *  flowers too, which are too small to see from further off. */
export function coverFaces(props: Prop[], close: boolean): Faces {
  const faces = new Faces();
  for (const prop of props) {
    const small = SMALL.has(prop.kind);
    if (small && !close) continue;
    const start = faces.windows.length;
    grow(faces, prop);
    // Plants have no windows. Use that space for the centre and the zoom
    // where they start to grow. A negative zoom skips the cast shadow.
    const from = small ? -CLOSE_FROM : prop.kind === KINDS.tall ? -SHOW_FROM : SHOW_FROM;
    for (let i = start; i < faces.windows.length; i += 3) {
      faces.windows[i] = prop.x;
      faces.windows[i + 1] = prop.y;
      faces.windows[i + 2] = from;
    }
  }
  return faces;
}

interface Chunk {
  solids: Solids;
  /** Plants before and after the clearing. */
  props: Prop[];
  standing: Prop[];
  revision: number;
  close: boolean;
  /** When it was last wanted on screen. */
  seen: number;
}

/** The plants near the camera, as a layer of the map. */
export class Cover extends Container {
  private chunks = new Map<number, Chunk>();
  private frame = 0;

  constructor(private land: Land, private clearing: Clearing) {
    super();
    this.eventMode = 'none';
  }

  /** Builds and shows the chunks of ground that `screen` shows, or hides
   *  them all when the view is flat or too far off. */
  show(tilted: boolean, zoom: number, screen: Rectangle) {
    this.visible = tilted && zoom >= SHOW_FROM;
    if (!this.visible) return;
    this.frame++;
    const close = zoom >= CLOSE_FROM;
    // The ground under the corners of the screen, with room for tall plants.
    const corners = [[screen.left, screen.top], [screen.right, screen.top], [screen.left, screen.bottom],
      [screen.right, screen.bottom]].map(([x, y]) => this.toLocal(new Point(x, y)));
    const [xs, ys] = [corners.map(({ x }) => x), corners.map(({ y }) => y)];
    const [left, right] = [Math.floor((Math.min(...xs) - 4) / CHUNK), Math.floor((Math.max(...xs) + 4) / CHUNK)];
    const [top, bottom] = [Math.floor((Math.min(...ys) - 4) / CHUNK), Math.floor((Math.max(...ys) + 4) / CHUNK)];
    const [middleX, middleY] = [(left + right) / 2, (top + bottom) / 2];
    // A turned view shows a diamond of ground: leave out the chunks in the
    // corners of the box round it, which are off screen.
    const onScreen = (column: number, row: number) => {
      const corners = [[0, 0], [1, 0], [0, 1], [1, 1]].map(([i, j]) =>
        this.toGlobal(new Point((column + i) * CHUNK, (row + j) * CHUNK)));
      const [xs, ys] = [corners.map(({ x }) => x), corners.map(({ y }) => y)];
      return Math.max(...xs) >= screen.left - 32 && Math.min(...xs) <= screen.right + 32 &&
        Math.max(...ys) >= screen.top - 32 && Math.min(...ys) <= screen.bottom + 32;
    };
    const wanted: [column: number, row: number][] = [];
    for (let column = left; column <= right; column++) {
      for (let row = top; row <= bottom; row++) if (onScreen(column, row)) wanted.push([column, row]);
    }
    // Build the middle of the screen first.
    wanted.sort(([a, b], [c, d]) => Math.hypot(a - middleX, b - middleY) - Math.hypot(c - middleX, d - middleY));
    for (const chunk of this.chunks.values()) chunk.solids.visible = false;
    const start = performance.now();
    for (const [column, row] of wanted.slice(0, KEEP)) {
      const key = (column + 32768) * 65536 + row + 32768;
      let chunk = this.chunks.get(key);
      const fresh = chunk && chunk.revision === this.clearing.revision && chunk.close === close;
      if (!fresh && performance.now() - start < BUDGET) chunk = this.build(key, column, row, close, chunk);
      if (!chunk || chunk.revision !== this.clearing.revision) continue;
      chunk.seen = this.frame;
      chunk.solids.visible = true;
    }
    this.forget();
  }

  private build(key: number, column: number, row: number, close: boolean, chunk?: Chunk): Chunk {
    const props = chunk?.props ?? coverIn(this.land, column, row, true);
    const left = standing(props, this.clearing);
    const same = chunk && chunk.close === close && chunk.standing.length === left.length &&
      chunk.standing.every((prop, i) => prop === left[i]);
    if (chunk && same) {
      chunk.revision = this.clearing.revision;
      return chunk;
    }
    const solids = chunk?.solids ?? this.addChild(new Solids('cover'));
    solids.replace(coverFaces(left, close));
    const built = { solids, props, standing: left, revision: this.clearing.revision, close, seen: this.frame };
    this.chunks.set(key, built);
    return built;
  }

  /** Lets go of the chunks seen longest ago once too many are kept. */
  private forget() {
    if (this.chunks.size <= KEEP) return;
    const oldest = [...this.chunks].sort(([, a], [, b]) => a.seen - b.seen);
    for (const [key, chunk] of oldest.slice(0, this.chunks.size - KEEP)) {
      chunk.solids.replace(new Faces());
      chunk.solids.destroy();
      this.chunks.delete(key);
    }
  }

  /** Triangles and draw calls of the chunks on show, to keep an eye on the cost. */
  get cost() {
    let triangles = 0, chunks = 0;
    for (const { solids } of this.chunks.values()) {
      if (!solids.visible) continue;
      chunks++;
      triangles += solids.end / 3;
    }
    return { chunks, triangles, drawCalls: 2 * chunks };
  }
}
