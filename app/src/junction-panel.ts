// The junction panel: a drawing of one junction from above with every
// connection through it, lane in to lane out, which the player changes by
// dragging from a lane in to a lane out, or by right-clicking or holding a
// connection to take it away. From it, the phases of the junction's traffic
// lights open in a dialog of their own: a card for each phase, with its own
// drawing, its green, and buttons to move it, take it out or add another.

import { lane_width, type Sim } from './pkg/sim_wasm.js';
import { svgElement } from './icons';
import { INK, LOTS, STREET, hex } from './theme';

/** A lane at a junction, as `junction_schematic` lays it out: x, y where it
 *  meets the junction, from the node, and the way its traffic goes. */
type Lane = { lane: number; coming: boolean; x: number; y: number; dx: number; dy: number };
type Link = [entry: number, exit: number];

/** One phase, as `light_plan` gives it. */
type PlanPhase = { name: string; green: number; clash: boolean; moves: [number, number, number][] };
type Plan = {
  phase: number;
  stage: string;
  left: number;
  cycle: number;
  byHand: boolean;
  phases: PlanPhase[];
};

/** The colour of the connections from each lane in, in turn. */
const LANE_COLORS = ['#e0475b', '#2f80ed', '#f2994a', '#27ae60', '#9b51e0', '#00a8a8', '#d4a017', '#eb5fa8'];
/** The colours of the lamps of traffic lights. */
export const LAMPS = { red: 0xe5484d, amber: 0xffb224, green: 0x3fbf5a };
const GREEN_LIGHT = hex(LAMPS.green);
const RED_LIGHT = hex(LAMPS.red);
/** How far each road is drawn out from where it meets the junction, m. */
const STUB = 9;
/** How long a press on a connection takes it away on a touch screen, ms. */
const LONG_PRESS = 550;
/** How many seconds one press of − or + takes off or adds to a green. */
const GREEN_STEP = 2;

function read(sim: Sim, node: number): { lanes: Lane[]; links: Link[] } {
  const values = sim.junction_schematic(node);
  const lanes: Lane[] = [];
  for (let at = 0; at < values.length; at += 6) {
    const [lane, coming, x, y, dx, dy] = values.subarray(at, at + 6);
    lanes.push({ lane, coming: coming === 1, x, y, dx, dy });
  }
  const pairs = sim.junction_links(node);
  const links: Link[] = [];
  for (let at = 0; at < pairs.length; at += 2) links.push([pairs[at], pairs[at + 1]]);
  return { lanes, links };
}

function element<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}) {
  return Object.assign(document.createElement(tag), props);
}

function button(text: string, label: string, click: () => void, className = ''): HTMLButtonElement {
  const made = element('button', { type: 'button', textContent: text, className });
  if (label) made.setAttribute('aria-label', label);
  made.addEventListener('click', click);
  return made;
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
 *  the connections through it, drawn by `link`. The lanes in get a dot
 *  each. Returns the drawing and a way to turn a point on screen into a
 *  point on it, in metres from the node. */
class Schematic {
  readonly svg: SVGSVGElement;
  readonly scale: number;
  private connections: SVGGElement;
  readonly dots: SVGGElement;

  constructor(
    readonly lanes: Lane[],
    size: number,
  ) {
    const reach = Math.max(8, ...lanes.map((lane) => Math.hypot(lane.x, lane.y))) + STUB;
    this.scale = size / 2 / reach;
    const half = size / 2;
    this.svg = svgElement('svg', {
      viewBox: `${-half} ${-half} ${size} ${size}`,
      width: size,
      height: size,
      role: 'img',
    }) as SVGSVGElement;
    this.svg.append(svgElement('rect', { x: -half, y: -half, width: size, height: size, fill: hex(LOTS) }));
    const width = lane_width() * this.scale;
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
    const coming = this.lanes.filter((lane) => lane.coming);
    return LANE_COLORS[Math.max(0, coming.findIndex((lane) => lane.lane === id)) % LANE_COLORS.length];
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
   *  curve drawn. */
  link(entry: number, exit: number, color: string, width: number, attributes: Record<string, string | number> = {}) {
    const to = this.lane(exit)!;
    const [x, y] = this.at(to.x, to.y);
    const tip = width * 1.8;
    const [sideX, sideY] = [-to.dy * tip * 0.7, to.dx * tip * 0.7];
    const group = svgElement('g', attributes);
    const curve = svgElement('path', { d: this.curve(entry, exit), stroke: color, 'stroke-width': width });
    const head = svgElement('path', {
      d: `M${x + to.dx * tip} ${y + to.dy * tip}L${x - to.dx * tip * 0.4 + sideX} ${y - to.dy * tip * 0.4 + sideY}L${x - to.dx * tip * 0.4 - sideX} ${y - to.dy * tip * 0.4 - sideY}Z`,
      fill: color,
      stroke: 'none',
    });
    group.append(curve, head);
    this.connections.append(group);
    return group;
  }

  /** A dot on lane `id` in, just back from where it meets the junction. */
  dot(id: number, fill: string, radius: number, attributes: Record<string, string | number> = {}) {
    const lane = this.lane(id)!;
    const [x, y] = this.at(lane.x - lane.dx * 1.2, lane.y - lane.dy * 1.2);
    const dot = svgElement('circle', { cx: x, cy: y, r: radius, fill, stroke: hex(INK), 'stroke-width': 2, ...attributes });
    this.dots.append(dot);
    return dot;
  }

  /** The point on the drawing under a pointer event. */
  pointer(event: PointerEvent): [number, number] {
    const box = this.svg.getBoundingClientRect();
    const view = this.svg.viewBox.baseVal;
    return [
      view.x + ((event.clientX - box.left) / box.width) * view.width,
      view.y + ((event.clientY - box.top) / box.height) * view.height,
    ];
  }

  /** The lane out nearest a point on the drawing, if one is near. */
  exitNear(x: number, y: number): Lane | undefined {
    const near = lane_width() * this.scale * 1.6;
    let best: Lane | undefined;
    let bestApart = Infinity;
    for (const lane of this.lanes.filter((lane) => !lane.coming)) {
      // Anywhere along the drawn lane counts, not only its end.
      const [x0, y0] = this.at(lane.x, lane.y);
      const along = Math.max(0, (x - x0) * lane.dx + (y - y0) * lane.dy);
      const apart = Math.hypot(x - (x0 + lane.dx * along), y - (y0 + lane.dy * along));
      if (apart < near && apart < bestApart) [best, bestApart] = [lane, apart];
    }
    return best;
  }
}

/** The panel for the junction being changed, and the dialog for the
 *  phases of its lights. */
export class JunctionPanel {
  /** The junction the panel shows, or -1. */
  node = -1;
  private card: HTMLElement;
  private title: HTMLElement;
  private state: HTMLElement;
  private drawing: HTMLElement;
  private lightsButton: HTMLButtonElement;
  private resetButton: HTMLButtonElement;
  /** What the drawing was last drawn from, to draw it again only when it
   *  changes. */
  private drawn = '';
  private dialog: HTMLDialogElement;
  private cards: HTMLElement;
  private cycle: HTMLElement;
  private workOut: HTMLButtonElement;
  private phasesTitle: HTMLElement;
  private planned = '';

  constructor(
    private sim: Sim,
    private announce: (message: string) => void,
    /** Called when the connections change, so the map can show it. */
    private changed: () => void,
  ) {
    this.card = element('aside', { id: 'junction-panel', className: 'card', hidden: true });
    this.card.setAttribute('aria-labelledby', 'junction-name');
    this.title = element('h2', { id: 'junction-name', textContent: 'Junction', tabIndex: -1 });
    this.state = element('p', { className: 'state' });
    this.drawing = element('div', { className: 'drawing' });
    const how = element('p', {
      className: 'how',
      textContent:
        'Drag from the dot on a lane in to a lane out to connect them. Right-click a connection, or press and hold it, to take it away.',
    });
    this.lightsButton = button('Traffic lights', '', () => this.lights());
    this.resetButton = button('Back to default', '', () => {
      this.sim.junction_reset(this.node);
      this.announce('Junction back to default');
      this.changed();
      this.refresh();
    });
    const actions = element('p', { className: 'actions' });
    actions.append(this.lightsButton, this.resetButton);
    this.card.append(
      this.title,
      button('×', 'Close', () => this.open(-1), 'close'),
      this.state,
      this.drawing,
      how,
      actions,
    );
    document.body.append(this.card);

    this.dialog = element('dialog', { id: 'phases', className: 'card' });
    this.dialog.setAttribute('aria-labelledby', 'phases-name');
    const head = element('header');
    this.cycle = element('span', { className: 'cycle' });
    this.workOut = button('Work out again', 'Work the phases out again from the roads', () => this.workOutPhases());
    const takeDown = button('Take down lights', '', () => {
      this.sim.set_lights(this.node, false);
      this.announce('Traffic lights taken down');
      this.dialog.close();
      this.afterChange();
    });
    // Takes the focus when the button that had it goes.
    this.phasesTitle = element('h2', { id: 'phases-name', textContent: 'Traffic light phases', tabIndex: -1 });
    head.append(
      this.phasesTitle,
      this.cycle,
      this.workOut,
      takeDown,
      button('×', 'Close', () => this.dialog.close(), 'close'),
    );
    this.cards = element('ol', { className: 'phase-cards' });
    const how2 = element('p', {
      className: 'how',
      textContent: 'Click the light on a lane to give it green or red in that phase.',
    });
    this.dialog.append(head, how2, this.cards);
    document.body.append(this.dialog);
    // Back to the panel, on the button that opened the dialog, or on its
    // title when that button has gone.
    this.dialog.addEventListener('close', () => {
      if (this.node >= 0) (this.lightsButton.hidden ? this.title : this.lightsButton).focus();
    });
  }

  /** Shows the junction `node`, or puts the panel away with -1. */
  open(node: number) {
    this.node = node;
    this.drawn = '';
    if (node < 0 && this.dialog.open) this.dialog.close();
    this.refresh();
  }

  /** Whether the phases dialog is open. */
  get phasesOpen(): boolean {
    return this.dialog.open;
  }

  /** Brings the panel and the dialog up to date. */
  refresh() {
    const { lanes, links } = this.node >= 0 ? read(this.sim, this.node) : { lanes: [], links: [] };
    const alive = lanes.length > 0;
    this.card.hidden = !alive;
    if (!alive) {
      this.node = -1;
      if (this.dialog.open) this.dialog.close();
      return;
    }
    const standard = this.sim.junction_is_default(this.node);
    const lit = this.sim.has_lights(this.node);
    this.state.textContent = standard
      ? 'Default: lanes joined by the game, the usual rules of the road.'
      : 'Changed by you' + (lit ? ', with traffic lights.' : '.');
    this.resetButton.setAttribute('aria-disabled', String(standard));
    const canLight = this.sim.can_have_lights(this.node);
    this.lightsButton.hidden = !canLight;
    this.lightsButton.textContent = lit ? 'Phases' : 'Put up traffic lights';
    const key = JSON.stringify([lanes, links]);
    if (key !== this.drawn) {
      this.drawn = key;
      this.drawConnections(lanes, links);
    }
    if (this.dialog.open) this.drawPhases(lanes, links);
  }

  private lights() {
    if (this.node < 0) return;
    if (!this.sim.has_lights(this.node)) {
      this.sim.set_lights(this.node, true);
      this.announce('Traffic lights put up');
      this.changed();
    }
    this.planned = '';
    this.dialog.showModal();
    this.refresh();
  }

  /** Works the phases out again from the roads, which gives no green that
   *  crosses roads at an angle. */
  private workOutPhases() {
    this.sim.phases_work_out(this.node);
    this.announce('Phases worked out again');
    this.afterChange();
    this.phasesTitle.focus();
  }

  /** The drawing of the connections, which the player changes. */
  private drawConnections(lanes: Lane[], links: Link[]) {
    const view = new Schematic(lanes, 380);
    view.svg.setAttribute('aria-label', `${links.length} connections through the junction`);
    for (const [entry, exit] of links) {
      const color = view.color(entry);
      const shown = view.link(entry, exit, color, 4, { class: 'link' });
      // A wide line that is not seen, easier to hit.
      const hit = svgElement('path', { d: view.curve(entry, exit), stroke: 'transparent', 'stroke-width': 16 });
      shown.prepend(hit);
      const remove = () => {
        const done = this.sim.junction_connect(entry, exit, false);
        this.announce(done ? 'Connection taken away' : 'The last way out of a road stays');
        this.afterChange();
      };
      shown.addEventListener('contextmenu', (event) => {
        event.preventDefault();
        remove();
      });
      // A long press on a touch screen.
      shown.addEventListener('pointerdown', (event) => {
        if (event.pointerType === 'mouse') return;
        const [startX, startY] = [event.clientX, event.clientY];
        const timer = window.setTimeout(remove, LONG_PRESS);
        const cancel = (up: PointerEvent) => {
          if (up.type === 'pointermove' && Math.hypot(up.clientX - startX, up.clientY - startY) < 8) return;
          window.clearTimeout(timer);
          shown.removeEventListener('pointermove', cancel);
          shown.removeEventListener('pointerup', cancel);
          shown.removeEventListener('pointercancel', cancel);
        };
        shown.addEventListener('pointermove', cancel);
        shown.addEventListener('pointerup', cancel);
        shown.addEventListener('pointercancel', cancel);
      });
    }
    for (const lane of lanes.filter((lane) => lane.coming)) {
      const dot = view.dot(lane.lane, view.color(lane.lane), 7, { class: 'handle' });
      dot.addEventListener('pointerdown', (event) => this.dragFrom(view, lane, event));
    }
    this.drawing.replaceChildren(view.svg);
  }

  /** A drag from the dot of lane `from`: a line follows the pointer, and
   *  dropped on a lane out it connects the two. */
  private dragFrom(view: Schematic, from: Lane, event: PointerEvent) {
    event.preventDefault();
    const dot = event.target as SVGElement;
    dot.setPointerCapture(event.pointerId);
    const [x0, y0] = view.at(from.x, from.y);
    const line = svgElement('line', {
      x1: x0,
      y1: y0,
      x2: x0,
      y2: y0,
      stroke: view.color(from.lane),
      'stroke-width': 4,
      'stroke-dasharray': '6 4',
    });
    view.dots.prepend(line);
    const move = (moved: PointerEvent) => {
      const [x, y] = view.pointer(moved);
      line.setAttribute('x2', String(x));
      line.setAttribute('y2', String(y));
    };
    const up = (ended: PointerEvent) => {
      dot.removeEventListener('pointermove', move);
      dot.removeEventListener('pointerup', up);
      dot.removeEventListener('pointercancel', up);
      line.remove();
      if (ended.type !== 'pointerup') return;
      const exit = view.exitNear(...view.pointer(ended));
      if (!exit) return;
      const done = this.sim.junction_connect(from.lane, exit.lane, true);
      this.announce(done ? 'Lanes connected' : 'These lanes do not meet');
      this.afterChange();
    };
    dot.addEventListener('pointermove', move);
    dot.addEventListener('pointerup', up);
    dot.addEventListener('pointercancel', up);
  }

  private afterChange() {
    this.changed();
    this.refresh();
  }

  /** The cards of the phases, one each, and one to add another. */
  private drawPhases(lanes: Lane[], links: Link[]) {
    const text = this.sim.light_plan(this.node);
    if (text === '') {
      this.dialog.close();
      return;
    }
    const plan: Plan = JSON.parse(text);
    this.cycle.textContent = `Cycle ${plan.cycle} s`;
    this.workOut.hidden = !plan.byHand;
    // Draw the cards again only when something but the time changed.
    const key = JSON.stringify([plan.phases, lanes, links]);
    if (key !== this.planned) {
      this.planned = key;
      const cards = plan.phases.map((phase, at) => this.phaseCard(phase, at, plan.phases.length, lanes, links));
      const add = element('li', { className: 'add' });
      add.append(
        button('+ Add phase', 'Add a phase', () => {
          this.sim.phase_add(this.node);
          this.afterChange();
        }),
      );
      this.cards.replaceChildren(...cards, add);
    }
    [...this.cards.children].forEach((card, at) => {
      const now = at === plan.phase && plan.stage !== 'red';
      card.classList.toggle('now', now);
      const status = card.querySelector('.status');
      if (status) status.textContent = now ? `${plan.stage}, ${plan.left} s left` : '';
    });
  }

  private phaseCard(phase: PlanPhase, at: number, count: number, lanes: Lane[], links: Link[]): HTMLElement {
    const card = element('li', { className: 'phase card' });
    const head = element('h3', { textContent: phase.name });
    const status = element('small', { className: 'status' });
    head.append(status);
    const view = new Schematic(lanes, 230);
    const green = new Set(phase.moves.map(([entry, exit]) => `${entry}-${exit}`));
    const permitted = new Set(phase.moves.filter((move) => move[2] === 0).map(([entry, exit]) => `${entry}-${exit}`));
    // Red first, under the green.
    for (const [entry, exit] of links) {
      if (!green.has(`${entry}-${exit}`)) view.link(entry, exit, RED_LIGHT, 2.5, { opacity: 0.3 });
    }
    for (const [entry, exit] of links) {
      const key = `${entry}-${exit}`;
      if (green.has(key)) {
        view.link(entry, exit, GREEN_LIGHT, 3.5, permitted.has(key) ? { 'stroke-dasharray': '7 4' } : {});
      }
    }
    view.svg.setAttribute('aria-label', `${phase.moves.length} ways through on green`);
    for (const lane of lanes.filter((lane) => lane.coming)) {
      const on = phase.moves.some(([entry]) => entry === lane.lane);
      const light = view.dot(lane.lane, on ? GREEN_LIGHT : RED_LIGHT, 6, { class: 'handle', role: 'button' });
      light.setAttribute('aria-label', on ? 'Green: make it red' : 'Red: make it green');
      light.addEventListener('click', () => {
        this.sim.phase_toggle_lane(at, lane.lane);
        this.afterChange();
      });
    }
    const warn = element('p', {
      className: 'warn',
      hidden: !phase.clash,
      textContent: 'Roads at an angle cross on this green. Drivers expect to share a green only with the road opposite.',
    });
    warn.append(' ', button('Work out safe phases', '', () => this.workOutPhases()));
    const seconds = element('output', { textContent: `${phase.green} s` });
    const longer = (by: number) => () => {
      this.sim.set_phase_green(this.node, at, phase.green + by);
      this.announce(`${phase.name}: ${phase.green + by} s of green`);
      this.afterChange();
    };
    const move = (by: number) => () => {
      this.sim.phase_move(this.node, at, by);
      this.afterChange();
    };
    const foot = element('p', { className: 'controls' });
    const earlier = button('◀', 'Move earlier', move(-1));
    const later = button('▶', 'Move later', move(1));
    earlier.setAttribute('aria-disabled', String(at === 0));
    later.setAttribute('aria-disabled', String(at === count - 1));
    foot.append(
      button('−', `Shorter green: ${phase.name}`, longer(-GREEN_STEP)),
      seconds,
      button('+', `Longer green: ${phase.name}`, longer(GREEN_STEP)),
      earlier,
      later,
      button('Delete', `Delete phase: ${phase.name}`, () => {
        this.sim.phase_remove(this.node, at);
        this.afterChange();
      }),
    );
    card.append(head, view.svg, warn, foot);
    return card;
  }
}
