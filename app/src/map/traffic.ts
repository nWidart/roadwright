// The traffic overlay: every lane tinted by the time traffic is losing on it.
// The congestion overlay is drawn the same way, with every road tinted by how
// slow it is.

import { Container, Graphics, MeshSimple, Texture } from 'pixi.js';
import { eachLine, polyline } from './draw';
import { INK } from '../theme';

/** The thinnest that a lane is drawn, pixels. */
const THINNEST = 2.5;
/** The dark edge round every lane, which its colour stands out against: its
 *  width on each side in metres, and the least that is in pixels. */
const EDGE = 0.9;
const THINNEST_EDGE = 1;

class RoadLines {
  protected lanes: Float32Array = new Float32Array();
  private keep = (_lane: number) => true;
  zoom = 0;

  constructor(
    readonly layer: Container,
    private width: number | { at: number },
    private extra = 0,
  ) {}

  setLanes(lanes: Float32Array, keep: (lane: number) => boolean = () => true) {
    // Don't build all the overlays while the player is editing a road.
    this.lanes = lanes;
    this.keep = keep;
    this.zoom = 0;
  }

  protected eachLane(visit: (lane: number, from: number, to: number, width: number) => void) {
    const { lanes } = this;
    let index = 0;
    eachLine(lanes, this.extra, (from, to, at) => {
      const lane = index++;
      if (!this.keep(lane) || to - from < 4) return;
      const width = typeof this.width === 'number' ? this.width : lanes[at + 1 + this.width.at];
      visit(lane, from, to, width);
    });
  }

  position(index: number) {
    const { lanes } = this;
    let point: { x: number; y: number } | undefined;
    this.eachLane((lane, from, to) => {
      if (lane !== index) return;
      // Aim halfway between the middle two points, or at the middle point.
      const last = (to - from) / 2 - 1;
      const a = from + 2 * Math.floor(last / 2), b = from + 2 * Math.ceil(last / 2);
      point = { x: (lanes[a] + lanes[b]) / 2, y: (lanes[a + 1] + lanes[b + 1]) / 2 };
    });
    return point;
  }
}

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
export class TrafficOverlay extends RoadLines {
  private strips: Strip[] = [];
  private centre = new Float32Array();
  private offsets = new Float32Array();
  private meshes: MeshSimple[] = [];

  private build() {
    const { lanes } = this;
    this.strips = [];
    for (const mesh of this.meshes) {
      const geometry = mesh.geometry;
      mesh.destroy();
      geometry.destroy(true);
    }
    this.meshes = [];
    const centre: number[] = [], offsets: number[] = [], indices: number[] = [];
    this.eachLane((lane, from, to, width) => {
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

  draw(groups: Int8Array, zoom: number, bands: { color: number }[], filter: number) {
    if (!this.zoom) this.build();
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
      const band = groups[strip.lane];
      if (band === strip.band) continue;
      changed.add(strip.band);
      changed.add(band);
      strip.band = band;
    }
    meshes[0].visible = filter < 0;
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
      mesh.visible = (filter < 0 || filter === i) && mesh.geometry.indices.length > 0;
    }
  }
}

/** Pixi's Canvas renderer has no mesh pipe. Stroke the same centre lines
 *  in band order, with the busiest or slowest lanes on top. */
export class CanvasTrafficOverlay extends RoadLines {
  private paint?: Graphics;
  private bands?: { color: number }[];
  private filter = -1;
  private groups: Int8Array = new Int8Array();

  draw(groups: Int8Array, zoom: number, bands: { color: number }[], filter: number) {
    if (zoom === this.zoom && bands === this.bands && filter === this.filter &&
        groups.length === this.groups.length && groups.every((band, lane) => band === this.groups[lane])) return;
    this.zoom = zoom;
    this.bands = bands;
    this.filter = filter;
    this.groups = groups;
    const paint = this.paint ??= this.layer.addChild(new Graphics());
    paint.clear();
    const edge = Math.max(EDGE, THINNEST_EDGE / zoom);
    const lines = bands.map(() => new Map<number, number[]>());
    this.eachLane((lane, from, to, width) => {
      const band = groups[lane];
      const group = lines[band];
      if (!group || (filter >= 0 && filter !== band)) return;
      width = Math.max(width, THINNEST / zoom);
      const paths = group.get(width);
      if (paths) paths.push(from, to);
      else group.set(width, [from, to]);
    });
    const stroke = (band: number, color: number, extra: number) => {
      for (const [width, paths] of lines[band]) {
        for (let i = 0; i < paths.length; i += 2) polyline(paint, this.lanes, paths[i], paths[i + 1]);
        paint.stroke({ color, width: width + extra, cap: 'round', join: 'round' });
      }
    };
    if (filter < 0) bands.forEach((_, i) => stroke(i, INK, 2 * edge));
    bands.forEach(({ color }, i) => stroke(i, color, 0));
  }
}
