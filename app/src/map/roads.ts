import type { Graphics } from 'pixi.js';
import { BUS_DASH, DASH, KERB, LANE_DASH, SOLID_LINE, dashes, eachLine, polyline, walk, type Points } from './draw';
import { BRIDGE, INK, PAPER, SHOULDER_SHADE, roadInk } from '../theme';

/** Fade in a wider outline when the usual kerb drops below half a pixel.
 *  Both outlines are drawn at edit time so zooming needs no new paths. */
export function outlineAlpha(zoom: number): number {
  return Math.min(1, Math.max(0, (0.9 - zoom) / 0.6));
}

/** Width of that wider outline along each side of a road, m. */
export const FAR_KERB = 3 * KERB;

/** How far the deck of a bridge reaches beyond each side of its road, m. */
const DECK = 1.8;

/** The decks of bridges, to go under their roads. */
export function drawBridges(layer: Graphics, bridges: Float32Array, mode: 'preview' | 'built' = 'preview') {
  if (bridges.length === 0) return;
  // A low deck casts a narrow shadow on the water even at ground level.
  const fields = mode === 'built' ? 2 : 1;
  if (mode === 'built') {
    eachLine(bridges, 2, (from, to, at) => {
      layer.moveTo(bridges[from] + 1.65, bridges[from + 1] + 0.95);
      for (let i = from + 2; i < to; i += 2) layer.lineTo(bridges[i] + 1.65, bridges[i + 1] + 0.95);
      layer.stroke({ width: bridges[at + 1] + 2 * (DECK + KERB), color: INK, alpha: 0.22, join: 'round' });
    });
  }
  for (const [extra, color] of [
    [DECK + KERB, INK],
    [DECK, BRIDGE],
  ]) {
    eachLine(bridges, fields, (from, to, at) => {
      polyline(layer, bridges, from, to);
      layer.stroke({ width: bridges[at + 1] + 2 * extra, color, join: 'round' });
    });
  }
  // Posts along both rails.
  eachLine(bridges, fields, (from, to, at) => {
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

/** Construction previews keep frequent arrows so even short plans read clearly. */
const ARROW_EVERY = 24;
const ARROW_FIRST = 8;

/** Arrows along each lane in `lanes`, laid out as the simulation lays out
 *  lanes, pointing the way traffic drives it. */
export function drawArrows(layer: Graphics, lanes: Points, color: number, alpha: number) {
  eachLine(lanes, 0, (from, to) => traceArrows(layer, lanes, from, to));
  layer.fill({ color, alpha });
}

function traceArrows(layer: Graphics, lanes: Points, from: number, to: number) {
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
}

// The kinds of paint in Sim.markings. Draw broad shading before the lines.
export const CENTRE = 0;
const STOP = 1;
export const LANE = 2;
const SOLID = 3;
export const SHOULDER = 5;
export const EDGE = 6;
const BUS = 7;
const BUS_INK = 8;

/** The same paint on the ground and on a deck. Group the paths so a town
 *  full of lanes needs only one stroke per kind and colour. */
export function drawMarkings(layer: Graphics, lines: Points, laneWidth: number) {
  const dark: [number, number][][] = [];
  const light: [number, number][][] = [];
  eachLine(lines, 2, (from, to, at) => {
    const kind = lines[at + 1];
    const groups = roadInk(lines[at + 2]) === PAPER ? light : dark;
    (groups[kind] ??= []).push([from, to]);
  });
  for (const kind of [SHOULDER, BUS, BUS_INK, EDGE, CENTRE, LANE, SOLID, STOP]) {
    for (const groups of [dark, light]) {
      const paths = groups[kind];
      if (!paths) continue;
      const white = groups === light;
      const color = white ? PAPER : INK;
      for (const [from, to] of paths) {
        if (kind === CENTRE) dashes(layer, lines, DASH[0], DASH[1], from, to);
        else if (kind === LANE) dashes(layer, lines, LANE_DASH[0], LANE_DASH[1], from, to);
        else if (kind === BUS) dashes(layer, lines, BUS_DASH[0], BUS_DASH[1], from, to);
        else polyline(layer, lines, from, to);
      }
      switch (kind) {
        case BUS: layer.stroke({ width: 0.48, color, alpha: 0.61 }); break;
        case BUS_INK: layer.stroke({ width: 0.34, color, alpha: 0.76, join: 'round', cap: 'round' }); break;
        case SHOULDER: layer.stroke({ width: laneWidth, color: INK, alpha: SHOULDER_SHADE, join: 'round' }); break;
        case EDGE: layer.stroke({ width: 0.34, color, alpha: white ? 0.94 : 0.68, join: 'round' }); break;
        case CENTRE: layer.stroke({ width: 0.43, color, alpha: 0.62 }); break;
        case LANE: layer.stroke({ width: 0.3, color, alpha: white ? 0.85 : 0.46 }); break;
        case SOLID: layer.stroke({ width: 0.3, color, alpha: white ? 0.94 : SOLID_LINE }); break;
        case STOP: layer.stroke({ width: 0.45, color, alpha: white ? 1 : 0.6 }); break;
      }
    }
  }
}
