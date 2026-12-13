import { Container, Graphics, Text } from 'pixi.js';
import { INK } from '../theme';

export type Stop = [number, number];
export interface Plan {
  paths: Stop[][];
  problem: string | null;
  residents: number[];
  jobs: number[];
  demand: number;
  seconds: number;
  reach: number;
}

export interface Line {
  id: number;
  stops: Stop[];
  buses: {pos: Stop; load: number; next: number; at: number; moving: boolean}[];
  seats: number;
  interval: number;
  waiting: number[];
  completed: number;
  missed: number;
}

const TEAL = 0x006e67;
const WHITE = 0xffffff;

export function busMap(map: Container) {
  const layer = map.addChild(new Container());
  const route = layer.addChild(new Graphics());
  const ghost = layer.addChild(new Graphics());
  const numbers: Text[] = [];
  layer.visible = false;

  function coverage(g: Graphics, pos: Stop, radius: number) {
    g.circle(...pos, radius).fill({ color: TEAL, alpha: 0.1 })
      .stroke({ color: TEAL, width: 1.5 / map.scale.x, alpha: 0.65 });
  }

  function hover(pos: Stop | null, reach: number) {
    ghost.clear();
    if (!pos) return;
    coverage(ghost, pos, reach);
    ghost.circle(...pos, 7 / map.scale.x).fill(WHITE).stroke({color: TEAL, width: 3 / map.scale.x});
  }

  function draw(stops: Stop[], plan: Plan, live?: Line) {
    route.clear();
    const px = 1 / map.scale.x;
    if (!live) for (const pos of stops) coverage(route, pos, plan.reach);
    for (const [width, color] of [[7, WHITE], [4, TEAL]]) {
      for (const path of plan.paths) {
        if (!path.length) continue;
        route.moveTo(...path[0]);
        for (const point of path) route.lineTo(...point);
      }
      if (plan.paths.length) route.stroke({ color, width: width * px, cap: 'round', join: 'round' });
    }
    for (const label of numbers) label.visible = false;
    stops.forEach(([x, y], i) => {
      route.circle(x, y, 11 * px).fill(plan.problem ? INK : TEAL).stroke({color: WHITE, width: 2 * px});
      if (!numbers[i]) {
        const label = layer.addChild(new Text({
          text: String(i + 1), style: {fontFamily: 'sans-serif', fontWeight: 'bold', fontSize: 24, fill: WHITE},
        }));
        label.anchor.set(0.5);
        numbers.push(label);
      }
      numbers[i].visible = true;
      numbers[i].position.set(x, y);
      numbers[i].scale.set(px / 2);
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
