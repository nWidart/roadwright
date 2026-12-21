import type { Graphics } from 'pixi.js';
import { BRIDGE, INK, REFUSED, mix, roadColour, roadInk } from '../theme';
import { DECK, SHADOW_ALPHA, deckOf, drawPillars, levelOf, runs, shadowOf, stretches, surfaceAt } from './decks';
import { KERB, polyline, type Points } from './draw';
import { CENTRE, EDGE, LANE, SHOULDER, drawArrows, drawMarkings } from './roads';
import { sections } from './strips';

export const PLAN = 0x43d9ff;

export interface RoadPlan {
  line: Points;
  heights: Points;
  width: number;
  speed: number;
  shift: number;
  backward: number;
  shoulder: boolean;
  color: number;
  sidewalk?: boolean;
  strip?: boolean;
}

/** Read one road from preview_road_styles. A slip path follows the actual
 *  lane through its turns, so it has no unused half or separate shoulder. */
export function roadStyle(styles: Points, index: number) {
  const i = index * 4;
  return { speed: styles[i], shift: styles[i + 1], backward: styles[i + 2], shoulder: !!styles[i + 3] };
}

export function spanHeights(line: Points, start: number, end: number) {
  const count = line.length / 2;
  if (start === end) return new Array<number>(count).fill(start);
  const distances = [0];
  for (let i = 2; i < line.length; i += 2) {
    distances.push(distances.at(-1)! + Math.hypot(line[i] - line[i - 2], line[i + 1] - line[i - 1]));
  }
  const length = distances.at(-1)! || 1;
  return distances.map(d => start + (end - start) * d / length);
}

export function surfaceLine(road: RoadPlan) {
  if (!road.shift || road.strip) return road.line;
  return sections(road.line).flatMap(p => [p.x + p.nx * road.shift, p.y + p.ny * road.shift]);
}

/** Draw the same centre, lane, shoulder and edge paint as the finished road.
 *  Stop lines and turn arrows belong to the junction after placement. */
function paint(layer: Graphics, road: RoadPlan, line: number[], lane: number) {
  const { width, speed, backward, shoulder, strip } = road;
  const path = sections(line);
  if (path.length < 2) return;
  const offset = (distance: number) => path.flatMap(p => [p.x + p.nx * distance, p.y + p.ny * distance]);
  const markings: number[] = [];
  const stripe = (kind: number, distance: number) => {
    markings.push(path.length, kind, speed, ...offset(distance));
  };
  if (!strip) {
    if (shoulder) stripe(SHOULDER, (lane - width) / 2);
    for (let i = shoulder ? 2 : 1; i < Math.round(width / lane); i++) {
      stripe(i === backward ? CENTRE : LANE, i * lane - width / 2);
    }
    if (Math.round(speed * 3.6) >= 90) {
      stripe(EDGE, 0.5 - width / 2);
      stripe(EDGE, width / 2 - 0.5);
    }
    drawMarkings(layer, markings, lane);
  }
  if (!backward) {
    // Use the middle lane, or the lane just right of centre on even widths.
    const arrows = strip ? line : offset(Math.round(width / lane) % 2 ? 0 : lane / 2);
    drawArrows(layer, [arrows.length / 2, ...arrows], roadInk(speed), 0.95);
  }
}

/** Draw lower roads first. Keep each level's outlines below all its surfaces
 *  so a grid or a junction reads as one continuous piece of pavement. */
export function drawRoadPlans(layers: Graphics[], roads: RoadPlan[], lane: number, pixel: number,
  lift?: [number, number], markings?: Graphics) {
  const highest = layers.length - 1;
  const lines = roads.map(road => {
    const line = surfaceLine(road);
    const points: number[] = [];
    let low = highest, high = 0;
    for (let i = 0; i < line.length; i += 2) {
      const height = road.heights[i / 2] ?? 0;
      low = Math.min(low, height);
      high = Math.max(high, height);
      points.push(line[i], line[i + 1], height);
    }
    // Cast the whole shadow before painting the ramp. Otherwise the higher
    // half paints a dark bar over the lower half where the two meet.
    const bottom = levelOf(low, highest), top = levelOf(high, highest);
    if (top && points.length >= 6) {
      const shadow = layers[bottom];
      polyline(shadow, shadowOf(points));
      shadow.stroke({ width: road.width + 2 * (DECK + KERB), color: INK, alpha: SHADOW_ALPHA, join: 'round' });
    }
    if (lift) {
      for (let i = 0; i < points.length; i += 3) {
        points[i] += lift[0] * points[i + 2];
        points[i + 1] += lift[1] * points[i + 2];
      }
    }
    return { road, points, bottom, top };
  });
  layers.forEach((layer, level) => {
    const spans = lines.flatMap(({ road, points, bottom, top }) => {
      if (level < bottom || level > top || points.length < 6) return [];
      const paths = bottom === top ? [points] : stretches(points, level, highest);
      return paths.map(path => ({ road, path }));
    });
    if (!spans.length) return;
    if (level && !lift) {
      drawPillars(layer, spans.map(({ road, path }) => ({ width: road.width, stretches: [path] })));
    }
    const pieces = spans.flatMap(({ road, path }) => runs(path).map(run => ({ road, ...run })));
    const rim = Math.max(0.35, 2.2 * pixel);
    for (const { road, points, height } of pieces) {
      const edge = level ? deckOf(height) : 0;
      const stroke = (extra: number, color: number) => {
        polyline(layer, points);
        layer.stroke({ width: road.width + 2 * extra, color, join: 'round' });
      };
      stroke(edge + KERB + rim, INK);
      stroke(edge + KERB + rim * 0.6, road.color);
      if (edge) stroke(edge, BRIDGE);
      stroke(KERB * 0.6, INK);
    }
    for (const { road, points, height } of pieces) {
      const base = surfaceAt(roadColour(road.speed), height);
      const color = road.color === REFUSED ? mix(base, REFUSED, 0.55) : base;
      polyline(layer, points);
      layer.stroke({ width: road.width, color, join: 'round' });
    }
    for (const { road, path } of spans) paint(markings ?? layer, road, path.filter((_, i) => i % 3 !== 2), lane);
  });
}
