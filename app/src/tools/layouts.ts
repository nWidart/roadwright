// The layouts tool: ready-made pieces of road, put down in one click. Each
// one cuts the roads where it goes and joins them to itself. There are
// roundabouts of three sizes, and junctions with turn lanes: put on a
// junction, those give it turn lanes; put on a road, they build roads
// across it first. Highway interchanges come next.

import type { Graphics } from 'pixi.js';
import { drawRoad, eachLine, polyline } from '../map/draw';
import { shapeIcon } from '../icons';
import { priced } from '../progress/pay';
import type { Sim } from '../pkg/sim_wasm.js';
import type { SoundName } from '../sound';
import type { Item } from './strip';
import { BUILDABLE, INK, MEETS, REFUSED, STREET, hex, mix } from '../theme';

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

/** How many of the buttons are roundabouts: those after them are junctions
 *  with turn lanes. */
const ROUNDABOUTS = 3;

/** The buttons of the layouts tool, for the options strip, in one row. The
 *  value of a roundabout is the number of its size in the simulation, and
 *  that of a junction with turn lanes `ROUNDABOUTS` more than the number of
 *  its shape. */
export const LAYOUT_ITEMS: Item[] = [
  { value: '0', name: 'Small roundabout', icon: roundaboutIcon(6, 1), stat: 'A tight ring of one lane, for streets', key: '1' },
  { value: '1', name: 'Roundabout', icon: roundaboutIcon(9, 1), stat: 'A ring of one lane: roads coming in yield to it', key: '2' },
  { value: '2', name: 'Two-lane roundabout', icon: roundaboutIcon(10, 2), stat: 'A wide ring of two lanes, for busy roads', key: '3' },
  {
    value: '3',
    name: 'Crossroads with turn lanes',
    icon: turnLanesIcon(true),
    stat: 'A lane to wait in for each left turn: on a junction, or across a road',
    key: '4',
  },
  {
    value: '4',
    name: 'T-junction with turn lanes',
    icon: turnLanesIcon(false),
    stat: 'A road off to the side of the pointer, with lanes to wait in to turn left',
    key: '5',
  },
];

/** The City Level at which the layout of button `value` unlocks, or 0 if it
 *  can be built from the start. */
export function layoutUnlocksAt(sim: Sim, value: number): number {
  return value < ROUNDABOUTS ? sim.roundabout_unlocks_at(value) : 0;
}

export class LayoutTool {
  static readonly HELP = 'Click a junction or a road to put the piece there. A roundabout can go on open ground too.';

  constructor(
    private sim: Sim,
    private report: (message: string, sound?: SoundName) => void,
  ) {}

  /** Draws the layout of button `value` where a click at `x`, `y` on the
   *  map would build it. Returns the chips to show beside the pointer, and
   *  whether they say why it cannot be built. */
  preview(layer: Graphics, value: number, x: number, y: number, reach: number, pixel: number): [string[], boolean] {
    if (value >= ROUNDABOUTS) return this.previewTurnLanes(layer, value - ROUNDABOUTS, x, y, reach);
    return this.previewRoundabout(layer, value, x, y, reach, pixel);
  }

  /** Builds the layout of button `value` where a click at `x`, `y` on the
   *  map asks. */
  click(value: number, x: number, y: number, reach: number) {
    if (value >= ROUNDABOUTS) {
      const shape = value - ROUNDABOUTS;
      const built = this.sim.turn_lanes_build(x, y, reach, shape);
      const said = built ? 'Turn lanes built' : this.sim.turn_lanes_preview(x, y, reach, shape).split('\t')[1];
      this.report(said, built ? 'roadBuilt' : 'refused');
      return;
    }
    const built = this.sim.roundabout_build(x, y, reach, value);
    const said = built ? 'Roundabout built' : this.sim.roundabout_preview(x, y, reach, value).split('\t')[5];
    this.report(said, built ? 'roadBuilt' : 'refused');
  }

  /** The roads and turn lanes of the junction of `shape` where a click
   *  would build it: each new piece of road, with its turn lanes picked
   *  out over them. */
  private previewTurnLanes(layer: Graphics, shape: number, x: number, y: number, reach: number): [string[], boolean] {
    const [ok, note, cost] = this.sim.turn_lanes_preview(x, y, reach, shape).split('\t');
    const buildable = ok === '1';
    const color = buildable ? BUILDABLE : REFUSED;
    const widths = this.sim.turn_lanes_widths();
    drawRoad(layer, this.sim.turn_lanes_roads(), (road) => widths[road], mix(color, INK, 0.45), mix(color, 0xffffff, 0.45), true);
    const lanes = this.sim.turn_lanes_lanes();
    eachLine(lanes, 0, (from, to) => polyline(layer, lanes, from, to));
    layer.stroke({ width: TURN_LANE_WIDTH, color: MEETS, cap: 'round', join: 'round' });
    return buildable ? [priced(note.split(' · '), Number(cost)), false] : [[note], true];
  }

  /** The roundabout of `size` where a click would build it. */
  private previewRoundabout(layer: Graphics, size: number, x: number, y: number, reach: number, pixel: number): [string[], boolean] {
    const [centreX, centreY, radius, across, ok, note, cost, ...meets] = this.sim
      .roundabout_preview(x, y, reach, size)
      .split('\t');
    const buildable = ok === '1';
    const color = buildable ? BUILDABLE : REFUSED;
    const [cx, cy, r, width] = [centreX, centreY, radius, across].map(Number);
    layer.circle(cx, cy, r);
    layer.stroke({ width: width + 1.1, color: mix(color, INK, 0.45) });
    layer.circle(cx, cy, r);
    layer.stroke({ width, color: mix(color, 0xffffff, 0.45) });
    // A dot where each road would meet the ring.
    for (let at = 0; at < meets.length; at += 2) {
      layer.circle(Number(meets[at]), Number(meets[at + 1]), MEET_PX * pixel);
      layer.fill({ color: buildable ? MEETS : 0xffffff }).stroke({ width: 2.5 * pixel, color: INK });
    }
    return buildable ? [priced(note.split(' · '), Number(cost)), false] : [[note], true];
  }
}
