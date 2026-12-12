// Raised roads. Every road is drawn on the ground first; those that leave
// it are drawn again here, over everything below them, level by level: a
// shadow on what is under them, pillars down to it, a concrete deck, then
// the road, tinted more and more with the colour of its level as it climbs.
// The cars on a level, and the overlays of its lanes, go on top of it.

import { Container, Graphics } from 'pixi.js';
import { DASH, KERB, LANE_DASH, SOLID_LINE, dashes, polyline } from './draw';
import { AVENUE, AVENUE_SPEED, BRIDGE, INK, LEVELS, LEVEL_TINT, PILLAR, SHADE, STREET, mix } from '../theme';

/** How far the deck of a raised road reaches beyond each kerb, m. */
const DECK = 1.2;
/** How far the shadow of a road falls to the south east for each level it
 *  is up, m. More than the sun would give, so that height reads clearly. */
export const SHADOW_PER_LEVEL = 2.6;
/** How dark the shadow of a raised road is. */
const SHADOW_ALPHA = 2.4 * SHADE;
/** How far apart the pillars along a raised road are, m, and how thick. */
const PILLAR_EVERY = 26;
const PILLAR_WIDTH = 1.3;
/** A road lower than this, in levels, stands on the ground and needs no
 *  pillar. */
const PILLAR_FROM = 0.35;
/** A road is drawn as raised from this high, in levels: all of a ramp but
 *  its foot. */
const RAISED_FROM = 0.02;
/** Heights are rounded to this, in levels, to draw a ramp in steps of
 *  colour. */
const SHADE_STEP = 0.1;

/** Kinds of line in `Sim.raised_roads`. */
const SURFACE = 0;
const CENTRE = 1;
const STOP = 2;
const LANE = 3;
const SOLID = 4;
const ONE_WAY = 5;

/** The level that something `height` levels up is drawn at: raised as
 *  soon as it leaves the ground, so that a ramp is drawn over the ground
 *  all the way up. */
export function levelOf(height: number, highest: number): number {
  return height < RAISED_FROM ? 0 : Math.min(highest, Math.max(1, Math.round(height)));
}

/** The colour of a road surface `height` levels up. */
export function surfaceAt(base: number, height: number): number {
  const tint = (level: number) => (level === 0 ? base : mix(base, LEVELS[level], LEVEL_TINT));
  const low = Math.min(Math.floor(height), LEVELS.length - 1);
  const high = Math.min(low + 1, LEVELS.length - 1);
  return mix(tint(low), tint(high), height - low);
}

/** A line with a height at each point: x, y, height, x, y, height... */
type Line = number[];

/** The stretches of `line` drawn at `level`. Where the line goes from one
 *  level to the next, both stretches run to the place between them. */
function stretches(line: ArrayLike<number>, level: number, highest: number): Line[] {
  const found: Line[] = [];
  let current: Line | null = null;
  for (let at = 0; at < line.length; at += 3) {
    const here = levelOf(line[at + 2], highest);
    if (at > 0) {
      const there = levelOf(line[at - 1], highest);
      if (here !== there) {
        // Where the line crosses from one level to the next.
        const between = Math.min(here, there) === 0 ? RAISED_FROM : Math.min(here, there) + 0.5;
        const [h0, h1] = [line[at - 1], line[at + 2]];
        const share = h1 === h0 ? 0 : (between - h0) / (h1 - h0);
        const point = [0, 1, 2].map((k) => line[at - 3 + k] + (line[at + k] - line[at - 3 + k]) * share);
        if (current) current.push(...point);
        current = here === level ? [...point] : null;
        if (current) found.push(current);
      }
    }
    if (here === level) {
      if (!current) found.push((current = []));
      current.push(line[at], line[at + 1], line[at + 2]);
    } else {
      current = null;
    }
  }
  return found.filter((stretch) => stretch.length >= 6);
}

/** Only the x, y of each point of a line. */
function flat(line: Line): number[] {
  return line.filter((_, at) => at % 3 !== 2);
}

/** A line moved by its shadow at each point. */
function shadowOf(line: Line): number[] {
  return line.flatMap((value, at) => {
    const kind = at % 3;
    return kind === 2 ? [] : [value + line[at - kind + 2] * SHADOW_PER_LEVEL];
  });
}

/** A line cut where its height, rounded, changes: each piece with the
 *  height it is drawn at. Pieces share their ends. */
export function runs(line: Line): { points: number[]; height: number }[] {
  // A straight ramp has a point only at each end: put in more, so that it
  // changes colour step by step.
  const steps: Line = line.slice(0, 3);
  for (let at = 3; at < line.length; at += 3) {
    const count = Math.max(1, Math.ceil(Math.abs(line[at + 2] - line[at - 1]) / SHADE_STEP));
    for (let step = 1; step <= count; step++) {
      for (let k = 0; k < 3; k++) steps.push(line[at - 3 + k] + ((line[at + k] - line[at - 3 + k]) * step) / count);
    }
  }
  line = steps;
  const found: { points: number[]; height: number }[] = [];
  for (let at = 0; at < line.length; at += 3) {
    const height = Math.round(line[at + 2] / SHADE_STEP) * SHADE_STEP;
    const last = found.at(-1);
    const point = [line[at], line[at + 1]];
    if (last && last.height === height) {
      last.points.push(...point);
    } else {
      if (last) last.points.push(...point);
      found.push({ points: point, height });
    }
  }
  return found.filter((run) => run.points.length >= 4);
}

/** Calls `visit` every `every` metres along a line, half that from its
 *  start, with the place, its height and the unit direction there. */
function along(line: Line, every: number, visit: (x: number, y: number, h: number, dx: number, dy: number) => void) {
  let [next, done] = [every / 2, 0];
  for (let at = 0; at + 5 < line.length; at += 3) {
    const [dx, dy, dh] = [line[at + 3] - line[at], line[at + 4] - line[at + 1], line[at + 5] - line[at + 2]];
    const length = Math.hypot(dx, dy);
    if (length === 0) continue;
    for (; next <= done + length; next += every) {
      const share = (next - done) / length;
      visit(line[at] + dx * share, line[at + 1] + dy * share, line[at + 2] + dh * share, dx / length, dy / length);
    }
    done += length;
  }
}

/** What is drawn at one level, from the bottom up. */
interface Level {
  shadow: Graphics;
  pillars: Graphics;
  deck: Graphics;
  markings: Graphics;
  /** The traffic and congestion overlays of its lanes. */
  overlays: Container;
  cars: Container;
  /** Marks over the cars, such as the rings where time is lost. */
  marks: Container;
}

export class Decks {
  readonly layer = new Container();
  /** What is drawn at each level, by level. Nothing at the ground. */
  readonly levels: Level[] = [];

  constructor(readonly highest: number) {
    for (let level = 1; level <= highest; level++) {
      const parts: Level = {
        shadow: new Graphics(),
        pillars: new Graphics(),
        deck: new Graphics(),
        markings: new Graphics(),
        overlays: new Container(),
        cars: new Container(),
        marks: new Container(),
      };
      this.layer.addChild(
        parts.shadow,
        parts.pillars,
        parts.deck,
        parts.markings,
        parts.overlays,
        parts.cars,
        parts.marks,
      );
      this.levels[level] = parts;
    }
  }

  /** Draws the raised roads, laid out as `Sim.raised_roads` and
   *  `Sim.raised_junctions` lay them out. `arrows` draws the arrows along
   *  one-way lanes, given as lists of x, y pairs. */
  draw(roads: Float32Array, junctions: Float32Array, arrows: (layer: Graphics, lanes: number[]) => void) {
    // Every line, with its kind, width and whether it is an avenue.
    const lines: { kind: number; width: number; base: number; points: Float32Array }[] = [];
    for (let at = 0; at < roads.length; ) {
      const [count, kind, width, speed] = roads.subarray(at, at + 4);
      const points = roads.subarray(at + 4, at + 4 + 3 * count);
      lines.push({ kind, width, base: speed >= AVENUE_SPEED ? AVENUE : STREET, points });
      at += 4 + 3 * count;
    }
    const patches: { level: number; radius: number; base: number; x: number; y: number; corners: number[] }[] = [];
    for (let at = 0; at < junctions.length; ) {
      const [count, level, radius, speed, x, y] = junctions.subarray(at, at + 6);
      const corners = Array.from(junctions.subarray(at + 6, at + 6 + 2 * count));
      patches.push({ level, radius, base: speed >= AVENUE_SPEED ? AVENUE : STREET, x, y, corners });
      at += 6 + 2 * count;
    }

    for (let level = 1; level <= this.highest; level++) {
      const { shadow, pillars, deck, markings } = this.levels[level];
      for (const layer of [shadow, pillars, deck, markings]) layer.clear();
      const here = lines.map((line) => ({
        ...line,
        stretches: stretches(line.points, level, this.highest),
      }));
      const surfaces = here.filter((line) => line.kind === SURFACE);
      const meets = patches.filter((patch) => patch.level === level);
      const fall = level * SHADOW_PER_LEVEL;

      // The shadows, all in one so that where they overlap is no darker.
      for (const { width, stretches } of surfaces) {
        for (const stretch of stretches) {
          polyline(shadow, shadowOf(stretch));
          shadow.stroke({ width: width + 2 * (KERB + DECK), color: INK, join: 'round' });
        }
      }
      for (const { corners, x, y, radius } of meets) {
        shadow.poly(corners.map((value) => value + fall)).fill(INK);
        shadow.circle(x + fall, y + fall, radius + KERB + DECK).fill(INK);
      }
      shadow.alpha = SHADOW_ALPHA;

      // A pillar under each side of the deck every so often, and under
      // each junction, seen from the north west.
      const standing: [number, number, number][] = meets.map(({ x, y }) => [x, y, level]);
      for (const { width, stretches } of surfaces) {
        const side = width / 2 + DECK / 2;
        for (const stretch of stretches) {
          along(stretch, PILLAR_EVERY, (x, y, h, dx, dy) => {
            if (h < PILLAR_FROM) return;
            standing.push([x - dy * side, y + dx * side, h], [x + dy * side, y - dx * side, h]);
          });
        }
      }
      for (const [width, color] of [
        [PILLAR_WIDTH + 2 * KERB, INK],
        [PILLAR_WIDTH, PILLAR],
      ]) {
        for (const [x, y, h] of standing) {
          pillars.moveTo(x, y).lineTo(x + h * SHADOW_PER_LEVEL, y + h * SHADOW_PER_LEVEL);
        }
        pillars.stroke({ width, color, cap: 'round' });
      }

      // The deck and the kerbs under every surface, then the surfaces. The
      // deck grows out of the ground at the foot of a ramp.
      const pieces = surfaces.flatMap(({ width, base, stretches }) =>
        stretches.flatMap(runs).map((run) => ({ ...run, width, base })),
      );
      const deckOf = (height: number) => DECK * Math.min(1, height / PILLAR_FROM);
      for (const [color, extra] of [
        [INK, (height: number) => KERB + deckOf(height)],
        [BRIDGE, deckOf],
        [INK, () => KERB],
      ] as const) {
        for (const { points, width, height } of pieces) {
          polyline(deck, points);
          deck.stroke({ width: width + 2 * extra(height), color, join: 'round' });
        }
        for (const { corners, x, y, radius } of meets) {
          const grow = extra(level);
          deck.poly(corners).fill(color).stroke({ width: 2 * grow, color, join: 'round' });
          deck.circle(x, y, radius + grow).fill(color);
        }
      }
      for (const { points, width, height, base } of pieces) {
        polyline(deck, points);
        deck.stroke({ width, color: surfaceAt(base, height), join: 'round' });
      }
      for (const { corners, x, y, radius, base } of meets) {
        const color = surfaceAt(base, level);
        deck.poly(corners).fill(color);
        deck.circle(x, y, radius).fill(color);
      }

      // The lines painted on them, as on the ground.
      for (const { kind, stretches } of here) {
        for (const stretch of stretches.map(flat)) {
          if (kind === STOP) polyline(markings, stretch);
          else if (kind === LANE) dashes(markings, stretch, LANE_DASH[0], LANE_DASH[1]);
          else if (kind === CENTRE) dashes(markings, stretch, DASH[0], DASH[1]);
          else if (kind === SOLID) polyline(markings, stretch);
        }
        if (kind === STOP) markings.stroke({ width: 0.45, color: INK, alpha: 0.6 });
        else if (kind === SOLID) markings.stroke({ width: 0.3, color: INK, alpha: SOLID_LINE });
        else if (kind === LANE || kind === CENTRE) markings.stroke({ width: 0.3, color: INK, alpha: 0.32 });
      }
      const oneWays = here.filter((line) => line.kind === ONE_WAY).flatMap((line) => line.stretches.map(flat));
      if (oneWays.length > 0) arrows(markings, oneWays.flatMap((line) => [line.length / 2, ...line]));
    }
  }
}
