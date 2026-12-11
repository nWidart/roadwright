// The junction tool: a click on a junction opens its lanes panel, where
// the player connects its lanes; or puts up traffic lights and opens their
// phases; stop and yield signs go on the roads into a junction; a road is
// marked as a priority road, or the mark taken off; and roundabouts. Also
// draws the lights and signs on the map.

import type { Graphics } from 'pixi.js';
import { priced } from './pay';
import type { Sim } from './pkg/sim_wasm.js';
import { svgElement, svgIcon } from './icons';
import { capital } from './dom';
import { polyline } from './draw';
import { JunctionPanel } from './junction-panel';
import { LightsDialog } from './lights-dialog';
import type { Item } from './strip';
import { BUILDABLE, INK, LAMPS, MEETS, REFUSED, STREET, hex, mix } from './theme';
import type { SoundName } from './sound';

/** What the junction tool puts up, by the value of its button. */
type Control = 'lanes' | 'lights' | 'stop' | 'yield' | 'roundabout' | 'priority';
const CONTROLS: Control[] = ['lanes', 'lights', 'stop', 'yield', 'roundabout', 'priority'];
/** The sign each of the sign buttons puts up, as the simulation numbers
 *  them. */
const SIGNS: Partial<Record<Control, number>> = { yield: 1, stop: 2 };
const SIGN_NAMES = ['', 'yield sign', 'stop sign'];

const STOP_RED = 0xd83a3a;
/** The yellow of the priority road sign (B9). */
const PRIORITY_YELLOW = 0xf2b705;
/** The kinds of control that `junction_controls` lays out. */
const LAMP_KINDS = [LAMPS.red, LAMPS.amber, LAMPS.green, LAMPS.green];
const PERMITTED = 3;
const YIELD = 4;
const STOP = 5;
const PRIORITY = 6;
/** Sizes on the map, m, and the least they are drawn on screen, px. */
const LAMP = 1;
const LAMP_PX = 2.5;
const SIGN = 1.5;
const SIGN_PX = 4;
/** Zoomed out further than this many metres to a pixel, lights and signs
 *  are not drawn. */
const FARTHEST = 1;
/** Width of the ring a roundabout's preview shows, m. */
const RING_WIDTH = 7;
/** How far round a junction the ring that marks it goes, m. */
const MARK = 13;
/** The dot where a road meets the ring of a roundabout, px. */
const MEET_PX = 6;

/** An icon from SVG shapes, each a tag and its attributes. */
const icon = (...shapes: [string, Record<string, string | number>][]) =>
  svgIcon(...shapes.map(([tag, attributes]) => svgElement(tag, attributes)));

const lightsIcon = () =>
  icon(
    ['rect', { x: 10, y: 2, width: 12, height: 28, rx: 4, fill: hex(INK), stroke: 'none' }],
    ...[LAMPS.red, LAMPS.amber, LAMPS.green].map(
      (color, at): [string, Record<string, string | number>] => [
        'circle',
        { cx: 16, cy: 8 + 8 * at, r: 2.8, fill: hex(color), stroke: 'none' },
      ],
    ),
  );
const octagon = (radius: number) =>
  Array.from({ length: 8 }, (_, at) => {
    const angle = Math.PI / 8 + (at * Math.PI) / 4;
    return `${16 + radius * Math.cos(angle)},${16 + radius * Math.sin(angle)}`;
  }).join(' ');
const diamond = (radius: number) => `16,${16 - radius} ${16 + radius},16 16,${16 + radius} ${16 - radius},16`;
const roundaboutIcon = () =>
  icon(
    ['circle', { cx: 16, cy: 16, r: 9, fill: 'none', 'stroke-width': 5, stroke: hex(INK) }],
    ['circle', { cx: 16, cy: 16, r: 9, fill: 'none', 'stroke-width': 2.5, stroke: hex(STREET) }],
    ['path', { d: 'M16 1v6M16 25v6M1 16h6M25 16h6', 'stroke-width': 4, stroke: hex(INK), fill: 'none' }],
    ['path', { d: 'M21.5 4.5 25 9.5l-6 .5', 'stroke-width': 2, stroke: hex(INK), fill: 'none' }],
  );

/** The buttons of the junction tool, for the options strip: signals and
 *  roundabouts. */
export const JUNCTION_GROUPS: Item[] = [
  { value: '0', name: 'Junctions', icon: lightsIcon(), stat: 'Lanes, traffic lights, signs and priority roads', key: 'J', steps: true },
  { value: '1', name: 'Roundabouts', icon: roundaboutIcon(), stat: 'A one-way ring round a junction', key: 'J', steps: true },
];
export const JUNCTION_ITEMS: (Item & { group: number })[] = [
  {
    value: '0',
    group: 0,
    name: 'Lanes',
    icon: icon(
      ['path', { d: 'M12 2v28M20 2v28M2 12h28M2 20h28', stroke: hex(INK), 'stroke-width': 2.5, fill: 'none' }],
      ['path', { d: 'M7 25C14 25 16 22 16 9', stroke: '#2f80ed', 'stroke-width': 3, fill: 'none' }],
      ['path', { d: 'M12 11 16 5l4 6z', fill: '#2f80ed', stroke: 'none' }],
    ),
    stat: 'Choose where each lane in can go',
    key: '1',
  },
  { value: '1', group: 0, name: 'Traffic lights', icon: lightsIcon(), stat: 'Put up lights and set their phases', key: '2' },
  {
    value: '2',
    group: 0,
    name: 'Stop sign',
    icon: icon(
      ['polygon', { points: octagon(13), fill: hex(STOP_RED), stroke: hex(INK), 'stroke-width': 1.5 }],
      ['polygon', { points: octagon(10.5), fill: 'none', stroke: '#fff', 'stroke-width': 1.5 }],
    ),
    stat: 'Drivers stop, then give way',
    key: '3',
  },
  {
    value: '3',
    group: 0,
    name: 'Yield sign',
    icon: icon(['path', { d: 'M3 6h26L16 29z', fill: '#fff', stroke: hex(STOP_RED), 'stroke-width': 4, 'stroke-linejoin': 'round' }]),
    stat: 'Drivers give way to roads without a sign',
    key: '4',
  },
  { value: '4', group: 1, name: 'Roundabout', icon: roundaboutIcon(), stat: 'Roads coming in yield to the ring', key: '1' },
  {
    value: '5',
    group: 0,
    name: 'Priority road',
    icon: icon(
      ['polygon', { points: diamond(14), fill: '#fff', stroke: hex(INK), 'stroke-width': 1.5 }],
      ['polygon', { points: diamond(9), fill: hex(PRIORITY_YELLOW), stroke: 'none' }],
    ),
    stat: 'Roads that cross it give way, as if they had a yield sign',
    key: '5',
  },
];

const HELP: Record<Control, string> = {
  lanes: 'Click a junction to choose where each of its lanes in can go.',
  lights: 'Click a junction to put up traffic lights, or to change the lights there.',
  stop: 'Click a road close to a junction to put up a stop sign there, or to take it down.',
  yield: 'Click a road close to a junction to put up a yield sign there, or to take it down.',
  roundabout: 'Click a junction, a road or open ground to build a roundabout there.',
  priority: 'Click a road to make it a priority road from end to end, or to take the mark off. Roads that cross it give way.',
};

/** A ring or dot on the map that keeps a least size on screen. */
function ring(layer: Graphics, x: number, y: number, radius: number, pixel: number, color: number) {
  layer.circle(x, y, radius);
  layer.stroke({ width: 6 * pixel, color: INK });
  layer.circle(x, y, radius);
  layer.stroke({ width: 3 * pixel, color });
}

/** One light or sign, as `junction_controls` lays it out. */
function drawControl(layer: Graphics, kind: number, x: number, y: number, facing: number, pixel: number, alpha = 1) {
  const outline = { width: Math.max(0.15, 1.2 * pixel), color: INK, alpha };
  if (kind < YIELD) {
    // A lamp just short of the stop line.
    const size = Math.max(LAMP, LAMP_PX * pixel);
    const [lampX, lampY] = [x - Math.cos(facing) * size * 1.6, y - Math.sin(facing) * size * 1.6];
    layer.circle(lampX, lampY, size).fill({ color: LAMP_KINDS[kind], alpha }).stroke(outline);
    if (kind === PERMITTED) layer.circle(lampX, lampY, size * 0.4).fill({ color: 0xffffff, alpha });
    return;
  }
  const size = Math.max(SIGN, SIGN_PX * pixel);
  if (kind === PRIORITY) {
    // A yellow diamond with a white rim, a corner the way traffic goes.
    const corners = (radius: number) =>
      [0, 1, 2, 3].flatMap((at) => [x + radius * Math.cos(facing + (at * Math.PI) / 2), y + radius * Math.sin(facing + (at * Math.PI) / 2)]);
    layer.poly(corners(size)).fill({ color: 0xffffff, alpha }).stroke(outline);
    layer.poly(corners(size * 0.62)).fill({ color: PRIORITY_YELLOW, alpha });
    return;
  }
  if (kind === STOP) {
    const corners = Array.from({ length: 8 }, (_, at) => {
      const angle = facing + Math.PI / 8 + (at * Math.PI) / 4;
      return [x + size * Math.cos(angle), y + size * Math.sin(angle)];
    }).flat();
    layer.poly(corners).fill({ color: STOP_RED, alpha }).stroke(outline);
  } else {
    // A triangle with its point the way traffic goes.
    const corners = [0, (2 * Math.PI) / 3, (4 * Math.PI) / 3].flatMap((turn) => [
      x + size * Math.cos(facing + turn),
      y + size * Math.sin(facing + turn),
    ]);
    layer.poly(corners).fill({ color: 0xffffff, alpha }).stroke({ ...outline, color: STOP_RED, width: outline.width * 2 });
  }
}

export class JunctionTool {
  readonly panel: JunctionPanel;
  readonly lights: LightsDialog;

  constructor(
    private sim: Sim,
    private report: (message: string, sound?: SoundName) => void,
    private changed: () => void,
  ) {
    this.panel = new JunctionPanel(sim, report, changed);
    this.lights = new LightsDialog(sim, report, changed);
  }

  help(control: string): string {
    return HELP[CONTROLS[Number(control)]];
  }

  /** Shows the lanes panel of `node`, or puts it away with -1. */
  open(node: number) {
    this.panel.open(node);
  }

  /** The lanes panel is the Lanes button's: another puts it away. */
  chose(control: string) {
    if (CONTROLS[Number(control)] !== 'lanes') this.open(-1);
  }

  /** Brings the panel and the lights dialog up to date. */
  refresh() {
    this.panel.refresh();
    this.lights.refresh();
  }

  /** The junction at a point that can have lights, and if not, why not. */
  private lightsAt(x: number, y: number, reach: number): [node: number, why: string] {
    const node = this.sim.junction_at(x, y, reach);
    if (node < 0) return [-1, 'Point at a junction'];
    if (!this.sim.can_have_lights(node)) return [node, 'Traffic lights need three roads or more'];
    return [node, ''];
  }

  /** Draws what a click would do where the pointer is, at `x`, `y` on the
   *  map. Returns the chips to show beside the pointer, and whether they
   *  say why it cannot be done. */
  preview(layer: Graphics, control: string, x: number, y: number, reach: number, pixel: number): [string[], boolean] {
    const sim = this.sim;
    const kind = CONTROLS[Number(control)];
    if (kind === 'lanes') {
      const node = sim.junction_at(x, y, reach);
      if (node < 0) return [['Point at a junction'], false];
      const [nodeX, nodeY] = sim.node_position(node);
      ring(layer, nodeX, nodeY, MARK, pixel, BUILDABLE);
      return [[node === this.panel.node ? 'Open now' : 'Choose its lanes'], false];
    }
    if (kind === 'lights') {
      const [node, why] = this.lightsAt(x, y, reach);
      if (node < 0) return [[why], false];
      const [nodeX, nodeY] = sim.node_position(node);
      ring(layer, nodeX, nodeY, MARK, pixel, why ? REFUSED : BUILDABLE);
      if (why) return [[why], true];
      return [[sim.has_lights(node) ? 'Change the lights' : 'Put up traffic lights'], false];
    }
    if (kind === 'roundabout') {
      const [centreX, centreY, radius, ok, note, cost, ...meets] = sim.roundabout_preview(x, y, reach).split('\t');
      const buildable = ok === '1';
      const color = buildable ? BUILDABLE : REFUSED;
      const [cx, cy, r] = [centreX, centreY, radius].map(Number);
      layer.circle(cx, cy, r);
      layer.stroke({ width: RING_WIDTH + 1.1, color: mix(color, INK, 0.45) });
      layer.circle(cx, cy, r);
      layer.stroke({ width: RING_WIDTH, color: mix(color, 0xffffff, 0.45) });
      // A dot where each road would meet the ring.
      for (let at = 0; at < meets.length; at += 2) {
        layer.circle(Number(meets[at]), Number(meets[at + 1]), MEET_PX * pixel);
        layer.fill({ color: buildable ? MEETS : 0xffffff }).stroke({ width: 2.5 * pixel, color: INK });
      }
      return buildable ? [priced(note.split(' · '), Number(cost)), false] : [[note], true];
    }
    if (kind === 'priority') {
      const road = sim.road_at(x, y, reach);
      if (road < 0) return [['Point at a road'], false];
      const marked = sim.is_priority(road);
      for (const piece of sim.priority_road(road)) {
        polyline(layer, sim.road_line(piece));
        layer.stroke({ width: sim.road_width(piece), color: marked ? REFUSED : PRIORITY_YELLOW, alpha: 0.55, cap: 'round', join: 'round' });
      }
      return [[marked ? 'Take the priority road off' : 'Make it a priority road'], false];
    }
    const approach = sim.approach_at(x, y, reach);
    if (approach.length === 0) return [['Point at a road close to a junction'], false];
    const [node, road, wayX, wayY, facing, signX, signY] = approach;
    const [have, want] = [sim.sign_at(node, road), SIGNS[kind]!];
    drawControl(layer, want === 1 ? YIELD : STOP, signX, signY, facing, pixel, have === want ? 0.35 : 0.8);
    ring(layer, wayX, wayY, 4, pixel, have === want ? REFUSED : BUILDABLE);
    if (have === want) return [[`Take down the ${SIGN_NAMES[have]}`], false];
    if (have > 0) return [[`Change the ${SIGN_NAMES[have]} to a ${SIGN_NAMES[want]}`], false];
    return [[`Put up a ${SIGN_NAMES[want]}`], false];
  }

  /** Does what a click at `x`, `y` on the map asks. */
  click(control: string, x: number, y: number, reach: number) {
    const sim = this.sim;
    const kind = CONTROLS[Number(control)];
    if (kind === 'lanes') {
      const node = sim.junction_at(x, y, reach);
      if (node >= 0) this.open(node);
      return;
    }
    if (kind === 'lights') {
      const [node, why] = this.lightsAt(x, y, reach);
      if (node < 0) return;
      if (why) return this.report(why, 'refused');
      if (!sim.has_lights(node)) {
        sim.set_lights(node, true);
        this.report('Traffic lights put up', 'sign');
        this.changed();
      }
      this.lights.open(node);
      return;
    }
    if (kind === 'roundabout') {
      const built = sim.roundabout_build(x, y, reach);
      const said = built ? 'Roundabout built' : sim.roundabout_preview(x, y, reach).split('\t')[4];
      this.report(said, built ? 'roadBuilt' : 'refused');
      return;
    }
    if (kind === 'priority') {
      const road = sim.road_at(x, y, reach);
      if (road < 0) return;
      const marked = sim.is_priority(road);
      sim.set_priority_road(road, !marked);
      this.report(marked ? 'Priority road taken off' : 'Priority road marked', 'sign');
      this.refresh();
      return;
    }
    const approach = sim.approach_at(x, y, reach);
    if (approach.length === 0) return;
    const [node, road] = approach;
    const [have, want] = [sim.sign_at(node, road), SIGNS[kind]!];
    sim.set_sign(node, road, have === want ? 0 : want);
    this.report(have === want ? `${capital(SIGN_NAMES[have])} taken down` : `${capital(SIGN_NAMES[want])} put up`, 'sign');
    this.refresh();
  }

  /** Draws every light and sign, and marks the junction the panel shows. */
  draw(layer: Graphics, pixel: number) {
    layer.clear();
    if (this.panel.node >= 0) {
      const [x, y] = this.sim.node_position(this.panel.node);
      ring(layer, x, y, MARK, pixel, BUILDABLE);
    }
    if (pixel > FARTHEST) return;
    const controls = this.sim.junction_controls();
    for (let at = 0; at < controls.length; at += 4) {
      drawControl(layer, controls[at], controls[at + 1], controls[at + 2], controls[at + 3], pixel);
    }
  }
}
