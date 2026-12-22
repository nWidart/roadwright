import { Container, FillGradient, Graphics, Matrix, type Texture } from 'pixi.js';
import { INK, ROAD_COLOURS, roadColour } from '../theme';
import { KERB, eachLine, polyline } from './draw';
import { FAR_KERB, drawMarkings } from './roads';

const AREA = 800;

// A texture belongs to a pair of paint colours. Only its transform
// depends on the road. Pixi can still have it bound after an undo.
const blends = new Map<string, Texture>();

export function pavementColour(start: number, end: number, x: number, y: number, u: number, v: number) {
  if (start === end || (x === u && y === v)) return start;
  const key = start + ':' + end;
  let texture = blends.get(key);
  if (!texture) {
    const gradient = new FillGradient({
      type: 'linear', textureSpace: 'global', wrapMode: 'clamp-to-edge',
      start: { x: 0, y: 0 }, end: { x: 1, y: 0 },
      colorStops: [{ offset: 0, color: start }, { offset: 1, color: end }],
    });
    gradient.buildGradient();
    texture = gradient.texture;
    blends.set(key, texture);
  }
  // Map the horizontal texture along traffic, in either direction.
  const matrix = new Matrix().scale(Math.hypot(u - x, v - y) / texture.width, 1)
    .rotate(Math.atan2(v - y, u - x)).translate(x, y);
  return { texture, matrix, textureSpace: 'global' as const };
}

interface Paint {
  surfaces: number[];
  junctions: number[];
  lines: number[];
}

function same(a: number[], b: number[]) {
  return a.length === b.length && a.every((value, i) => value === b[i]);
}

/** The simulation works out every junction afresh after an edit. Only
 *  replace the Pixi paths in areas where the resulting paint differs.
 *  Each strip stays whole, even when its far end lies in another area. */
export class RoadPaint {
  readonly kerbs = new Container();
  readonly distantKerbs = new Container();
  // A new lane or ramp begins inside the approach. Draw that overlap under
  // the existing surface so a faster road has no square tongue of paint.
  readonly tapers = new Container();
  // Faster roads cover the start of a slip road where the two overlap.
  readonly surfacesByColour = new Map(ROAD_COLOURS.map(color => [color, new Container()]));
  readonly markings = new Container();
  private areas = new Map<string, { paint: Paint; layers: Graphics[] }>();

  constructor(private laneWidth: number) {}

  draw(surfaces: Float32Array, junctions: Float32Array, lines: Float32Array) {
    const next = new Map<string, Paint>();
    function group(data: Float32Array, field: keyof Paint) {
      eachLine(data, { junctions: 4, surfaces: 3, lines: 2 }[field], (from, to, at) => {
        const point = field === 'junctions' ? at + 3 : from;
        const key = Math.floor(data[point] / AREA) + ',' + Math.floor(data[point + 1] / AREA);
        let area = next.get(key);
        if (!area) next.set(key, area = { surfaces: [], junctions: [], lines: [] });
        const values = area[field];
        for (let i = at; i < to; i++) values.push(data[i]);
      });
    }
    group(surfaces, 'surfaces');
    group(junctions, 'junctions');
    group(lines, 'lines');
    for (const [key, { paint, layers }] of this.areas) {
      const area = next.get(key);
      if (area && same(area.surfaces, paint.surfaces) && same(area.junctions, paint.junctions) &&
          same(area.lines, paint.lines)) continue;
      for (const layer of layers) layer.destroy();
      this.areas.delete(key);
    }
    for (const [key, paint] of next) {
      if (!this.areas.has(key)) this.areas.set(key, { paint, layers: this.paint(paint) });
    }
  }

  private paint({ surfaces, junctions, lines }: Paint) {
    const kerbs = this.kerbs.addChild(new Graphics());
    const distant = this.distantKerbs.addChild(new Graphics());
    const outlines = [[kerbs, KERB, INK], [distant, FAR_KERB, 0xffffff]] as const;
    const markings = this.markings.addChild(new Graphics());
    const tapers = this.tapers.addChild(new Graphics());
    const surfacesByColour = new Map(ROAD_COLOURS.map(color =>
      [color, this.surfacesByColour.get(color)!.addChild(new Graphics())]));
    // The surfaces between junctions, by how wide they are, to draw each
    // width in one go.
    type Coat = ReturnType<typeof pavementColour>;
    const byWidth = new Map<number, Map<Coat, [number, number][]>>();
    eachLine(surfaces, 3, (from, to, at) => {
      const width = surfaces[at + 2];
      const start = roadColour(surfaces[at + 1]), end = roadColour(surfaces[at + 3]);
      const color = pavementColour(start, end, surfaces[from], surfaces[from + 1], surfaces[to - 2], surfaces[to - 1]);
      const byColour = byWidth.get(width) ?? new Map<Coat, [number, number][]>();
      const lines = byColour.get(color) ?? [];
      lines.push([from, to]);
      byColour.set(color, lines);
      byWidth.set(width, byColour);
    });
    // All the outlines go under all the surfaces, so that roads run into each
    // other at a junction with no line between them.
    for (const [width, byColour] of byWidth) {
      for (const [color, lines] of byColour) {
        // A sweep sits below the highway where their surfaces overlap.
        const layer = typeof color !== 'number' || width < this.laneWidth * 2 ? tapers : surfacesByColour.get(color)!;
        for (const [from, to] of lines) {
          for (const [outline] of outlines) polyline(outline, surfaces, from, to);
          polyline(layer, surfaces, from, to);
        }
        layer.stroke({ width, ...(typeof color === 'number' ? { color } : color), join: 'round' });
      }
      for (const [outline, edge, color] of outlines) outline.stroke({ width: width + 2 * edge, color, join: 'round' });
    }
    // Where roads meet: the patch between the ends of their surfaces, and a
    // round one no wider than the narrowest road, which rounds off the outside
    // of a corner. A dead end has none: it stops square.
    eachLine(junctions, 4, (from, to, at) => {
      const [radius, x, y] = [junctions[at + 1], junctions[at + 3], junctions[at + 4]];
      const color = roadColour(junctions[at + 2]);
      const layer = surfacesByColour.get(color)!;
      const corners = junctions.slice(from, to);
      for (const [outline, edge, color] of outlines) {
        outline.poly(corners).fill(color).stroke({ width: 2 * edge, color, join: 'round' });
        outline.circle(x, y, radius + edge).fill(color);
      }
      // A dead end has two corners and no disc. Empty fills can
      // make Pixi read past the end of its WebGL index buffer.
      if (corners.length >= 6) layer.poly(corners).fill(color);
      if (radius > 0) layer.circle(x, y, radius).fill(color);
    });

    drawMarkings(markings, lines, this.laneWidth);
    return [kerbs, distant, tapers, markings, ...surfacesByColour.values()];
  }
}
