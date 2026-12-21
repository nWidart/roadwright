// Small drawing helpers shared by everything on the map.

import type { Graphics } from 'pixi.js';

/** Width of the outline along each side of a road, m. */
export const KERB = 0.55;
/** Dashes of the line down the middle of a road: drawn and not drawn, m. */
export const DASH = [2.4, 3.2];
/** Dashes of the lines between lanes that go the same way, m. */
export const LANE_DASH = [1.6, 3.4];
/** Belgian bus lane divider, in metres. */
export const BUS_DASH = [2.5, 1];
/** How strong the solid line between lanes that part or join at a fork is:
 *  a little stronger than the dashed lines. */
export const SOLID_LINE = 0.5;

/** A line or outline as x, y pairs. */
export type Points = ArrayLike<number>;

export function polyline(graphics: Graphics, points: Points, from = 0, to = points.length) {
  graphics.moveTo(points[from], points[from + 1]);
  for (let at = from + 2; at < to; at += 2) graphics.lineTo(points[at], points[at + 1]);
}

/** Calls `visit` with where each line starts and ends in a list of lines
 *  that gives, for each, the number of points, `extra` more values, then
 *  the points. */
export function eachLine(lines: Points, extra: number, visit: (from: number, to: number, at: number) => void) {
  for (let at = 0; at < lines.length; ) {
    const from = at + 1 + extra;
    const to = from + 2 * lines[at];
    visit(from, to, at);
    at = to;
  }
}

/** Total length of a line. */
export function lengthOf(points: Points): number {
  let length = 0;
  for (let at = 0; at + 3 < points.length; at += 2) {
    length += Math.hypot(points[at + 2] - points[at], points[at + 3] - points[at + 1]);
  }
  return length;
}

/** A line of x, y pairs with its points in the other order. */
export function backwards(points: Points): number[] {
  const turned: number[] = [];
  for (let at = points.length - 2; at >= 0; at -= 2) turned.push(points[at], points[at + 1]);
  return turned;
}

/** Calls `visit` at every `every` metres along a line, first at `start`,
 *  with the place and the unit direction of the line there. */
export function walk(
  points: Points,
  start: number,
  every: number,
  visit: (x: number, y: number, alongX: number, alongY: number, distance: number, segment: number, fraction: number) => void,
  from = 0,
  to = points.length,
) {
  let next = start;
  let done = 0;
  for (let at = from; at + 3 < to; at += 2) {
    const [x, y] = [points[at], points[at + 1]];
    const [stepX, stepY] = [points[at + 2] - x, points[at + 3] - y];
    const length = Math.hypot(stepX, stepY);
    if (length === 0) continue;
    for (; next <= done + length; next += every) {
      const along = next - done;
      visit(x + (stepX * along) / length, y + (stepY * along) / length, stepX / length, stepY / length, next, at / 2, along / length);
    }
    done += length;
  }
}

/** A dashed line: `dash` metres drawn, then `gap` metres not. */
export function dashes(
  graphics: Graphics,
  points: Points,
  dash: number,
  gap: number,
  from = 0,
  to = points.length,
) {
  walk(
    points,
    gap / 2,
    dash + gap,
    (x, y, alongX, alongY) => {
      graphics.moveTo(x, y);
      graphics.lineTo(x + alongX * dash, y + alongY * dash);
    },
    from,
    to,
  );
}

/** The corners of a box with its middle at `x`, `y`, turned so that it is
 *  `2 * halfAlong` long in the unit direction `alongX`, `alongY`, and
 *  `2 * halfAcross` wide. */
export function box(
  x: number,
  y: number,
  alongX: number,
  alongY: number,
  halfAlong: number,
  halfAcross: number,
): number[] {
  const [ax, ay] = [alongX * halfAlong, alongY * halfAlong];
  const [bx, by] = [-alongY * halfAcross, alongX * halfAcross];
  return [x + ax + bx, y + ay + by, x + ax - bx, y + ay - by, x - ax - bx, y - ay - by, x - ax + bx, y - ay + by];
}

/** Shapes to fill, collected by colour, so that each colour is one fill
 *  however many shapes there are. Colours are filled in the order they were
 *  first used. */
export class Fills {
  private batches = new Map<string, { color: number; alpha: number; shapes: number[][] }>();

  add(color: number, shape: number[], alpha = 1) {
    const key = `${color}/${alpha}`;
    let batch = this.batches.get(key);
    if (!batch) this.batches.set(key, (batch = { color, alpha, shapes: [] }));
    batch.shapes.push(shape);
  }

  drawOn(graphics: Graphics, opacity = 1) {
    for (const { color, alpha, shapes } of this.batches.values()) {
      for (const shape of shapes) graphics.poly(shape);
      graphics.fill({ color, alpha: alpha * opacity });
    }
  }
}

/** A number from 0 up to 1 that looks random and is always the same for the
 *  same `seed`. */
export function noise(seed: number): number {
  let bits = (seed + 0x9e3779b9) | 0;
  bits = Math.imul(bits ^ (bits >>> 16), 0x85ebca6b);
  bits = Math.imul(bits ^ (bits >>> 13), 0xc2b2ae35);
  return ((bits ^ (bits >>> 16)) >>> 8) / (1 << 24);
}

/** A road `width` metres wide: its outline, then its surface. With
 *  `several`, `line` is a list of roads, each led by its number of points,
 *  and all the outlines go under all the surfaces. With a `width` for each
 *  line, its roads may differ in width. */
export function drawRoad(
  layer: Graphics,
  line: Points,
  width: number | ((line: number) => number),
  kerb: number,
  surface: number,
  several = false,
) {
  const draw = (extra: number, color: number) => {
    const stroke = (width: number) => layer.stroke({ width: width + extra, color, cap: 'round', join: 'round' });
    if (typeof width === 'number') {
      if (several) eachLine(line, 0, (from, to) => polyline(layer, line, from, to));
      else polyline(layer, line);
      return stroke(width);
    }
    let at = 0;
    eachLine(line, 0, (from, to) => {
      polyline(layer, line, from, to);
      stroke(width(at++));
    });
  };
  draw(2 * KERB, kerb);
  draw(0, surface);
}
