// The gates at the edge of the town on the screen. Each stands across its
// road where the road leads on to the town next door: on the map, two
// posts with a striped bar between them that is down across the road
// while the gate is shut and swung up beside it while it is open, and the
// road going on past it, fading into the country. Over the map, a road
// sign on a post by the gate names the town it leads to and says whether
// it is open, the same size at every zoom. The rules are in the sim.
//
// The signs are part of the page, over the map and under the controls, as
// the pins of the letters are, so that the keyboard can reach them. The
// pointer goes through them to the map, which asks `at` what is under it.
// A press on a sign or on the gate itself, with Look in hand, picks the
// gate for the inspector, which has the switch that opens both gates.
import type { Graphics } from 'pixi.js';
import { element, find } from './dom';
import { INK, PAPER, STREET } from './theme';
import { KERB } from './draw';
import { metres } from './pay';
import { floats_per_gate, good_time, type Sim } from './pkg/sim_wasm.js';

/** How far the road goes on past a gate before it is gone, m. */
const STUB = 60;
/** How many pieces the road past a gate fades out in. */
const FADE_STEPS = 30;
/** How far from the middle of a gate a press still picks it, m, and px
 *  at the least. */
const GATE_REACH = { metres: 6, px: 14 };
/** The bar of a gate: red and white stripes, m. */
const BAR = { red: 0xe2463d, stripe: 1.1 };

/** A gate, as `Sim.gates` and `Sim.gate_names` give it, with which way
 *  is out of town. */
export interface Gate {
  /** Its place in the list. */
  place: number;
  /** The town it leads to. */
  name: string;
  /** Its middle on the map, m. */
  x: number;
  y: number;
  /** Unit direction along its road, away from the town: away from the
   *  other gate. */
  outX: number;
  outY: number;
  open: boolean;
}

function readGates(sim: Sim): Gate[] {
  const each = floats_per_gate();
  const values = sim.gates();
  const names = sim.gate_names();
  const gates = names.map((name, place) => {
    const [x, y, alongX, alongY, open] = values.subarray(place * each);
    return { place, name, x, y, outX: alongX, outY: alongY, open: open === 1 };
  });
  // Out of town is away from the other gate.
  for (const gate of gates) {
    const other = gates[1 - gate.place] ?? gate;
    const towards = (other.x - gate.x) * gate.outX + (other.y - gate.y) * gate.outY;
    if (towards > 0) [gate.outX, gate.outY] = [-gate.outX, -gate.outY];
  }
  return gates;
}

/** What a gate's sign says, read out: where it leads, and whether it is
 *  open. */
function said({ name, open }: Gate): string {
  return `Gate to ${name}: ${open ? 'open' : 'shut'}`;
}

/** The arrow on a sign that points the way a gate leads out, on the
 *  screen. */
function arrow({ outX, outY }: Gate): string {
  if (Math.abs(outX) >= Math.abs(outY)) return outX >= 0 ? '→' : '←';
  return outY >= 0 ? '↓' : '↑';
}

/** The signs of the gates, and the gates on the map. */
export class Gates {
  gates: Gate[] = [];
  /** The place of the gate picked, or null. */
  private pickedPlace: number | null = null;
  private signs: HTMLButtonElement[] = [];
  /** Where each sign was last put, as its `translate`. */
  private places = new WeakMap<HTMLElement, string>();
  /** What the map shows of the gates, as last drawn. */
  private drawn = '';
  /** The usual way through last asked for, and what it was asked on:
   *  asked again only when that changes. */
  private way: { asked: string; line: Float32Array } | null = null;
  private layer = find('#gate-signs');

  constructor(
    private sim: Sim,
    /** Where a place on the map is in the window, px. */
    private toWindow: (x: number, y: number) => { x: number; y: number },
    /** Picks the gate at a place in the list for the inspector. */
    private choose: (place: number) => void,
    /** Moves the camera to a place on the map. */
    private go: (x: number, y: number) => void,
    /** Called when the note may have something else to say: the keyboard
     *  comes to a sign or leaves it. */
    private changed: () => void,
    /** How far from its road a sign stands, m: past the kerb. */
    private aside: number,
  ) {
    this.refresh();
  }

  /** The gate picked, if any. */
  get picked(): Gate | null {
    return this.pickedPlace === null ? null : (this.gates[this.pickedPlace] ?? null);
  }

  pick(place: number) {
    this.pickedPlace = place;
    this.press();
  }

  unpick() {
    this.pickedPlace = null;
    this.press();
  }

  /** Whether the gates are open: both together. */
  get open(): boolean {
    return this.gates.length > 0 && this.gates.every((gate) => gate.open);
  }

  /** Opens or shuts both gates. */
  setOpen(open: boolean) {
    this.sim.set_gates_open(open);
    this.refresh();
  }

  /** What the inspector says of a gate: open or shut and what that does,
   *  the crossings so far today, and the through drivers. */
  lines({ open }: Gate): string[] {
    const [all, good, , toll] = this.sim.crossings_today();
    const drivers = this.sim.through_drivers();
    const lines = [
      open
        ? 'Open: through drivers cross the town to the other gate in the morning and evening rush.'
        : 'Shut. Open it and through drivers cross the town, and pay a toll at midnight for each quick crossing.',
    ];
    if (all > 0) {
      const paid = this.sim.free_build() ? '' : ` Toll so far: ${metres(toll)}.`;
      const crossings = `${all} ${all === 1 ? 'crossing' : 'crossings'}`;
      lines.push(`Today ${good} of ${crossings} in good time, up to ${good_time()} times as long as on empty roads.${paid}`);
    } else if (open) {
      lines.push('No crossings yet today.');
    }
    if (drivers > 0) {
      const one = drivers === 1;
      const does = open ? (one ? 'comes and goes' : 'come and go') : `${one ? 'waits' : 'wait'} for the gates to open`;
      lines.push(`${drivers} through ${one ? 'driver' : 'drivers'} ${does}.`);
    }
    return lines;
  }

  /** The usual way into town through a gate of the through drivers, while
   *  it is open, as x, y pairs. */
  usualWay(gate: Gate): Float32Array | null {
    if (!gate.open) return null;
    // A way changes with the roads and as drivers cross, and today's
    // crossings start again at midnight.
    const asked = [gate.place, this.sim.road_changes(), ...this.sim.crossings_today()].join();
    if (this.way?.asked !== asked) this.way = { asked, line: this.sim.usual_way_through(gate.place) };
    return this.way.line;
  }

  /** Reads the gates again: a sign for each, saying where it leads and
   *  whether it is open. */
  refresh() {
    this.gates = readGates(this.sim);
    for (const gate of this.gates) {
      const sign = this.signs[gate.place] ?? this.sign(gate);
      const label = said(gate);
      if (sign.ariaLabel === label) continue;
      sign.ariaLabel = label;
      sign.toggleAttribute('data-open', gate.open);
      sign.querySelector('.state')!.textContent = gate.open ? 'open' : 'shut';
    }
    this.press();
    this.place();
  }

  /** Keeps each sign by its gate as the map moves: the foot of its post
   *  beside the road, on the side up the screen. */
  place() {
    for (const gate of this.gates) {
      const sign = this.signs[gate.place];
      const at = this.foot(gate);
      const to = `${Math.round(at.x)}px ${Math.round(at.y)}px`;
      if (this.places.get(sign) === to) continue;
      this.places.set(sign, to);
      sign.style.translate = to;
    }
  }

  /** The gate whose sign or whose ground is at `x`, `y` in the window. */
  at(x: number, y: number): Gate | null {
    const onSign = (gate: Gate) => {
      const box = this.signs[gate.place].getBoundingClientRect();
      return x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
    };
    const onGround = (gate: Gate) => {
      const middle = this.toWindow(gate.x, gate.y);
      const metre = this.toWindow(gate.x + 1, gate.y).x - middle.x;
      return Math.hypot(x - middle.x, y - middle.y) <= Math.max(GATE_REACH.px, GATE_REACH.metres * metre);
    };
    return this.gates.find(onSign) ?? this.gates.find(onGround) ?? null;
  }

  /** The gate whose sign the keyboard is on. */
  focused(): Gate | null {
    const place = this.signs.findIndex((sign) => sign === document.activeElement);
    return this.gates[place] ?? null;
  }

  /** What the note says of a gate, and where: at the foot of its sign. Its key
   *  tells it from the letters. */
  note(gate: Gate | null): { key: string; said: string; x: number; y: number } | null {
    if (!gate) return null;
    return { key: this.key(gate), said: said(gate), ...this.foot(gate) };
  }

  /** Where the foot of a gate's sign is in the window, px, as the camera
   *  is now: beside the road, on the side up the screen. */
  private foot(gate: Gate): { x: number; y: number } {
    const [sideX, sideY] = this.side(gate);
    return this.toWindow(gate.x + sideX * this.aside, gate.y + sideY * this.aside);
  }

  /** What tells a gate from a letter in the note. */
  key(gate: Gate): string {
    return `gate ${gate.place}`;
  }

  /** Marks the gate under the pointer as such: the page shows a hand. */
  hover(found: Gate | null) {
    for (const gate of this.gates) this.signs[gate.place].toggleAttribute('data-hover', found === gate);
  }

  /** Draws the road going on past each gate, fading into whatever
   *  ground it crosses: under the roads, which never change it. The kerbs
   *  are lines of their own beside the surface, not under it, so that
   *  nothing shows through as they fade. */
  drawRoadOn(layer: Graphics, width: number) {
    layer.clear();
    const step = STUB / FADE_STEPS;
    for (const gate of this.gates) {
      const [acrossX, acrossY] = [-gate.outY, gate.outX];
      for (let piece = 0; piece < FADE_STEPS; piece++) {
        const alpha = 1 - (piece + 0.5) / FADE_STEPS;
        const [from, to] = [piece * step, (piece + 1) * step];
        const line = (aside: number) => {
          const [x, y] = [gate.x + acrossX * aside, gate.y + acrossY * aside];
          layer.moveTo(x + gate.outX * from, y + gate.outY * from);
          layer.lineTo(x + gate.outX * to, y + gate.outY * to);
        };
        line(0);
        layer.stroke({ width, color: STREET, alpha });
        for (const side of [-1, 1]) line(side * (width + KERB) / 2);
        layer.stroke({ width: KERB, color: INK, alpha });
      }
    }
  }

  /** Draws each gate across its road: a post at each kerb, and the bar
   *  down between them while it is shut, or swung up out of town beside
   *  the road while it is open. Drawn again only when the zoom or a gate
   *  changes. */
  draw(layer: Graphics, width: number, pixel: number) {
    const key = `${pixel} ${this.gates.map((gate) => gate.open).join()}`;
    if (key === this.drawn) return;
    this.drawn = key;
    layer.clear();
    const half = width / 2 + KERB;
    const thick = Math.max(0.9, 4 * pixel);
    for (const gate of this.gates) {
      const [acrossX, acrossY] = [-gate.outY, gate.outX];
      const post = (side: number) => [gate.x + acrossX * half * side, gate.y + acrossY * half * side];
      const [fromX, fromY] = post(-1);
      const [toX, toY] = gate.open ? [fromX + gate.outX * 2 * half, fromY + gate.outY * 2 * half] : post(1);
      // The bar: ink round it, white, and red stripes on that.
      const length = Math.hypot(toX - fromX, toY - fromY);
      const [alongX, alongY] = [(toX - fromX) / length, (toY - fromY) / length];
      layer.moveTo(fromX, fromY).lineTo(toX, toY);
      layer.stroke({ width: thick + 2 * Math.max(0.25, 1.5 * pixel), color: INK, cap: 'round' });
      layer.moveTo(fromX, fromY).lineTo(toX, toY);
      layer.stroke({ width: thick, color: PAPER, cap: 'round' });
      for (let at = BAR.stripe / 2; at + BAR.stripe / 2 < length; at += 2 * BAR.stripe) {
        layer.moveTo(fromX + alongX * at, fromY + alongY * at);
        layer.lineTo(fromX + alongX * (at + BAR.stripe), fromY + alongY * (at + BAR.stripe));
      }
      layer.stroke({ width: thick, color: BAR.red });
      // The posts, over the bar.
      for (const side of [-1, 1]) {
        const [x, y] = post(side);
        layer.circle(x, y, Math.max(0.6, 3 * pixel));
      }
      layer.fill({ color: INK });
    }
  }

  /** Brings the camera to a gate if not all of its sign can be seen: a
   *  corner of it is off the window, or under a card. */
  bring(gate: Gate) {
    this.place();
    const box = this.signs[gate.place].getBoundingClientRect();
    const onMap = (x: number, y: number) => document.elementFromPoint(x, y) instanceof HTMLCanvasElement;
    const seen = [box.left, box.right - 1].every((x) => onMap(x, box.top) && onMap(x, box.bottom - 1));
    if (!seen) this.go(gate.x, gate.y);
  }

  /** The unit direction across a gate's road that is up the screen, or
   *  to the right where the road runs up the screen. */
  private side({ outX, outY }: Gate): [number, number] {
    const [x, y] = [-outY, outX];
    if (Math.abs(y) < 1e-3) return x >= 0 ? [x, y] : [-x, -y];
    return y < 0 ? [x, y] : [-x, -y];
  }

  /** Shows which sign is that of the gate picked. */
  private press() {
    for (const [place, sign] of this.signs.entries()) {
      sign.setAttribute('aria-pressed', String(place === this.pickedPlace));
    }
  }

  /** A new sign for a gate. */
  private sign(gate: Gate): HTMLButtonElement {
    const sign = element('button', { type: 'button', className: 'gate-sign' });
    const board = element('span', { className: 'board' });
    const name = element('span', { className: 'name', textContent: gate.name });
    const way = element('span', { className: 'way', textContent: arrow(gate), ariaHidden: 'true' });
    const state = element('span', { className: 'state', ariaHidden: 'true' });
    // The arrow on the side it points to.
    if (way.textContent === '←') board.append(way, name);
    else board.append(name, way);
    sign.append(board, state);
    // From the keyboard: the pointer goes through to the map.
    sign.addEventListener('click', () => this.choose(gate.place));
    sign.addEventListener('focus', () => {
      this.bring(this.gates[gate.place]);
      this.changed();
    });
    sign.addEventListener('blur', this.changed);
    this.layer.append(sign);
    this.signs[gate.place] = sign;
    return sign;
  }
}
