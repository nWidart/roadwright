// Where drivers lose the most time: a ring over each of the worst junctions
// that fills as the time lost there grows, as Mini Motorways does, and a
// short list of them under the town status. Each has a number, worst
// first, on its ring and in the list. A click on one in the list moves the
// camera there.

import { Container, Graphics } from 'pixi.js';
import { mapBadge } from './badge';
import { DELAYS, INK, PAPER, hex } from '../theme';

/** How many of the worst junctions are shown. */
export const SHOWN = 3;
/** Time lost at a junction that fills its ring, s a minute: as if ten
 *  cars stood there all the time. */
const FULL = 600;
/** The ring, in pixels so that it reads at every zoom: its radius, the
 *  width of its band and of the ink round it. Close up, the ring is at
 *  least `AROUND` metres across, so that it goes round the junction. */
const RADIUS = 13;
const AROUND = 13;
const BAND = 5;
const OUTLINE = 1.5;
/** How far a ring reaches from its middle, px, at `zoom` pixels a metre. */
export function ringReach(zoom: number): number {
  return Math.max(RADIUS, AROUND * zoom) + BAND / 2 + OUTLINE;
}
const TRACK = PAPER;
/** The badge with the number of a ring, on the ring up and to the right:
 *  its radius and the size of its number, px. */
const BADGE = 8;
const NUMBER = 11;
/** The colour of the band, by the share of the ring it fills: less than
 *  `upTo`. The slowest colours of the traffic overlay. */
const FILLS = [0.5, 1, Infinity].map((upTo, step) => ({ upTo, color: DELAYS[DELAYS.length - 3 + step].color }));

export interface Junction {
  x: number;
  y: number;
  level: number;
  /** Time drivers lose there, s a minute. */
  lost: number;
}

/** The junctions as `Sim.worst_junctions` gives them. */
export function readJunctions(values: Float32Array): Junction[] {
  const junctions: Junction[] = [];
  for (let at = 0; at + 3 < values.length; at += 4) {
    const [x, y, level, lost] = values.subarray(at, at + 4);
    junctions.push({ x, y, level, lost });
  }
  return junctions;
}

/** How much of its ring a junction fills, from 0 to 1. */
function share(junction: Junction): number {
  return Math.min(1, junction.lost / FULL);
}

function fillColor(junction: Junction): number {
  return FILLS.find(({ upTo }) => share(junction) < upTo)!.color;
}

/** What one junction in the list says: time lost as the cars it is worth,
 *  since time lost each minute, over a minute, is the cars held up there
 *  at any time. */
export function words(junction: Junction): string {
  const cars = Math.round(junction.lost / 60);
  return `${cars} ${cars === 1 ? 'car' : 'cars'} held up`;
}

const NUMBER_STYLE = {
  fontFamily: 'ui-rounded, Arial Rounded MT Bold, sans-serif',
  fontSize: NUMBER,
  fontWeight: '800',
  fill: TRACK,
} as const;

/** A layer for the rings of one level: their drawing, then a number for
 *  each over it. */
export class RingLayer extends Container {
  readonly marks = this.addChild(new Graphics());
  private readonly numbers: ReturnType<typeof mapBadge>[] = [];

  constructor(private map: Container) { super(); }

  clear() {
    this.marks.clear();
    for (const { badge } of this.numbers) badge.visible = false;
  }

  number(rank: number, x: number, y: number) {
    let number = this.numbers.find(({ badge }) => !badge.visible);
    if (!number) {
      number = mapBadge(this.map, { style: NUMBER_STYLE, resolution: 3 });
      number.circle.circle(0, 0, BADGE).fill(INK).stroke({ width: OUTLINE, color: TRACK });
      this.addChild(number.badge);
      this.numbers.push(number);
    }
    number.badge.visible = true;
    number.label.text = String(rank);
    number.badge.position.set(x, y);
  }
}

/** Draws the ring over each junction, with its number, on the layer for
 *  its level. `layers` has a layer for each level, from the ground up;
 *  `pixel` is the size of a pixel, m. */
export function drawRings(layers: RingLayer[], junctions: Junction[], pixel: number) {
  for (const layer of layers) layer.clear();
  const radius = Math.max(RADIUS * pixel, AROUND);
  junctions.forEach((junction, index) => {
    const layer = layers[Math.min(junction.level, layers.length - 1)];
    const { marks } = layer;
    const { x, y } = junction;
    marks.circle(x, y, radius).stroke({ width: (BAND + 2 * OUTLINE) * pixel, color: INK });
    marks.circle(x, y, radius).stroke({ width: BAND * pixel, color: TRACK });
    // Clockwise from the top, as a clock fills.
    const start = -Math.PI / 2;
    const end = start + 2 * Math.PI * share(junction);
    marks
      .moveTo(x + radius * Math.cos(start), y + radius * Math.sin(start))
      .arc(x, y, radius, start, end)
      .stroke({ width: BAND * pixel, color: fillColor(junction), cap: 'butt' });
    const badgeX = x + radius * Math.SQRT1_2;
    const badgeY = y - radius * Math.SQRT1_2;
    layer.number(index + 1, badgeX, badgeY);
  });
}

/** How each junction in the list is named, worst first. */
const RANKS = ['Worst junction', 'Second worst junction', 'Third worst junction'];

/** The list of the worst junctions in `card`: a button for each that calls
 *  `go` with it. The buttons stay as they are while the junctions in them
 *  change, so that a click or the keyboard focus is not lost. */
export class LostList {
  private junctions: Junction[] = [];
  private readonly list: HTMLOListElement;

  constructor(
    private readonly card: HTMLElement,
    private readonly go: (junction: Junction) => void,
  ) {
    this.list = card.querySelector('ol')!;
  }

  show(junctions: Junction[]) {
    this.junctions = junctions;
    this.card.hidden = junctions.length === 0;
    while (this.list.children.length > junctions.length) this.list.lastElementChild!.remove();
    while (this.list.children.length < junctions.length) {
      const index = this.list.children.length;
      const button = Object.assign(document.createElement('button'), { type: 'button' });
      const rank = Object.assign(document.createElement('span'), { className: 'lost-rank', textContent: String(index + 1) });
      rank.ariaHidden = 'true';
      const ring = Object.assign(document.createElement('span'), { className: 'lost-ring' });
      button.append(rank, ring, document.createTextNode(''));
      // The junction the button showed when it was pressed: the list may
      // change before it is let go.
      let pressed: Junction | undefined;
      button.addEventListener('pointerdown', () => (pressed = this.junctions[index]));
      button.addEventListener('click', (event) => {
        // A click from the keyboard has no press before it.
        this.go((event.detail > 0 && pressed) || this.junctions[index]);
        pressed = undefined;
      });
      const item = document.createElement('li');
      item.append(button);
      this.list.append(item);
    }
    junctions.forEach((junction, index) => {
      const button = this.list.children[index].firstElementChild as HTMLButtonElement;
      const ring = button.querySelector<HTMLElement>('.lost-ring')!;
      ring.style.setProperty('--fill', `${share(junction) * 100}%`);
      ring.style.setProperty('--color', hex(fillColor(junction)));
      const text = words(junction);
      button.lastChild!.textContent = text;
      button.ariaLabel = `${index + 1}. ${RANKS[index] ?? 'Junction'}, ${text}: show on the map`;
    });
  }
}

/** What the list says, to tell when it needs to be drawn again. */
export function listKey(junctions: Junction[]): string {
  return junctions
    .map((junction) => `${junction.x} ${junction.y} ${words(junction)} ${Math.round(share(junction) * 20)}`)
    .join('\n');
}
