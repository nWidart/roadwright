// A drawing of one junction from above, with its lanes and the
// connections through it, that the lanes panel and the traffic lights
// dialog share.

import { lane_width, type Sim } from '../pkg/sim_wasm.js';
import { capital } from '../dom';
import { svgElement } from '../icons';
import { INK, LOTS, STREET, hex } from '../theme';

/** A lane at a junction, as `junction_schematic` lays it out: x, y where it
 *  meets the junction, from the node, the way its traffic goes, its road,
 *  and its place across the road from the kerb out, of `count`. */
export type Lane = {
  lane: number;
  coming: boolean;
  x: number;
  y: number;
  dx: number;
  dy: number;
  road: number;
  across: number;
  count: number;
};
export type Link = [entry: number, exit: number];

/** The points of the compass, from east round by south, as y goes down. */
const COMPASS = ['east', 'south-east', 'south', 'south-west', 'west', 'north-west', 'north', 'north-east'];

/** The point of the compass that `x`, `y` points to. */
function compass(x: number, y: number): string {
  return COMPASS[(Math.round(Math.atan2(y, x) / (Math.PI / 4)) + 8) % 8];
}

/** The name of a lane by where it is across its road: "the left lane". */
export function laneName({ across, count }: Lane): string {
  // The kerb is on the right, so the lane by it is the right lane.
  const fromLeft = count - 1 - across;
  if (count === 2) return ['the left lane', 'the right lane'][fromLeft];
  if (count === 3) return ['the left lane', 'the middle lane', 'the right lane'][fromLeft];
  return count > 3 ? `lane ${fromLeft + 1} from the left` : 'the lane';
}

/** The name of a lane in: "The left lane from the south". */
export function entryName(lane: Lane): string {
  return capital(`${laneName(lane)} from the ${compass(lane.x, lane.y)}`);
}

/** Calls `act` on a click, and on Enter or the space bar. */
export function pressable(target: Element, act: () => void) {
  target.addEventListener('click', (event) => {
    event.stopPropagation();
    act();
  });
  target.addEventListener('keydown', (event) => {
    const key = (event as KeyboardEvent).key;
    if (key !== 'Enter' && key !== ' ') return;
    event.preventDefault();
    act();
  });
}

/** The colour of the connections from each lane in, in turn. */
const LANE_COLORS = ['#e0475b', '#2f80ed', '#f2994a', '#27ae60', '#9b51e0', '#00a8a8', '#d4a017', '#eb5fa8'];
/** How far each road is drawn out from where it meets the junction, m. */
const STUB = 9;
/** The least distance from the middle of the drawing to where each road
 *  meets the junction, m. */
const MIDDLE = 10;
/** The least room between two roads where they meet the junction, m. */
const ROADS_APART = 2;

/** The lanes and connections of a junction, empty if it is gone. */
export function readJunction(sim: Sim, node: number): { lanes: Lane[]; links: Link[] } {
  const values = sim.junction_schematic(node);
  const lanes: Lane[] = [];
  for (let at = 0; at < values.length; at += 9) {
    const [lane, coming, x, y, dx, dy, road, across, count] = values.subarray(at, at + 9);
    lanes.push({ lane, coming: coming === 1, x, y, dx, dy, road, across, count });
  }
  const pairs = sim.junction_links(node);
  const links: Link[] = [];
  for (let at = 0; at < pairs.length; at += 2) links.push([pairs[at], pairs[at + 1]]);
  return { lanes, links };
}

/** The lanes laid out as a diagram, not to scale: each road keeps the way
 *  it leaves the junction, unless it would overlap the road beside it,
 *  and meets the junction on a ring round the middle, its lanes side by
 *  side, the lanes out on the right of its traffic. Drawn to scale, the
 *  lanes in and out of a road that forks off another meet at nearly one
 *  point, and the connections between them cannot be seen or clicked. */
export function layOut(lanes: Lane[]): Lane[] {
  const width = lane_width();
  const roads = new Map<number, Lane[]>();
  for (const lane of lanes) roads.set(lane.road, [...(roads.get(lane.road) ?? []), lane]);
  const laid = [...roads.values()].map((its) => {
    // The way the road leaves the junction: against the traffic coming
    // in, with the traffic going out.
    const [x, y] = its.reduce(([x, y], lane) => (lane.coming ? [x - lane.dx, y - lane.dy] : [x + lane.dx, y + lane.dy]), [0, 0]);
    return { lanes: its, angle: Math.atan2(y, x), half: (its.length * width) / 2 };
  });
  laid.sort((a, b) => a.angle - b.angle);
  // The ring is big enough for every road side by side with room between.
  const around = laid.reduce((sum, road) => sum + 2 * road.half + ROADS_APART, 0);
  const radius = Math.max(MIDDLE, (1.2 * around) / (2 * Math.PI));
  // Roads too close to the next are pushed apart, both by half of what is
  // wanting, a few times over.
  for (let pass = 0; pass < 40 && laid.length > 1; pass++) {
    for (let at = 0; at < laid.length; at++) {
      const [road, next] = [laid[at], laid[(at + 1) % laid.length]];
      const apart = (next.angle - road.angle + 2 * Math.PI) % (2 * Math.PI);
      const wanted = (road.half + next.half + ROADS_APART) / radius - apart;
      if (wanted <= 0) continue;
      road.angle -= wanted / 2;
      next.angle += wanted / 2;
    }
  }
  return laid.flatMap(({ lanes: its, angle }) => {
    const [ux, uy] = [Math.cos(angle), Math.sin(angle)];
    // Across the road, from the right of the traffic going out: the lanes
    // out from the kerb in, then the lanes in from the middle out.
    const out = its.filter((lane) => !lane.coming).sort((a, b) => a.across - b.across);
    const coming = its.filter((lane) => lane.coming).sort((a, b) => b.across - a.across);
    return [...out, ...coming].map((lane, at) => {
      const side = ((its.length - 1) / 2 - at) * width;
      const [dx, dy] = lane.coming ? [-ux, -uy] : [ux, uy];
      return { ...lane, x: radius * ux - side * uy, y: radius * uy + side * ux, dx, dy };
    });
  });
}

/** The points of the convex hull round `points`, in order. */
function hull(points: [number, number][]): [number, number][] {
  const sorted = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const cross = (o: number[], a: number[], b: number[]) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = (from: [number, number][]) => {
    const kept: [number, number][] = [];
    for (const point of from) {
      while (kept.length >= 2 && cross(kept[kept.length - 2], kept[kept.length - 1], point) <= 0) kept.pop();
      kept.push(point);
    }
    kept.pop();
    return kept;
  };
  return [...half(sorted), ...half([...sorted].reverse())];
}

/** A drawing of a junction from above, `size` px square: its lanes, and
 *  the connections through it, drawn by `link`. */
export class Schematic {
  readonly svg: SVGSVGElement;
  readonly scale: number;
  /** How wide a lane is drawn, px. */
  readonly laneWidth: number;
  private connections: SVGGElement;
  readonly dots: SVGGElement;
  /** The colour of the connections from each lane in. */
  private colors = new Map<number, string>();

  readonly lanes: Lane[];

  constructor(lanes: Lane[], size: number) {
    lanes = this.lanes = layOut(lanes);
    lanes.filter((lane) => lane.coming).forEach((lane, at) => this.colors.set(lane.lane, LANE_COLORS[at % LANE_COLORS.length]));
    const reach = Math.max(8, ...lanes.map((lane) => Math.hypot(lane.x, lane.y))) + STUB;
    this.scale = size / 2 / reach;
    const half = size / 2;
    this.svg = svgElement('svg', {
      viewBox: `${-half} ${-half} ${size} ${size}`,
      width: size,
      height: size,
      role: 'group',
    }) as SVGSVGElement;
    this.svg.append(svgElement('rect', { x: -half, y: -half, width: size, height: size, fill: hex(LOTS) }));
    const width = (this.laneWidth = lane_width() * this.scale);
    // Each lane as a strip from where it meets the junction out to the
    // edge, and the junction itself between them.
    const corners: [number, number][] = [];
    const roads = svgElement('g', {});
    for (const lane of lanes) {
      const [x, y] = this.at(lane.x, lane.y);
      const out = lane.coming ? -1 : 1;
      const [toX, toY] = [x + lane.dx * out * size, y + lane.dy * out * size];
      const [sideX, sideY] = [(-lane.dy * width) / 2, (lane.dx * width) / 2];
      corners.push([x + sideX, y + sideY], [x - sideX, y - sideY]);
      roads.append(
        svgElement('line', { x1: x, y1: y, x2: toX, y2: toY, stroke: hex(INK), 'stroke-width': width + 3 }),
      );
      roads.append(
        svgElement('line', { x1: x, y1: y, x2: toX, y2: toY, stroke: hex(STREET), 'stroke-width': width - 1 }),
      );
      // An arrow along the lane the way its traffic goes.
      const arrowAt = 0.55 * STUB * this.scale;
      const [ax, ay] = [x + lane.dx * out * arrowAt, y + lane.dy * out * arrowAt];
      const tip = Math.min(width * 0.35, 7);
      roads.append(
        svgElement('path', {
          d: `M${ax + lane.dx * tip} ${ay + lane.dy * tip} L${ax - lane.dx * tip + sideX * 0.5} ${ay - lane.dy * tip + sideY * 0.5} L${ax - lane.dx * tip - sideX * 0.5} ${ay - lane.dy * tip - sideY * 0.5}Z`,
          fill: hex(INK),
          opacity: 0.3,
        }),
      );
    }
    const points = hull(corners).map(([x, y]) => `${x},${y}`).join(' ');
    this.svg.append(svgElement('polygon', { points, fill: hex(STREET), stroke: hex(INK), 'stroke-width': 2 }));
    this.svg.append(roads);
    // The junction again over the ends of the lanes, without its outline.
    this.svg.append(svgElement('polygon', { points, fill: hex(STREET) }));
    this.connections = svgElement('g', { fill: 'none', 'stroke-linecap': 'round' }) as SVGGElement;
    this.dots = svgElement('g', {}) as SVGGElement;
    this.svg.append(this.connections, this.dots);
  }

  /** The point on the drawing of `x`, `y` m from the node. */
  at(x: number, y: number): [number, number] {
    return [x * this.scale, y * this.scale];
  }

  lane(id: number): Lane | undefined {
    return this.lanes.find((lane) => lane.lane === id);
  }

  /** The colour of the connections from lane `id`. */
  color(id: number): string {
    return this.colors.get(id) ?? LANE_COLORS[0];
  }

  /** The curve of a connection through the junction, as SVG path data. */
  curve(entry: number, exit: number): string {
    const [from, to] = [this.lane(entry)!, this.lane(exit)!];
    const [x0, y0] = this.at(from.x, from.y);
    const [x3, y3] = this.at(to.x, to.y);
    const reach = Math.hypot(x3 - x0, y3 - y0) / 3;
    const [x1, y1] = [x0 + from.dx * reach, y0 + from.dy * reach];
    const [x2, y2] = [x3 - to.dx * reach, y3 - to.dy * reach];
    return `M${x0} ${y0}C${x1} ${y1} ${x2} ${y2} ${x3} ${y3}`;
  }

  /** Draws a connection, with an arrowhead where it comes out. Returns the
   *  group it is drawn in. With `hit`, the group has a wide line under it
   *  that is not seen, easier to hit with the pointer. */
  link(entry: number, exit: number, color: string, width: number, attributes: Record<string, string | number> = {}, hit = false) {
    const to = this.lane(exit)!;
    const [x, y] = this.at(to.x, to.y);
    const tip = width * 1.8;
    const [sideX, sideY] = [-to.dy * tip * 0.7, to.dx * tip * 0.7];
    const group = svgElement('g', attributes);
    const curve = svgElement('path', { d: this.curve(entry, exit), stroke: color, 'stroke-width': width, class: 'curve' });
    const head = svgElement('path', {
      d: `M${x + to.dx * tip} ${y + to.dy * tip}L${x - to.dx * tip * 0.4 + sideX} ${y - to.dy * tip * 0.4 + sideY}L${x - to.dx * tip * 0.4 - sideX} ${y - to.dy * tip * 0.4 - sideY}Z`,
      fill: color,
      stroke: 'none',
      class: 'head',
    });
    if (hit) group.append(svgElement('path', { d: this.curve(entry, exit), stroke: 'transparent', 'stroke-width': 16 }));
    group.append(curve, head);
    this.connections.append(group);
    return group;
  }

  /** A dot on lane `id` in, just back from where it meets the junction,
   *  `radius` px across or less, to fit in the lane. */
  dot(id: number, fill: string, radius: number, attributes: Record<string, string | number> = {}) {
    radius = Math.min(radius, this.fits());
    const lane = this.lane(id)!;
    const [x, y] = this.at(lane.x - lane.dx * 1.2, lane.y - lane.dy * 1.2);
    const dot = svgElement('circle', { cx: x, cy: y, r: radius, fill, stroke: hex(INK), 'stroke-width': 2, ...attributes });
    this.dots.append(dot);
    return dot;
  }

  /** The most radius of a dot or a ring that fits in a lane, px. */
  fits(): number {
    return 0.42 * this.laneWidth;
  }

  /** The point `px` along lane `id` out from where it leaves the junction. */
  along(id: number, px: number): [number, number] {
    const lane = this.lane(id)!;
    const [x, y] = this.at(lane.x, lane.y);
    return [x + lane.dx * px, y + lane.dy * px];
  }
}
