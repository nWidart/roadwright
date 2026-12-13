import { Container, Graphics } from 'pixi.js';
import { mapBadge } from '../map/badge';
import { INK } from '../theme';
import { colourOf, ink } from './manager';

export type Stop = [number, number];
export interface Station {
  id: number;
  name: string;
  pos: Stop;
  transfers: number;
  lines: Line[];
  waiting: number;
}

export interface Plan {
  paths: Stop[][];
  times: number[];
  problem: string | null;
  residents: number[];
  jobs: number[];
  demand: number;
  connections: number;
  seconds: number;
  reach: number;
}

export interface Line {
  id: number;
  name: string;
  colour: number | null;
  paused: boolean;
  broken: boolean;
  boarded: number;
  stops: Stop[];
  buses: {pos: Stop; load: number; next: number; at: number; moving: boolean}[];
  seats: number;
  interval: number;
  waiting: number[];
  completed: number;
  missed: number;
}

export function nearRoute(point: Stop, plan: Plan, reach: number) {
  return plan.paths.some(path => path.some(([x, y], i) => {
    if (!i) return false;
    const dx = path[i - 1][0] - x;
    const dy = path[i - 1][1] - y;
    const u = point[0] - x;
    const v = point[1] - y;
    const t = Math.max(0, Math.min(1, (u * dx + v * dy) / (dx * dx + dy * dy || 1)));
    return Math.hypot(u - t * dx, v - t * dy) <= reach;
  }));
}

const WHITE = 0xffffff;

export function busMap(map: Container) {
  const layer = map.addChild(new Container());
  let colour = ink(0);
  const route = layer.addChild(new Graphics());
  const ghost = layer.addChild(new Graphics());
  const numbers: ReturnType<typeof mapBadge>[] = [];
  layer.visible = false;

  function coverage(g: Graphics, pos: Stop, radius: number) {
    g.circle(...pos, radius).fill({ color: colour, alpha: 0.1 })
      .stroke({ color: colour, width: 1.5 / map.scale.x, alpha: 0.65 });
  }

  function hover(pos: Stop | null, reach: number) {
    ghost.clear();
    if (!pos) return;
    coverage(ghost, pos, reach);
    ghost.circle(...pos, 7 / map.scale.x).fill(WHITE).stroke({color: colour, width: 3 / map.scale.x});
  }

  function trace(plan: Plan, paint: string, active: boolean) {
    for (const casing of [true, false]) {
      for (const path of plan.paths) {
        if (!path.length) continue;
        route.moveTo(...path[0]);
        for (const point of path) route.lineTo(...point);
      }
      const width = (active ? 4 : 3) + (casing ? 3 : 0);
      if (plan.paths.length) route.stroke({
        color: casing ? WHITE : paint, width: width / map.scale.x,
        alpha: active ? 1 : 0.6, cap: 'round', join: 'round',
      });
    }
  }

  function draw(stops: Stop[], plan: Plan, paint: string, others: Line[], routes: Map<number, Plan>,
    stations: Map<string, Station>, live?: Line, focus?: Station) {
    route.clear();
    colour = paint;
    const px = 1 / map.scale.x;
    for (const line of others) {
      const other = routes.get(line.id);
      if (!other) continue;
      const tint = ink(colourOf(line));
      trace(other, tint, false);
    }
    for (const { badge } of numbers) badge.visible = false;
    for (const station of stations.values()) {
      const {pos, lines} = station;
      if (live && !lines.some(l => others.includes(l))) continue;
      const tint = lines.length === 1 ? ink(colourOf(lines[0])) : INK;
      const shared = lines.length > 1;
      route.circle(...pos, (shared ? 9 : 6) * px).fill(WHITE).stroke({color: tint, width: 2 * px});
      if (lines.length) route.circle(...pos, 3 * px).fill(tint);
    }
    if (focus) {
      coverage(route, focus.pos, plan.reach);
      route.circle(...focus.pos, 13 * px).stroke({color: INK, width: 3 * px});
      return;
    }
    if (!live) for (const pos of stops) coverage(route, pos, plan.reach);
    trace(plan, colour, true);
    stops.forEach(([x, y], i) => {
      const station = stations.get([x, y].toString());
      if (!numbers[i]) {
        const number = mapBadge(map, {
          text: String(i + 1), style: {fontFamily: 'sans-serif', fontWeight: 'bold', fontSize: 12, fill: WHITE},
          resolution: 2,
        });
        layer.addChild(number.badge);
        numbers.push(number);
      }
      const { badge, circle } = numbers[i];
      badge.visible = true;
      badge.position.set(x, y);
      circle.clear();
      if (station?.lines.some(l => others.includes(l))) {
        circle.circle(0, 0, 15).fill(WHITE).stroke({color: INK, width: 2});
      }
      circle.circle(0, 0, 11).fill(plan.problem ? INK : colour).stroke({color: WHITE, width: 2});
    });
    for (const bus of live?.buses ?? []) {
      if (!bus.moving) continue;
      const [x, y] = bus.pos;
      route.moveTo(x, y).lineTo(x, y - 15 * px).stroke({color: INK, width: 2 * px})
        .roundRect(x - 10 * px, y - 26 * px, 20 * px, 13 * px, 4 * px)
        .fill(0xffd84d).stroke({color: INK, width: 2 * px});
      for (const dx of [-7, -2, 3]) route.rect(x + dx * px, y - 23 * px, 4 * px, 5 * px).fill(INK);
    }
  }

  return { layer, draw, hover };
}
