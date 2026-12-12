import { Graphics } from 'pixi.js';
import { KERB, eachLine, polyline, walk, type Points } from './draw';
import { BRIDGE, INK } from '../theme';

/** How far the deck of a bridge reaches beyond each side of its road, m. */
const DECK = 1.8;

/** The decks of bridges, to go under their roads. */
export function drawBridges(layer: Graphics, bridges: Float32Array) {
  if (bridges.length === 0) return;
  for (const [extra, color] of [
    [DECK + KERB, INK],
    [DECK, BRIDGE],
  ]) {
    eachLine(bridges, 1, (from, to, at) => {
      polyline(layer, bridges, from, to);
      layer.stroke({ width: bridges[at + 1] + 2 * extra, color, join: 'round' });
    });
  }
  // Posts along both rails.
  eachLine(bridges, 1, (from, to, at) => {
    const rail = bridges[at + 1] / 2 + KERB + (DECK - KERB) / 2;
    walk(
      bridges,
      1.5,
      4,
      (x, y, alongX, alongY) => {
        layer.circle(x - alongY * rail, y + alongX * rail, 0.38);
        layer.circle(x + alongY * rail, y - alongX * rail, 0.38);
      },
      from,
      to,
    );
  });
  layer.fill({ color: INK });
}

/** How far apart the arrows along a one-way street are, m, and how far the
 *  first is from its start. */
const ARROW_EVERY = 24;
const ARROW_FIRST = 8;

/** Arrows along each lane in `lanes`, laid out as the simulation lays out
 *  lanes, pointing the way traffic drives it. */
export function drawArrows(layer: Graphics, lanes: Points, color: number, alpha: number) {
  eachLine(lanes, 0, (from, to) => {
    walk(
      lanes,
      ARROW_FIRST,
      ARROW_EVERY,
      (x, y, alongX, alongY) => {
        // A shaft and a head, 4.5 m long, pointing along the lane.
        const point = (along: number, across: number) => [
          x + alongX * along - alongY * across,
          y + alongY * along + alongX * across,
        ];
        layer.poly([
          ...point(-2.2, -0.3),
          ...point(0.6, -0.3),
          ...point(0.6, -0.9),
          ...point(2.3, 0),
          ...point(0.6, 0.9),
          ...point(0.6, 0.3),
          ...point(-2.2, 0.3),
        ]);
      },
      from,
      to,
    );
  });
  layer.fill({ color, alpha });
}
