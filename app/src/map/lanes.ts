// The arrows on the lanes before a junction, painted on the road: worked
// out from where each lane leads. The simulation lays each lane out as
// `floats_per_lane()` values: the lane, x, y, the unit direction x, y,
// its arrows and the speed limit in m/s.

import type { Graphics } from 'pixi.js';
import { eachLine, polyline, type Points } from './draw';
import { INK, PAPER, roadInk } from '../theme';

const LEFT = 1;
const AHEAD = 2;
const RIGHT = 4;

/** One lane into a junction. */
export type LaneSign = {
  lane: number;
  x: number;
  y: number;
  dirX: number;
  dirY: number;
  arrows: number;
  speed: number;
};

export function readSigns(values: Float32Array, floats: number): LaneSign[] {
  const signs: LaneSign[] = [];
  for (let at = 0; at + floats <= values.length; at += floats) {
    const [lane, x, y, dirX, dirY, arrows, speed] = values.subarray(at, at + floats);
    signs.push({ lane, x, y, dirX, dirY, arrows, speed });
  }
  return signs;
}

/** Turn arrows `length` metres long at `x`, `y`, pointing along `dirX`,
 *  `dirY`: a shaft, with a head straight on and one bent off to each side
 *  the lane leads. Traced into `layer` for the caller to fill. */
function traceArrows(
  layer: Graphics,
  x: number,
  y: number,
  dirX: number,
  dirY: number,
  arrows: number,
  length: number,
) {
  // With y pointing down, (-dirY, dirX) is the right-hand side.
  const point = (along: number, across: number) => [
    x + (dirX * along - dirY * across) * length,
    y + (dirY * along + dirX * across) * length,
  ];
  const shaft = 0.06;
  const top = arrows & AHEAD ? 0.22 : 0.08;
  layer.poly([...point(-0.5, -shaft), ...point(top, -shaft), ...point(top, shaft), ...point(-0.5, shaft)]);
  if (arrows & AHEAD) {
    layer.poly([...point(0.2, -0.2), ...point(0.5, 0), ...point(0.2, 0.2)]);
  }
  for (const [arrow, side] of [
    [RIGHT, 1],
    [LEFT, -1],
  ]) {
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

/** Paints the arrows on every lane that `turn_arrows()` gives. */
export function paintArrows(layer: Graphics, signs: LaneSign[]) {
  layer.clear();
  for (const color of [INK, PAPER]) {
    for (const sign of signs) {
      if (sign.arrows === 0 || roadInk(sign.speed) !== color) continue;
      traceArrows(layer, sign.x, sign.y, sign.dirX, sign.dirY, sign.arrows, 3.4);
    }
    layer.fill({ color, alpha: color === PAPER ? 0.94 : 0.5 });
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
