// The junction tool: traffic lights and how long each of their greens
// lasts, stop and yield signs, and roundabouts. Also draws the lights and
// signs on the map.

import type { Graphics } from 'pixi.js';
import type { Sim } from './pkg/sim_wasm.js';
import type { Item } from './strip';
import { BUILDABLE, INK, REFUSED, mix } from './theme';

/** What the junction tool puts up, by the value of its button. */
type Control = 'lights' | 'stop' | 'yield' | 'roundabout';
const CONTROLS: Control[] = ['lights', 'stop', 'yield', 'roundabout'];
/** The sign each of the sign buttons puts up, as the simulation numbers
 *  them. */
const SIGNS: Partial<Record<Control, number>> = { yield: 1, stop: 2 };
const SIGN_NAMES = ['', 'yield sign', 'stop sign'];

const LAMPS = { red: 0xe5484d, amber: 0xffb224, green: 0x3fbf5a };
const STOP_RED = 0xd83a3a;
/** The kinds of control that `junction_controls` lays out. */
const LAMP_KINDS = [LAMPS.red, LAMPS.amber, LAMPS.green, LAMPS.green];
const PERMITTED = 3;
const YIELD = 4;
const STOP = 5;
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
/** How many seconds one press of − or + takes off or adds to a green. */
const GREEN_STEP = 2;

const SVG = 'http://www.w3.org/2000/svg';

/** An icon from SVG shapes, each a tag and its attributes. */
function icon(...shapes: [string, Record<string, string | number>][]): SVGSVGElement {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 32 32');
  svg.setAttribute('aria-hidden', 'true');
  for (const [tag, attributes] of shapes) {
    const shape = document.createElementNS(SVG, tag);
    for (const [key, value] of Object.entries(attributes)) shape.setAttribute(key, String(value));
    svg.append(shape);
  }
  return svg;
}

const capital = (words: string) => words[0].toUpperCase() + words.slice(1);
const hex = (color: number) => `#${color.toString(16).padStart(6, '0')}`;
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
const roundaboutIcon = () =>
  icon(
    ['circle', { cx: 16, cy: 16, r: 9, fill: 'none', 'stroke-width': 5, stroke: hex(INK) }],
    ['circle', { cx: 16, cy: 16, r: 9, fill: 'none', 'stroke-width': 2.5, stroke: '#fbf7ec' }],
    ['path', { d: 'M16 1v6M16 25v6M1 16h6M25 16h6', 'stroke-width': 4, stroke: hex(INK), fill: 'none' }],
    ['path', { d: 'M21.5 4.5 25 9.5l-6 .5', 'stroke-width': 2, stroke: hex(INK), fill: 'none' }],
  );

/** The buttons of the junction tool, for the options strip: signals and
 *  roundabouts. */
export const JUNCTION_GROUPS: Item[] = [
  { value: '0', name: 'Signals', icon: lightsIcon(), stat: 'Traffic lights, stop and yield signs', key: 'J' },
  { value: '1', name: 'Roundabouts', icon: roundaboutIcon(), stat: 'A one-way ring round a junction', key: 'J' },
];
export const JUNCTION_ITEMS: (Item & { group: number })[] = [
  { value: '0', group: 0, name: 'Traffic lights', icon: lightsIcon(), stat: 'Each way in turn, timed by you', key: '1' },
  {
    value: '1',
    group: 0,
    name: 'Stop sign',
    icon: icon(
      ['polygon', { points: octagon(13), fill: hex(STOP_RED), stroke: hex(INK), 'stroke-width': 1.5 }],
      ['polygon', { points: octagon(10.5), fill: 'none', stroke: '#fff', 'stroke-width': 1.5 }],
    ),
    stat: 'Drivers stop, then give way',
    key: '2',
  },
  {
    value: '2',
    group: 0,
    name: 'Yield sign',
    icon: icon(['path', { d: 'M3 6h26L16 29z', fill: '#fff', stroke: hex(STOP_RED), 'stroke-width': 4, 'stroke-linejoin': 'round' }]),
    stat: 'Drivers give way to roads without a sign',
    key: '3',
  },
  { value: '3', group: 1, name: 'Roundabout', icon: roundaboutIcon(), stat: 'Roads coming in yield to the ring', key: '1' },
];

const HELP: Record<Control, string> = {
  lights: 'Click a junction of three or more roads to put up traffic lights, or one with lights to time them.',
  stop: 'Click a road close to a junction to put up a stop sign there, or to take it down.',
  yield: 'Click a road close to a junction to put up a yield sign there, or to take it down.',
  roundabout: 'Click a junction, a road or open ground to build a roundabout there.',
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
  /** The junction whose lights the timing card shows, or -1. */
  private node = -1;
  private card: HTMLElement;
  private list: HTMLElement;
  private cycle: HTMLElement;
  /** The phases as the card last listed them. */
  private listed = '';

  constructor(
    private sim: Sim,
    place: HTMLElement,
    private announce: (message: string) => void,
  ) {
    this.card = document.createElement('aside');
    this.card.id = 'lights';
    this.card.className = 'card';
    this.card.hidden = true;
    this.card.setAttribute('aria-labelledby', 'lights-name');
    const name = Object.assign(document.createElement('h2'), { id: 'lights-name', textContent: 'Traffic lights' });
    const close = Object.assign(document.createElement('button'), { type: 'button', className: 'close', textContent: '×' });
    close.setAttribute('aria-label', 'Close');
    close.addEventListener('click', () => this.open(-1));
    this.list = document.createElement('ol');
    const foot = document.createElement('p');
    this.cycle = document.createElement('span');
    const remove = Object.assign(document.createElement('button'), { type: 'button', textContent: 'Take down' });
    remove.addEventListener('click', () => {
      this.sim.set_lights(this.node, false);
      this.announce('Traffic lights taken down');
      this.open(-1);
    });
    foot.append(this.cycle, remove);
    this.card.append(name, close, this.list, foot);
    place.append(this.card);
  }

  help(control: string): string {
    return HELP[CONTROLS[Number(control)]];
  }

  /** Shows the timing of the lights at `node`, or puts the card away with
   *  -1. */
  open(node: number) {
    this.node = node;
    this.listed = '';
    this.refresh();
  }

  /** Brings the timing card up to date: which phase is on, and the phases
   *  themselves if the roads or the timing changed. */
  refresh() {
    const text = this.node >= 0 ? this.sim.light_phases(this.node) : '';
    this.card.hidden = text === '';
    if (text === '') {
      this.node = -1;
      return;
    }
    const [now, ...phases] = text.split('\n');
    const [on, stage, left] = now.split('\t');
    const listed = phases.join('\n');
    if (listed !== this.listed) {
      this.listed = listed;
      this.list.replaceChildren(...phases.map((phase, at) => this.row(at, phase)));
      const cycle = phases.reduce((sum, phase) => sum + Number(phase.split('\t')[1]) + 5, 0);
      this.cycle.textContent = `Cycle ${cycle} s`;
    }
    [...this.list.children].forEach((row, at) => {
      const lamp = row.querySelector<HTMLElement>('.lamp')!;
      const state = at === Number(on) ? stage : 'red';
      if (lamp.dataset.state !== state) {
        lamp.dataset.state = state;
        lamp.title = state;
      }
      const showing = at === Number(on) && stage !== 'red' ? `${stage}, ${left} s left` : '';
      row.querySelector('.left')!.textContent = showing;
    });
  }

  /** One phase in the card: its lamp, what goes, and its green with − and
   *  + beside it. */
  private row(at: number, phase: string): HTMLElement {
    const [what, green] = phase.split('\t');
    const row = document.createElement('li');
    const lamp = Object.assign(document.createElement('span'), { className: 'lamp' });
    const label = document.createElement('span');
    label.append(what, Object.assign(document.createElement('small'), { className: 'left' }));
    const change = (by: number, sign: string) => {
      const button = Object.assign(document.createElement('button'), { type: 'button', textContent: sign });
      button.setAttribute('aria-label', `${by > 0 ? 'Longer' : 'Shorter'} green: ${what}`);
      button.addEventListener('click', () => {
        this.sim.set_phase_green(this.node, at, Number(green) + by);
        this.refresh();
        this.announce(`${what}: ${this.listed.split('\n')[at].split('\t')[1]} s of green`);
      });
      return button;
    };
    const seconds = Object.assign(document.createElement('output'), { textContent: `${green} s` });
    row.append(lamp, label, change(-GREEN_STEP, '−'), seconds, change(GREEN_STEP, '+'));
    return row;
  }

  /** Draws what a click would do where the pointer is, at `x`, `y` on the
   *  map. Returns the chips to show beside the pointer, and whether they
   *  say why it cannot be done. */
  preview(layer: Graphics, control: string, x: number, y: number, reach: number, pixel: number): [string[], boolean] {
    const sim = this.sim;
    const kind = CONTROLS[Number(control)];
    if (kind === 'lights') {
      const node = sim.junction_at(x, y, reach);
      if (node < 0) return [['Point at a junction of three or more roads'], false];
      const [nodeX, nodeY] = sim.node_position(node);
      ring(layer, nodeX, nodeY, MARK, pixel, BUILDABLE);
      return [[sim.has_lights(node) ? 'Time these lights' : 'Put up traffic lights'], false];
    }
    if (kind === 'roundabout') {
      const [centreX, centreY, radius, buildable] = sim.roundabout_preview(x, y, reach);
      const color = buildable ? BUILDABLE : REFUSED;
      layer.circle(centreX, centreY, radius);
      layer.stroke({ width: RING_WIDTH + 1.1, color: mix(color, INK, 0.45) });
      layer.circle(centreX, centreY, radius);
      layer.stroke({ width: RING_WIDTH, color: mix(color, 0xffffff, 0.45) });
      const note = sim.roundabout_note(x, y, reach);
      return buildable ? [note.split(' · '), false] : [[note], true];
    }
    const approach = sim.approach_at(x, y, reach);
    if (approach.length === 0) return [['Point at a road close to a junction'], false];
    const [node, road, wayX, wayY, facing] = approach;
    const [have, want] = [sim.sign_at(node, road), SIGNS[kind]!];
    // Where the sign goes, as `junction_controls` puts it.
    const [alongX, alongY] = [Math.cos(facing), Math.sin(facing)];
    const out = 3.35;
    const [signX, signY] = [wayX - alongY * out - alongX, wayY + alongX * out - alongY];
    drawControl(layer, want === 1 ? YIELD : STOP, signX, signY, facing, pixel, have === want ? 0.35 : 0.8);
    ring(layer, wayX, wayY, 4, pixel, have === want ? REFUSED : BUILDABLE);
    if (have === want) return [[`Take down the ${SIGN_NAMES[have]}`], false];
    if (have > 0) return [[`Change the ${SIGN_NAMES[have]} to a ${SIGN_NAMES[want]}`], false];
    return [[`Put up a ${SIGN_NAMES[want]}`], false];
  }

  /** Does what a click at `x`, `y` on the map asks. Returns whether it
   *  changed the roads. */
  click(control: string, x: number, y: number, reach: number): boolean {
    const sim = this.sim;
    const kind = CONTROLS[Number(control)];
    if (kind === 'lights') {
      const node = sim.junction_at(x, y, reach);
      if (node < 0) return false;
      if (!sim.has_lights(node)) {
        sim.set_lights(node, true);
        this.announce('Traffic lights put up');
      }
      this.open(node);
      return false;
    }
    if (kind === 'roundabout') {
      const built = sim.roundabout_build(x, y, reach);
      this.announce(built ? 'Roundabout built' : sim.roundabout_note(x, y, reach));
      return built;
    }
    const approach = sim.approach_at(x, y, reach);
    if (approach.length === 0) return false;
    const [node, road] = approach;
    const [have, want] = [sim.sign_at(node, road), SIGNS[kind]!];
    sim.set_sign(node, road, have === want ? 0 : want);
    this.announce(have === want ? `${capital(SIGN_NAMES[have])} taken down` : `${capital(SIGN_NAMES[want])} put up`);
    return false;
  }

  /** Draws every light and sign, and marks the junction being timed. */
  draw(layer: Graphics, pixel: number) {
    layer.clear();
    if (pixel > FARTHEST) return;
    const controls = this.sim.junction_controls();
    for (let at = 0; at < controls.length; at += 4) {
      drawControl(layer, controls[at], controls[at + 1], controls[at + 2], controls[at + 3], pixel);
    }
    if (this.node >= 0) {
      const [x, y] = this.sim.node_position(this.node);
      ring(layer, x, y, MARK, pixel, BUILDABLE);
    }
  }
}
