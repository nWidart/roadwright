// Layouts share one strip. Each button names a tool and its shape in the sim.

import { interchanges, blockedRoads, drawConflicts } from './interchanges';
import type { Graphics } from 'pixi.js';
import { PLAN, roadStyle, type RoadPlan } from '../map/road-plans';
import type { Drawing } from './context';
import { eachLine, polyline } from '../map/draw';
import { shapeIcon } from '../icons';
import { priced } from '../progress/pay';
import { options, shortcuts } from '../keys';
import type { Sim } from '../pkg/sim_wasm.js';
import type { SoundName } from '../sound';
import type { Item } from './strip';
import { INK, MEETS, REFUSED, STREET, hex } from '../theme';

/** The dot where a road meets the ring of a roundabout, px. */
const MEET_PX = 6;
/** How wide the stripe that picks out a turn lane is, m. */
const TURN_LANE_WIDTH = 2;

/** A roundabout for its button: a ring of `radius` with roads in from the
 *  four sides, and a dashed line between its lanes if it has two. */
function roundaboutIcon(radius: number, lanes: number) {
  const width = 2.5 * lanes;
  const ring = (attributes: Record<string, string | number>): [string, Record<string, string | number>] => [
    'circle',
    { cx: 16, cy: 16, r: radius, fill: 'none', ...attributes },
  ];
  const shapes = [ring({ 'stroke-width': width + 2.5, stroke: hex(INK) }), ring({ 'stroke-width': width, stroke: hex(STREET) })];
  if (lanes > 1) shapes.push(ring({ 'stroke-width': 0.8, stroke: hex(INK), 'stroke-dasharray': '2 2' }));
  const [near, far] = [16 - radius, 16 + radius];
  shapes.push(['path', { d: `M16 1V${near}M16 ${far}V31M1 16H${near}M${far} 16H31`, 'stroke-width': 4, stroke: hex(INK), fill: 'none' }]);
  return shapeIcon(...shapes);
}

/** A junction with turn lanes for its button: roads from the sides, and
 *  an arrow for the lane that turns left from the road coming up from the
 *  bottom. A crossroads if `cross`, else a T-junction. */
function turnLanesIcon(cross: boolean) {
  const roads = cross ? 'M16 1V31M1 16H31' : 'M1 12H31M16 12V31';
  const road = (width: number, color: number): [string, Record<string, string | number>] => [
    'path',
    { d: roads, 'stroke-width': width, stroke: hex(color), fill: 'none' },
  ];
  const arrow = cross ? 'M14.5 29V20.5H9M11 18.5L9 20.5L11 22.5' : 'M14.5 29V16.5H9M11 14.5L9 16.5L11 18.5';
  return shapeIcon(road(8, INK), road(5.5, STREET), [
    'path',
    { d: arrow, 'stroke-width': 1.5, stroke: hex(INK), fill: 'none', 'stroke-linecap': 'round', 'stroke-linejoin': 'round' },
  ]);
}

type Layout = Pick<Item, 'name' | 'icon' | 'stat'> & {
  kind: 'ring' | 'turn' | 'interchange';
  shape: number;
};

export const layouts: Layout[] = [
  { kind: 'ring', shape: 0, name: 'Small roundabout', icon: roundaboutIcon(6, 1), stat: 'A tight ring of one lane, for streets' },
  { kind: 'ring', shape: 1, name: 'Roundabout', icon: roundaboutIcon(9, 1), stat: 'A ring of one lane: roads coming in yield to it' },
  { kind: 'ring', shape: 2, name: 'Two-lane roundabout', icon: roundaboutIcon(10, 2), stat: 'A wide ring of two lanes, for busy roads' },
  {
    kind: 'turn', shape: 0, name: 'Crossroads with turn lanes', icon: turnLanesIcon(true),
    stat: 'Choose a junction or the middle of a road to add left turns',
  },
  {
    kind: 'turn', shape: 1, name: 'T-junction with turn lanes', icon: turnLanesIcon(false),
    stat: 'Choose a junction or point on the road, just off centre on the side you want',
  },
  ...interchanges.map((item, shape) => ({ ...item, kind: 'interchange' as const, shape })),
];

// The keys of the options: 1 to 9, then 0 for the tenth.
export const LAYOUT_ITEMS: Item[] = layouts.map((item, i) => ({
  ...item, value: String(i), key: options[i] && shortcuts[options[i]].key,
}));

export function isInterchange(value: number) {
  return layouts[value].kind === 'interchange';
}

export function layoutUnlocksAt(sim: Sim, value: number): number {
  const { kind, shape } = layouts[value];
  if (kind === 'interchange') return sim.interchange_unlocks_at();
  return kind === 'ring' ? sim.roundabout_unlocks_at(shape) : 0;
}

export class LayoutTool {
  static readonly HELP = 'Click a junction or a road to put the piece there. A roundabout can go on open ground too.';

  constructor(
    private sim: Sim,
    private drawing: Drawing,
    private report: (message: string, sound?: SoundName) => void,
  ) {}

  /** Draws the layout of button `value` where a click at `x`, `y` on the
   *  map would build it. Returns the chips to show beside the pointer, and
   *  whether they say why it cannot be built. */
  preview(layer: Graphics, value: number, x: number, y: number, angle: number, reach: number, pixel: number): [string[], boolean] {
    const { kind, shape, name } = layouts[value];
    if (kind === 'turn') return this.previewTurnLanes(layer, shape, x, y, reach);
    if (kind === 'ring') return this.previewRoundabout(layer, shape, x, y, reach, pixel);
    this.sim.interchange_preview(x, y, reach, shape, angle);
    const hits = this.sim.interchange_conflicts();
    this.drawing.paintLayout({ blocked: blockedRoads(hits) });
    drawConflicts(layer, hits, pixel);
    const note = this.sim.preview_note();
    if (this.sim.preview_buildable()) {
      const fit = note === 'On highway' ? 'On highway · Through lanes connected' : note + ' · Open ends · Aim at a highway to align';
      return [priced(this.sim, [name, fit], this.sim.preview_cost()), false];
    }
    const heading = this.sim.interchange_aligned() ? 'On highway' : `${(Math.round(angle * 180 / Math.PI) % 360 + 360) % 360}°`;
    if (note.includes('still locked')) {
      return [[name, `Preview only · Unlocks at City Level ${this.sim.interchange_unlocks_at()}`, heading], true];
    }
    return [[heading, note], true];
  }

  /** Builds the layout of button `value` where a click at `x`, `y` on the
   *  map asks. */
  click(value: number, x: number, y: number, angle: number, reach: number) {
    const { kind, shape, name } = layouts[value];
    if (kind === 'interchange') {
      const built = this.sim.interchange_build(x, y, reach, shape, angle);
      this.report(built ? name + ' built' : this.sim.preview_note(), built ? 'roadBuilt' : 'refused');
      return built;
    }
    if (kind === 'turn') {
      const built = this.sim.turn_lanes_build(x, y, reach, shape);
      const said = built ? 'Turn lanes built' : this.sim.turn_lanes_preview(x, y, reach, shape).split('\t')[1];
      this.report(said, built ? 'roadBuilt' : 'refused');
      return built;
    }
    const built = this.sim.roundabout_build(x, y, reach, shape);
    const said = built ? 'Roundabout built' : this.sim.roundabout_preview(x, y, reach, shape).split('\t')[5];
    this.report(said, built ? 'roadBuilt' : 'refused');
    return built;
  }

  /** The roads and turn lanes of the junction of `shape` where a click
   *  would build it: each new piece of road, with its turn lanes picked
   *  out over them. */
  private previewTurnLanes(layer: Graphics, shape: number, x: number, y: number, reach: number): [string[], boolean] {
    const [ok, note, cost] = this.sim.turn_lanes_preview(x, y, reach, shape).split('\t');
    const buildable = ok === '1';
    const color = buildable ? PLAN : REFUSED;
    const widths = this.sim.turn_lanes_widths();
    const styles = this.sim.turn_lanes_styles(), lines = this.sim.turn_lanes_roads();
    const roads: RoadPlan[] = [];
    eachLine(lines, 0, (a, b) => {
      const i = roads.length;
      roads.push({ line: lines.subarray(a, b), width: widths[i], heights: [], color, ...roadStyle(styles, i) });
    });
    this.drawing.paintPlans(roads);
    const lanes = this.sim.turn_lanes_lanes();
    eachLine(lanes, 0, (from, to) => polyline(layer, lanes, from, to));
    layer.stroke({ width: TURN_LANE_WIDTH, color: MEETS, cap: 'round', join: 'round' });
    return buildable ? [priced(this.sim, note.split(' · '), Number(cost)), false] : [[note], true];
  }

  /** The roundabout of `size` where a click would build it. */
  private previewRoundabout(layer: Graphics, size: number, x: number, y: number, reach: number, pixel: number): [string[], boolean] {
    const [centreX, centreY, radius, across, ok, note, cost, ...meets] = this.sim
      .roundabout_preview(x, y, reach, size)
      .split('\t');
    const buildable = ok === '1';
    const color = buildable ? PLAN : REFUSED;
    const [cx, cy, r, width] = [centreX, centreY, radius, across].map(Number);
    // The ring runs anticlockwise in map coordinates, where y grows down.
    const line = [];
    for (let i = 0; i <= 96; i++) {
      const angle = -i * Math.PI / 48;
      line.push(cx + r * Math.cos(angle), cy + r * Math.sin(angle));
    }
    this.drawing.paintPlans([{ line, width, heights: [], color, shift: 0, speed: 30 / 3.6,
      backward: 0, shoulder: size < 2, sidewalk: false }]);
    // A dot where each road would meet the ring.
    for (let at = 0; at < meets.length; at += 2) {
      layer.circle(Number(meets[at]), Number(meets[at + 1]), MEET_PX * pixel);
      layer.fill({ color: buildable ? MEETS : 0xffffff }).stroke({ width: 2.5 * pixel, color: INK });
    }
    return buildable ? [priced(this.sim, note.split(' · '), Number(cost)), false] : [[note], true];
  }
}
