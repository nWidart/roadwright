// The traffic overlay: every lane tinted by the time traffic is losing on it.
// The congestion overlay is drawn the same way, with every road tinted by how
// slow it is.

import type { Graphics } from 'pixi.js';
import { eachLine, polyline } from './draw';
import { DELAYS, INK, SLOWNESS, hex } from '../theme';

/** The thinnest that a lane is drawn, pixels. */
const THINNEST = 2.5;
/** The dark edge round every lane, which its colour stands out against: its
 *  width on each side in metres, and the least that is in pixels. */
const EDGE = 0.9;
const THINNEST_EDGE = 1;

export class TrafficOverlay {
  /** Every lane as the simulation lays them out: for each, the number of
   *  points, `extra` more values, then the points. */
  private lanes: Float32Array = new Float32Array();
  /** The lanes by the width they are drawn, m: for each, its number and
   *  where its points start and end in `lanes`. */
  private byWidth = new Map<number, { lane: number; from: number; to: number }[]>();
  /** Pixels per metre that the lanes were last drawn for. */
  zoom = 0;

  constructor(
    readonly layer: Graphics,
    /** Width that a lane is drawn, m, or which of its `extra` values is. */
    private width: number | { at: number },
    /** The colour for each value, by the least value it is for. */
    private bands: { upTo: number; color: number }[] = DELAYS,
    /** Values that come after the number of points of each lane. */
    private extra = 0,
  ) {}

  /** Call when the roads change. Only the lanes that `keep` keeps, by
   *  their number, are drawn. */
  setLanes(lanes: Float32Array, keep: (lane: number) => boolean = () => true) {
    const { width } = this;
    this.lanes = lanes;
    this.byWidth.clear();
    let lane = 0;
    eachLine(lanes, this.extra, (from, to, at) => {
      if (!keep(lane)) return void lane++;
      const wide = typeof width === 'number' ? width : lanes[at + 1 + width.at];
      const group = this.byWidth.get(wide) ?? [];
      group.push({ lane: lane++, from, to });
      this.byWidth.set(wide, group);
    });
  }


  /** Draws every lane in the colour of its value: one value of `delays`
   *  for each lane, by default the seconds lost on it. `zoom` is in pixels
   *  per metre. */
  draw(delays: Float32Array, zoom: number, bands = this.bands) {
    const { layer, lanes, byWidth } = this;
    this.zoom = zoom;
    // Lanes stay wide enough to see with the whole town in view. The two
    // lanes of a road then overlap, and the slower one shows: it is drawn
    // later.
    const edge = Math.max(EDGE, THINNEST_EDGE / zoom);
    layer.clear();
    for (const [wide, group] of byWidth) {
      for (const { from, to } of group) polyline(layer, lanes, from, to);
      layer.stroke({ width: Math.max(wide, THINNEST / zoom) + 2 * edge, color: INK, cap: 'round', join: 'round' });
    }
    // The colour of each lane, then each colour drawn width by width.
    const band = Array.from(delays, (delay) => bands.findIndex(({ upTo }) => delay < upTo));
    bands.forEach(({ color }, step) => {
      for (const [wide, group] of byWidth) {
        const these = group.filter(({ lane }) => band[lane] === step);
        if (these.length === 0) continue;
        for (const { from, to } of these) polyline(layer, lanes, from, to);
        layer.stroke({ width: Math.max(wide, THINNEST / zoom), color, cap: 'round', join: 'round' });
      }
    });
  }
}

/** The key to a scale of colours: what the first and the last stand for.
 *  `last` is given the least value of the last colour. */
function keyFor(bands: { upTo: number; color: number }[], first: string, last: (from: number) => string) {
  return bands.map(({ color }, step) => {
    const words = step === 0 ? first : step === bands.length - 1 ? last(bands[step - 1].upTo) : '';
    return { color, words };
  });
}

/** The key to the colours of the lanes. */
export const TRAFFIC_KEY = keyFor(DELAYS, 'no time lost', (slowest) => `over ${slowest} s lost`);

/** The key to the colours of the congestion overlay. */
export const CONGESTION_KEY = keyFor(SLOWNESS, 'flows freely', (slowest) => `over ${slowest}× as slow`);

/** Fills a list with the key to an overlay: a square of each colour, with
 *  what it stands for. `about` says what the colours are of. */
export function showKey(list: HTMLElement, about: string, key: { color: number; words: string }[]) {
  if (list.getAttribute('aria-label') === about) return;
  list.setAttribute('aria-label', about);
  list.classList.toggle('discrete', key.every(({ words }) => words.length > 0));
  list.replaceChildren(
    ...key.map(({ color, words }) => {
      const item = document.createElement('li');
      const square = document.createElement('span');
      square.style.background = hex(color);
      item.append(square, words);
      return item;
    }),
  );
}
