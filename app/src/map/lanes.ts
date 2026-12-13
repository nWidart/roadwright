// Permanent road paint and temporary directions for one-way highways.

import type { Graphics } from 'pixi.js';
import { Faces, type Vertex } from './solids';
import { eachLine, polyline, type Points } from './draw';
import { INK, PAPER, roadInk } from '../theme';

const LEFT = 1;
const AHEAD = 2;
const RIGHT = 4;
const EXIT_LEFT = 8;
const EXIT_RIGHT = 16;
const MERGE_LEFT = 32;
const MERGE_RIGHT = 64;

/** One row from turn_arrows. A negative road means permanent paint. */
export type LaneSign = {
  lane: number;
  x: number;
  y: number;
  dirX: number;
  dirY: number;
  arrows: number;
  speed: number;
  height: number;
  road: number;
  grade: number;
};

export function readSigns(values: Float32Array, floats: number): LaneSign[] {
  const signs: LaneSign[] = [];
  for (let at = 0; at + floats <= values.length; at += floats) {
    const [lane, x, y, dirX, dirY, arrows, speed, height, road, grade = 0] = values.subarray(at, at + floats);
    signs.push({ lane, x, y, dirX, dirY, arrows, speed, height, road, grade });
  }
  return signs;
}

/** Turn arrows `length` metres long at `x`, `y`, pointing along `dirX`,
 *  `dirY`: a shaft, with a head straight on and one bent off to each side
 *  the lane leads. Traced into `layer` for the caller to fill. */
function traceArrows(
  layer: { poly(points: number[]): void },
  x: number,
  y: number,
  dirX: number,
  dirY: number,
  arrows: number,
  length: number,
) {
  // With y pointing down, (-dirY, dirX) is the right-hand side.
  // Centre a branch within the lane, leaving room beside the edge line.
  const bias = arrows & AHEAD ? 0.12 : 0.16;
  const offset = (arrows & EXIT_LEFT ? bias : 0) - (arrows & EXIT_RIGHT ? bias : 0);
  const point = (along: number, across: number) => [
    x + (dirX * along - dirY * (across + offset)) * length,
    y + (dirY * along + dirX * (across + offset)) * length,
  ];
  // A lane drop bends toward its neighbour and points along it.
  if (arrows & (MERGE_LEFT | MERGE_RIGHT)) {
    const side = arrows & MERGE_LEFT ? -1 : 1;
    layer.poly([
      ...point(-0.5, -0.25 * side), ...point(-0.29, -0.25 * side),
      ...point(0.13, 0.12 * side), ...point(0.24, 0.12 * side),
      ...point(0.24, 0.26 * side), ...point(0.08, 0.26 * side),
      ...point(-0.34, -0.11 * side), ...point(-0.5, -0.11 * side),
    ]);
    layer.poly([...point(0.18, 0), ...point(0.5, 0.19 * side), ...point(0.18, 0.38 * side)]);
    return;
  }
  const shaft = 0.06;
  const top = arrows & AHEAD ? 0.22 : arrows & (LEFT | RIGHT) ? 0.08 : -0.04;
  layer.poly([...point(-0.5, -shaft), ...point(top, -shaft), ...point(top, shaft), ...point(-0.5, shaft)]);
  if (arrows & AHEAD) {
    layer.poly([...point(0.2, -0.2), ...point(0.5, 0), ...point(0.2, 0.2)]);
  }
  for (const [arrow, exit, side] of [
    [RIGHT, EXIT_RIGHT, 1],
    [LEFT, EXIT_LEFT, -1],
  ]) {
    // A diagonal head for a fork, alongside a straight head on a shared lane.
    if (arrows & exit) {
      const back = arrows & AHEAD ? 0.15 : 0;
      const branch = (along: number, across: number) => point(along - back, across * side);
      layer.poly([
        ...branch(-0.17, 0.04), ...branch(-0.07, -0.04),
        ...branch(0.18, 0.21), ...branch(0.08, 0.31),
      ]);
      layer.poly([...branch(0.26, 0.11), ...branch(0.35, 0.43), ...branch(0.03, 0.34)]);
    }
    if (!(arrows & arrow)) continue;
    // Out sideways from the top of the shaft, then the head.
    layer.poly([
      ...point(-0.04, 0),
      ...point(-0.04, side * 0.22),
      ...point(0.08, side * 0.22),
      ...point(0.08, 0),
    ]);
    layer.poly([...point(-0.16, side * 0.2), ...point(0.02, side * 0.46), ...point(0.2, side * 0.2)]);
  }
}

/** Use the same outlines on the raised deck, following the slope of the lane. */
export function raisedArrows(signs: LaneSign[], level: number) {
  const faces = new Faces();
  for (const sign of signs) {
    if (!sign.arrows || sign.height <= 0) continue;
    const { x, y, dirX, dirY, grade, height } = sign;
    traceArrows({ poly(points) {
      const corners: Vertex[] = [];
      for (let i = 0; i < points.length; i += 2) {
        const along = (points[i] - x) * dirX + (points[i + 1] - y) * dirY;
        corners.push([points[i], points[i + 1], (height + grade * along) * level + 0.065]);
      }
      faces.face(roadInk(sign.speed), corners);
    } }, x, y, dirX, dirY, sign.arrows, 3.4);
  }
  return faces;
}

/** Paints the arrows on every lane that `turn_arrows()` gives. */
export function paintArrows(layer: Graphics, signs: LaneSign[]) {
  layer.clear();
  for (const color of [INK, PAPER]) {
    let painted = false;
    for (const sign of signs) {
      if (sign.arrows === 0 || roadInk(sign.speed) !== color) continue;
      painted = true;
      traceArrows(layer, sign.x, sign.y, sign.dirX, sign.dirY, sign.arrows, 3.4);
    }
    if (painted) layer.fill({ color, alpha: color === PAPER ? 0.94 : 0.57 });
  }
}

/** The ways through a junction as `preview_links()` gives
 *  them, with `extra` values before the points of each: those that `pick`
 *  takes, by where each starts. A fine line with a little ink under it. */
export function drawTurns(
  layer: Graphics,
  turns: Points,
  extra: number,
  pixel: number,
  color = 0xffffff,
  pick: (at: number) => boolean = () => true,
) {
  for (const [width, paint] of [
    [3.5, INK],
    [2, color],
  ] as const) {
    eachLine(turns, extra, (from, to, at) => {
      if (pick(at)) polyline(layer, turns, from, to);
    });
    layer.stroke({ width: width * pixel, color: paint, cap: 'round', join: 'round', alpha: paint === INK ? 0.45 : 0.95 });
  }
}
