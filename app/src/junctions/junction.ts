// The junction tool: a click on a junction opens its lanes panel, where
// the player connects its lanes; or puts up traffic lights and opens their
// phases; stop and yield signs go on the roads into a junction; and a road
// is marked as a priority road, or the mark taken off. Also draws the
// lights and signs on the map.

import type { Graphics } from 'pixi.js';
import type { Sim } from '../pkg/sim_wasm.js';
import { shapeIcon as icon } from '../icons';
import { capital } from '../dom';
import { BUS, LAMP_KINDS, PERMITTED, PRIORITY, PRIORITY_YELLOW, STOP, STOP_RED, YIELD, mount, signFace } from './signs';
import type { Bounds, View } from '../map/camera';
import { polyline } from '../map/draw';
import { JunctionPanel } from './junction-panel';
import { LightsDialog } from './lights-dialog';
import type { Item } from '../tools/strip';
import { BUILDABLE, INK, LAMPS, REFUSED, hex } from '../theme';
import type { SoundName } from '../sound';

/** What the junction tool puts up, by the value of its button. */
type Control = 'lanes' | 'lights' | 'stop' | 'yield' | 'priority';
const CONTROLS: Control[] = ['lanes', 'lights', 'stop', 'yield', 'priority'];
/** The sign each of the sign buttons puts up, as the simulation numbers
 *  them. */
const SIGNS: Partial<Record<Control, number>> = { yield: 1, stop: 2 };
const MOTORWAY_SIGNS = 'Motorway traffic has priority. Joining traffic yields.';
const SIGN_NAMES = ['', 'yield sign', 'stop sign'];

/** Sizes on the map, m, and the least they are drawn on screen, px. */
const LAMP = 1;
const LAMP_PX = 2.5;
const SIGN = 1.5;
const SIGN_PX = 4;
/** Zoomed out further than this many metres to a pixel, lights and signs
 *  are not drawn. */
const FARTHEST = 1;
/** How far round a junction the ring that marks it goes, m. */
const MARK = 13;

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

/** The buttons of the junction tool, for the options strip, in one row. */
export const JUNCTION_ITEMS: Item[] = [
  {
    value: '0',
    name: 'Lanes',
    icon: icon(
      ['path', { d: 'M12 2v28M20 2v28M2 12h28M2 20h28', stroke: hex(INK), 'stroke-width': 2.5, fill: 'none' }],
      ['path', { d: 'M7 25C14 25 16 22 16 9', stroke: '#2f80ed', 'stroke-width': 3, fill: 'none' }],
      ['path', { d: 'M12 11 16 5l4 6z', fill: '#2f80ed', stroke: 'none' }],
    ),
    stat: 'Choose where each lane in can go',
    key: '1',
  },
  { value: '1', name: 'Traffic lights', icon: lightsIcon(), stat: 'Put up lights and set their phases', key: '2' },
  {
    value: '2',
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
    name: 'Yield sign',
    icon: icon(['path', { d: 'M3 6h26L16 29z', fill: '#fff', stroke: hex(STOP_RED), 'stroke-width': 4, 'stroke-linejoin': 'round' }]),
    stat: 'Drivers give way to roads without a sign',
    key: '4',
  },
  {
    value: '4',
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
    private view: View,
    private report: (message: string, sound?: SoundName) => void,
    private changed: () => void,
    previewLayout: (node: number, layout: number | 'slips') => void,
    slip: number,
  ) {
    this.panel = new JunctionPanel(sim, report, changed, previewLayout, slip);
    this.lights = new LightsDialog(sim, report, changed, view.centreOn);
  }

  help(control: string): string {
    return HELP[CONTROLS[Number(control)]];
  }

  /** Shows the lanes panel of `node`, or puts it away with -1. */
  open(node: number) {
    this.lights.close();
    this.panel.open(node);
  }

  /** The lanes panel is the Lanes button's: another puts it away. */
  chose(control: string) {
    if (CONTROLS[Number(control)] !== 'lanes') this.panel.open(-1);
    if (CONTROLS[Number(control)] !== 'lights') this.lights.close();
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
    if (this.sim.motorway_at(node)) return [node, 'Put lights at the street end of the ramp'];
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
    const approach = this.approach(x, y, reach);
    if (approach.length === 0) return [['Point at a road close to a junction'], false];
    const [node, road, wayX, wayY, facing, signX, signY] = approach;
    if (sim.motorway_at(node)) {
      ring(layer, wayX, wayY, 4, pixel, REFUSED);
      return [[MOTORWAY_SIGNS], true];
    }
    const [have, want] = [sim.sign_at(node, road), SIGNS[kind]!];
    const type = want === 1 ? YIELD : STOP, alpha = have === want ? 0.35 : 0.8;
    const projection = this.view.projection;
    if (projection.tilted) {
      const post = mount(type, signX, signY, facing, 0);
      const [dx, dy] = projection.ground(0, -post.top * projection.rise);
      layer.moveTo(signX, signY).lineTo(signX + dx, signY + dy).stroke({ width: 0.18, color: INK, alpha });
      signFace(layer, type, post, projection, pixel, alpha);
    } else drawControl(layer, type, signX, signY, facing, pixel, alpha);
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
    if (kind === 'priority') {
      const road = sim.road_at(x, y, reach);
      if (road < 0) return;
      const marked = sim.is_priority(road);
      sim.set_priority_road(road, !marked);
      this.report(marked ? 'Priority road taken off' : 'Priority road marked', 'sign');
      this.refresh();
      return;
    }
    const approach = this.approach(x, y, reach);
    if (approach.length === 0) return;
    const [node, road] = approach;
    if (sim.motorway_at(node)) return this.report(MOTORWAY_SIGNS, 'refused');
    const [have, want] = [sim.sign_at(node, road), SIGNS[kind]!];
    sim.set_sign(node, road, have === want ? 0 : want);
    this.report(have === want ? `${capital(SIGN_NAMES[have])} taken down` : `${capital(SIGN_NAMES[want])} put up`, 'sign');
    this.refresh();
  }

  private lastDraw: number[] = [];
  private signs: { x: number; y: number; foot: [number, number] }[] = [];

  private approach(x: number, y: number, reach: number) {
    const view = this.view.projection;
    if (view.tilted) {
      const [u, v] = view.project(x, y);
      let closest, best = Math.max(1.2, 8 / this.view.zoom());
      for (const sign of this.signs) {
        const d = Math.hypot(u - sign.x, v - sign.y);
        if (d < best) { best = d; closest = sign; }
      }
      if (closest) return this.sim.approach_at_post(...closest.foot);
    }
    return this.sim.approach_at(x, y, reach);
  }

  /** Draws every light and sign, and marks the junction the panel shows. */
  draw(layer: Graphics, pixel: number, view: Bounds, level: number) {
    const projection = this.view.projection;
    const selected = this.lights.selected;
    const state = [selected, pixel, level, projection.angle, projection.elevation, this.panel.node, this.sim.edit_revision()];
    if (pixel <= FARTHEST) state.push(this.sim.time(), view.left, view.top, view.right, view.bottom);
    if (state.every((value, i) => value === this.lastDraw[i])) return;
    this.lastDraw = state;
    this.signs.length = 0;
    layer.clear();
    if (this.panel.node >= 0) {
      const [x, y] = this.sim.node_position(this.panel.node);
      ring(layer, x, y, MARK, pixel, BUILDABLE);
    }
    const centre = selected >= 0 ? this.sim.node_position(selected) : null;
    if (centre) ring(layer, centre[0], centre[1], MARK, pixel, BUILDABLE);
    if (pixel > FARTHEST) return;
    const controls = this.sim.junction_controls();
    const margin = (6 + level * this.sim.highest_level() + 8 * pixel) / projection.squash;
    for (let at = 0; at < controls.length; at += 6) {
      const x = controls[at + 1], y = controls[at + 2];
      if (x < view.left - margin || x > view.right + margin ||
          y < view.top - margin || y > view.bottom + margin) continue;
      const kind = controls[at], facing = controls[at + 3];
      if (centre && kind > 0 && kind < YIELD && this.lights.isApproach(x - centre[0], y - centre[1])) {
        const dx = Math.cos(facing), dy = Math.sin(facing);
        layer.moveTo(x - dx * 10, y - dy * 10).lineTo(x - dx, y - dy)
          .stroke({ width: 2, color: LAMP_KINDS[kind], alpha: 0.75, cap: 'round' });
      }
      if (!projection.tilted && kind !== BUS) {
        drawControl(layer, kind, x, y, facing, pixel);
        continue;
      }
      const post = mount(kind, x, y, facing, level * controls[at + 4]);
      signFace(layer, kind, post, projection, pixel);
      if (kind === YIELD || kind === STOP) {
        const [u, v] = projection.project(post.x, post.y);
        this.signs.push({ x: u, y: v - post.top * projection.rise, foot: [x, y] });
      }
    }
  }
}
