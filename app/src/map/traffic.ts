// The traffic overlay: every lane tinted by the time traffic is losing on it.
// The congestion overlay is drawn the same way, with every road tinted by how
// slow it is.

import { Container, MeshSimple, Texture } from 'pixi.js';
import { eachLine } from './draw';
import { DELAYS, INK, SLOWNESS, hex } from '../theme';

/** The thinnest that a lane is drawn, pixels. */
const THINNEST = 2.5;
/** The dark edge round every lane, which its colour stands out against: its
 *  width on each side in metres, and the least that is in pixels. */
const EDGE = 0.9;
const THINNEST_EDGE = 1;

interface Strip {
  lane: number;
  width: number;
  start: number;
  end: number;
  indices: Uint32Array;
  band: number;
}

/** One strip per lane. Each pair of vertices straddles the centre line.
 *  Keep their offsets at unit radius so zooming only changes widths. */
export class TrafficOverlay {
  private pending?: { lanes: Float32Array; keep: (lane: number) => boolean };
  private strips: Strip[] = [];
  private centre = new Float32Array();
  private offsets = new Float32Array();
  private meshes: MeshSimple[] = [];
  zoom = 0;

  constructor(
    readonly layer: Container,
    private width: number | { at: number },
    private bands: { upTo: number; color: number }[] = DELAYS,
    private extra = 0,
  ) {}

  setLanes(lanes: Float32Array, keep: (lane: number) => boolean = () => true) {
    // Don't build all the overlays while the player is editing a road.
    this.pending = { lanes, keep };
    this.zoom = 0;
  }

  private build(lanes: Float32Array, keep: (lane: number) => boolean) {
    this.strips = [];
    for (const mesh of this.meshes) {
      const geometry = mesh.geometry;
      mesh.destroy();
      geometry.destroy(true);
    }
    this.meshes = [];
    const centre: number[] = [], offsets: number[] = [], indices: number[] = [];
    let index = 0;
    eachLine(lanes, this.extra, (from, to, at) => {
      const lane = index++;
      if (!keep(lane) || to - from < 4) return;
      const width = typeof this.width === 'number' ? this.width : lanes[at + 1 + this.width.at];
      const start = centre.length;
      const first = indices.length;
      for (let i = from; i < to; i += 2) {
        const a = Math.max(from, i - 2), b = Math.min(to - 2, i + 2);
        const dx = lanes[b] - lanes[a], dy = lanes[b + 1] - lanes[a + 1];
        const length = Math.hypot(dx, dy) || 1;
        const x = dx / length, y = dy / length;
        function pair(along: number, across: number) {
          const v = centre.length / 2;
          if (centre.length > start) indices.push(v - 2, v - 1, v, v, v - 1, v + 1);
          centre.push(lanes[i], lanes[i + 1], lanes[i], lanes[i + 1]);
          offsets.push(x * along - y * across, y * along + x * across,
                       x * along + y * across, y * along - x * across);
        }
        // Short rounded ends keep the lanes touching at junctions.
        if (i === from) pair(-0.9, 0.4);
        pair(0, 1);
        if (i === to - 2) pair(0.9, 0.4);
      }
      this.strips.push({ lane, width, start, end: centre.length,
        indices: new Uint32Array(indices.slice(first)), band: -1 });
    });
    this.centre = new Float32Array(centre);
    this.offsets = new Float32Array(offsets);
    if (indices.length) this.mesh(INK, new Uint32Array(indices));
  }

  private mesh(color: number, indices: Uint32Array) {
    const mesh = new MeshSimple({ texture: Texture.WHITE, vertices: new Float32Array(this.centre.length), indices });
    mesh.autoUpdate = false;
    mesh.geometry.batchMode = 'no-batch';
    mesh.tint = color;
    this.meshes.push(this.layer.addChild(mesh));
  }

  draw(delays: Float32Array, zoom: number, bands = this.bands) {
    if (this.pending) {
      this.build(this.pending.lanes, this.pending.keep);
      this.pending = undefined;
    }
    const { meshes, strips, centre, offsets } = this;
    let resize = this.zoom !== zoom;
    this.zoom = zoom;
    if (!meshes.length) return;
    while (meshes.length <= bands.length) {
      this.mesh(bands[meshes.length - 1].color, new Uint32Array());
      resize = true;
    }
    if (resize) {
      const edge = Math.max(EDGE, THINNEST_EDGE / zoom);
      const outline = meshes[0].vertices, fill = meshes[1].vertices;
      for (const { start, end, width } of strips) {
        const radius = Math.max(width, THINNEST / zoom) / 2;
        for (let i = start; i < end; i++) {
          outline[i] = centre[i] + offsets[i] * (radius + edge);
          fill[i] = centre[i] + offsets[i] * radius;
        }
      }
      meshes[0].vertices = outline;
      for (let i = 1; i < meshes.length; i++) meshes[i].vertices = fill;
    }

    // One draw per colour, slower lanes last. Only move the indices
    // between colours when a lane crosses a threshold.
    const changed = new Set<number>();
    for (const strip of strips) {
      const band = bands.findIndex(({ upTo }) => delays[strip.lane] < upTo);
      if (band === strip.band) continue;
      changed.add(strip.band);
      changed.add(band);
      strip.band = band;
    }
    for (let i = 0; i < meshes.length - 1; i++) {
      const mesh = meshes[i + 1];
      if (bands[i]) mesh.tint = bands[i].color;
      if (changed.has(i)) {
        const group = strips.filter(strip => strip.band === i);
        const indices = new Uint32Array(group.reduce((sum, strip) => sum + strip.indices.length, 0));
        let offset = 0;
        for (const strip of group) {
          indices.set(strip.indices, offset);
          offset += strip.indices.length;
        }
        mesh.geometry.indices = indices;
      }
      mesh.visible = mesh.geometry.indices.length > 0;
    }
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
