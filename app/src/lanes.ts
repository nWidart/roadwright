// The arrows on the lanes before a junction: painted on the road, and the
// lane tool that changes them. The simulation lays each lane out as
// `floats_per_lane()` values: the lane, x, y, the unit direction x, y,
// which lane of its road it is from the kerb, how many there are, its
// arrows, the arrows it could have, and 1 if the player painted them.

import type { Graphics } from 'pixi.js';
import { eachLine, polyline, type Points } from './draw';
import { BUILDABLE, INK, mix } from './theme';

export const LEFT = 1;
export const AHEAD = 2;
export const RIGHT = 4;

/** One lane into a junction. */
export type LaneSign = {
  lane: number;
  x: number;
  y: number;
  dirX: number;
  dirY: number;
  /** Which of the lanes of its road this is, from the kerb, and how many. */
  index: number;
  count: number;
  arrows: number;
  offered: number;
  painted: boolean;
};

export function readSigns(values: Float32Array, floats: number): LaneSign[] {
  const signs: LaneSign[] = [];
  for (let at = 0; at + floats <= values.length; at += floats) {
    const [lane, x, y, dirX, dirY, index, count, arrows, offered, painted] = values.subarray(at, at + floats);
    signs.push({ lane, x, y, dirX, dirY, index, count, arrows, offered, painted: painted === 1 });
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
  for (const sign of signs) {
    if (sign.arrows === 0) continue;
    traceArrows(layer, sign.x, sign.y, sign.dirX, sign.dirY, sign.arrows, 3.4);
  }
  layer.fill({ color: INK, alpha: 0.5 });
}

/** A button on the map for one lane into the junction the lane tool is at. */
export type Badge = LaneSign & { badgeX: number; badgeY: number };

/** Where the badges for the lanes into a junction go: side by side across
 *  each road, back from where it meets the junction, `size` metres apart. */
export function placeBadges(signs: LaneSign[], laneWidth: number, size: number): Badge[] {
  return signs.map((sign) => {
    const [rightX, rightY] = [-sign.dirY, sign.dirX];
    // From the middle of the lanes going this way: lane 0 is on the right.
    const fromMiddle = (sign.count - 1) / 2 - sign.index;
    const shift = fromMiddle * (size - laneWidth);
    const back = size * 0.9;
    return {
      ...sign,
      badgeX: sign.x + rightX * shift - sign.dirX * back,
      badgeY: sign.y + rightY * shift - sign.dirY * back,
    };
  });
}

/** Draws the badges of a junction, with `hovered` lit up. A badge shows the
 *  arrows the lane has, and the ways it could go but does not, faint. */
export function drawBadges(layer: Graphics, badges: Badge[], radius: number, pixel: number, hovered: number) {
  for (const badge of badges) {
    const lit = badge.lane === hovered;
    const ring = badge.painted ? BUILDABLE : 0xffffff;
    layer.circle(badge.badgeX, badge.badgeY, radius);
    layer.fill({ color: lit ? mix(ring, 0xffffff, 0.5) : 0xffffff, alpha: 0.95 });
    layer.stroke({ width: (lit ? 4 : 2.5) * pixel, color: badge.painted ? mix(BUILDABLE, INK, 0.4) : INK });
    const unused = badge.offered & ~badge.arrows;
    if (unused) {
      traceArrows(layer, badge.badgeX, badge.badgeY, badge.dirX, badge.dirY, unused, 1.5 * radius);
      layer.fill({ color: INK, alpha: 0.15 });
    }
    traceArrows(layer, badge.badgeX, badge.badgeY, badge.dirX, badge.dirY, badge.arrows, 1.5 * radius);
    layer.fill({ color: INK });
  }
}

/** The badge under the point `x`, `y`, if any. */
export function badgeAt(badges: Badge[], x: number, y: number, radius: number): Badge | undefined {
  return badges.find((badge) => Math.hypot(badge.badgeX - x, badge.badgeY - y) <= radius);
}

/** The ways through a junction as `lane_turns()` or `preview_links()` give
 *  them, with `extra` values before the points of each: those that `pick`
 *  takes, by where each starts. Thick lines in `color`, with ink under. */
export function drawTurns(
  layer: Graphics,
  turns: Points,
  extra: number,
  pixel: number,
  color = 0xffffff,
  pick: (at: number) => boolean = () => true,
) {
  for (const [width, paint] of [
    [7, INK],
    [4, color],
  ] as const) {
    eachLine(turns, extra, (from, to, at) => {
      if (pick(at)) polyline(layer, turns, from, to);
    });
    layer.stroke({ width: width * pixel, color: paint, cap: 'round', join: 'round', alpha: 0.9 });
  }
}
