// Raised roads. Every road is drawn on the ground first; those that leave
// it are drawn again here, over everything below them, level by level: a
// shadow on what is under them, pillars down to it, a concrete deck, then
// the road, tinted more and more with the colour of its level as it climbs.
// The cars on a level, and the overlays of its lanes, go on top of it.

import { Container, Graphics } from 'pixi.js';
import { pavementColour } from './road-paint';
import { KERB, polyline } from './draw';
import { drawMarkings } from './roads';
import { BRIDGE, INK, LEVELS, LEVEL_TINT, PILLAR, SHADE, mix, roadColour } from '../theme';

/** How far the deck of a raised road reaches beyond each kerb, m. */
export const DECK = 1.2;
/** How far the shadow of a road falls to the south east for each level it
 *  is up, m. More than the sun would give, so that height reads clearly. */
export const SHADOW_PER_LEVEL = 2.6;
/** How dark the shadow of a raised road is. */
export const SHADOW_ALPHA = 2.4 * SHADE;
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
const shade = (height: number) => Math.round(height / SHADE_STEP) * SHADE_STEP;

/** Paint kinds in raised_roads are one higher than in markings. */
const SURFACE = 0;
const FIRST_MARKING = 1;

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
export function stretches(line: ArrayLike<number>, level: number, highest: number): Line[] {
  const found: Line[] = [];
  let current: Line | undefined;
  for (let at = 0; at + 5 < line.length; at += 3) {
    const h0 = line[at + 2], h1 = line[at + 5];
    const start = levelOf(h0, highest), end = levelOf(h1, highest);
    if (level < Math.min(start, end) || level > Math.max(start, end)) continue;
    // A straight road may climb through two levels with only two points.
    const cut = (side: number) => {
      const lower = side < level ? level - 1 : level;
      const h = lower === 0 ? RAISED_FROM : lower + 0.5;
      const t = (h - h0) / (h1 - h0);
      return [line[at] + t * (line[at + 3] - line[at]), line[at + 1] + t * (line[at + 4] - line[at + 1]), h];
    };
    if (!current) {
      current = start === level ? [line[at], line[at + 1], h0] : cut(start);
      found.push(current);
    }
    if (end === level) current.push(line[at + 3], line[at + 4], h1);
    else {
      current.push(...cut(end));
      current = undefined;
    }
  }
  return found;
}

/** A line moved by its shadow at each point. */
export function shadowOf(line: Line): number[] {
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
    const height = shade(line[at + 2]);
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

export function drawPillars(pillars: Graphics, surfaces: { width: number; stretches: Line[] }[],
  standing: [number, number, number][] = []) {
  // A pillar under each side of the deck every so often, and under
  // each junction, seen from the north west.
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
}

export const deckOf = (height: number) => DECK * Math.min(1, height / PILLAR_FROM);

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

  /** Draws the raised roads, laid out as `Sim.raised_pavement` and
   *  `Sim.raised_junctions` lay them out. */
  draw(roads: Float32Array, junctions: Float32Array, laneWidth: number) {
    const lines: { kind: number; width: number; speed: number; end: number; points: Float32Array }[] = [];
    for (let at = 0; at < roads.length; ) {
      const [count, kind, width, speed, end] = roads.subarray(at, at + 5);
      const points = roads.subarray(at + 5, at + 5 + 3 * count);
      lines.push({ kind, width, speed, end, points });
      at += 5 + 3 * count;
    }
    const patches: { level: number; radius: number; base: number; x: number; y: number; corners: number[] }[] = [];
    for (let at = 0; at < junctions.length; ) {
      const [count, level, radius, speed, x, y] = junctions.subarray(at, at + 6);
      const corners = Array.from(junctions.subarray(at + 6, at + 6 + 2 * count));
      patches.push({ level, radius, base: roadColour(speed), x, y, corners });
      at += 6 + 2 * count;
    }

    for (let level = 1; level <= this.highest; level++) {
      const { shadow, pillars, deck, markings } = this.levels[level];
      for (const layer of [shadow, pillars, deck, markings]) layer.clear();
      const here = lines.map((line) => ({
        ...line,
        stretches: stretches(line.points, level, this.highest),
      }));
      const surfaces = here.filter((line) => line.kind === SURFACE)
        .sort((a, b) => Math.min(a.speed, a.end) - Math.min(b.speed, b.end));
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

      drawPillars(pillars, surfaces, meets.map(({ x, y }) => [x, y, level]));

      // The deck and the kerbs under every surface, then the surfaces. The
      // deck grows out of the ground at the foot of a ramp.
      const pieces = surfaces.flatMap(({ width, speed, end, stretches, points }) => {
        const base = roadColour(speed), far = roadColour(end);
        const bands = stretches.flatMap(runs);
        const last = points.length - 3;
        const colour = base === far || !bands.length ? base : pavementColour(
          surfaceAt(base, shade(points[2])), surfaceAt(far, shade(points[last + 2])),
          points[0], points[1], points[last], points[last + 1],
        );
        return bands.map(run => ({ ...run, width, colour }));
      });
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
      for (const { points, width, height, colour } of pieces) {
        polyline(deck, points);
        const style = typeof colour === 'number' ? { color: surfaceAt(colour, height) } : colour;
        deck.stroke({ width, ...style, join: 'round' });
      }
      for (const { corners, x, y, radius, base } of meets) {
        const color = surfaceAt(base, level);
        // A dead end has two corners and no disc. Empty fills can
        // make Pixi read past the end of its WebGL index buffer.
        if (corners.length >= 6) deck.poly(corners).fill(color);
        if (radius > 0) deck.circle(x, y, radius).fill(color);
      }

      const paint: number[] = [];
      for (const { kind, speed, stretches } of here) {
        if (kind === SURFACE) continue;
        for (const stretch of stretches) {
          paint.push(stretch.length / 3, kind - FIRST_MARKING, speed);
          for (let at = 0; at < stretch.length; at += 3) paint.push(stretch[at], stretch[at + 1]);
        }
      }
      drawMarkings(markings, paint, laneWidth);
    }
  }
}
