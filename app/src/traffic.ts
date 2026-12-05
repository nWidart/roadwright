// The traffic overlay: every lane tinted by the time traffic is losing on it.

import type { Graphics } from 'pixi.js';
import { polyline } from './draw';
import { DELAYS, INK } from './theme';

/** The thinnest that a lane is drawn, pixels. */
const THINNEST = 2.5;
/** The dark edge round every lane, which its colour stands out against: its
 *  width on each side in metres, and the least that is in pixels. */
const EDGE = 0.9;
const THINNEST_EDGE = 1;

export class TrafficOverlay {
  /** Every lane as the simulation lays them out: for each, the number of
   *  points, then the points. */
  private lanes: Float32Array = new Float32Array();
  /** Where the points of each lane start and end in `lanes`. */
  private spans: [number, number][] = [];
  /** Pixels per metre that the lanes were last drawn for. */
  zoom = 0;

  constructor(
    private layer: Graphics,
    /** Width that a lane is drawn, m. */
    private width: number,
  ) {}

  /** Call when the roads change. */
  setLanes(lanes: Float32Array) {
    this.lanes = lanes;
    this.spans = [];
    for (let at = 0; at < lanes.length; ) {
      const to = at + 1 + 2 * lanes[at];
      this.spans.push([at + 1, to]);
      at = to;
    }
  }

  /** Draws every lane in the colour of the time lost on it: one value of
   *  `delays` for each lane, in seconds. `zoom` is in pixels per metre. */
  draw(delays: Float32Array, zoom: number) {
    const { layer, lanes, spans } = this;
    this.zoom = zoom;
    // Lanes stay wide enough to see with the whole town in view. The two
    // lanes of a road then overlap, and the slower one shows: it is drawn
    // later.
    const width = Math.max(this.width, THINNEST / zoom);
    const edge = Math.max(EDGE, THINNEST_EDGE / zoom);
    layer.clear();
    for (const [start, end] of spans) polyline(layer, lanes, start, end);
    layer.stroke({ width: width + 2 * edge, color: INK, cap: 'round', join: 'round' });
    DELAYS.forEach(({ upTo, color }, step) => {
      const from = step === 0 ? -Infinity : DELAYS[step - 1].upTo;
      let any = false;
      spans.forEach(([start, end], lane) => {
        if (delays[lane] < from || delays[lane] >= upTo) return;
        polyline(layer, lanes, start, end);
        any = true;
      });
      if (any) layer.stroke({ width, color, cap: 'round', join: 'round' });
    });
  }
}

/** The key to the colours of the lanes: what the first and the last
 *  stand for. */
export const TRAFFIC_KEY = DELAYS.map(({ color }, step) => {
  const slowest = DELAYS[DELAYS.length - 2].upTo;
  const words = step === 0 ? 'no time lost' : step === DELAYS.length - 1 ? `over ${slowest} s lost` : '';
  return { color, words };
});

/** Fills a list with the key to an overlay: a square of each colour, with
 *  what it stands for. `about` says what the colours are of. */
export function showKey(list: HTMLElement, about: string, key: { color: number; words: string }[]) {
  if (list.getAttribute('aria-label') === about) return;
  list.setAttribute('aria-label', about);
  list.replaceChildren(
    ...key.map(({ color, words }) => {
      const item = document.createElement('li');
      const square = document.createElement('span');
      square.style.background = `#${color.toString(16).padStart(6, '0')}`;
      item.append(square, words);
      return item;
    }),
  );
}
