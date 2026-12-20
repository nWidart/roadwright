import { INK, mix } from '../theme';

export type Vertex = [x: number, y: number, z: number];

export class Faces {
  vertices: number[] = [];
  indices: number[] = [];
  paint: number[] = [];
  windows: number[] = [];

  face(colour: number, points: Vertex[], columns = 0, rows = 0, style = 0, start = 0) {
    const first = this.vertices.length / 3;
    for (let i = 0; i < points.length; i++) {
      this.vertices.push(...points[i]);
      this.paint.push((colour >> 16) / 255, ((colour >> 8) & 255) / 255, (colour & 255) / 255);
      this.windows.push(i === 1 || i === 2 ? columns : start, i >= 2 ? rows : 0, style);
      if (i >= 2) this.indices.push(first, first + i - 1, first + i);
    }
  }

  /** Connect two clockwise outlines, lit from the north west. */
  sides(base: Vertex[], top: Vertex[], colour: number, floors = 0, glass = false) {
    base.forEach((a, i) => {
      const j = (i + 1) % base.length, b = base[j];
      const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
      const shade = 0.22 + 0.15 * (b[0] - a[0] + a[1] - b[1]) / length;
      this.face(mix(colour, INK, shade), [a, b, top[j], top[i]],
        Math.max(1, Math.round(length / 3.5)), floors, floors ? glass ? 2 : 1 : 0);
    });
  }

  block(base: Vertex[], height: number, colour: number, roof = colour) {
    const top = base.map(([x, y, z]): Vertex => [x, y, z + height]);
    this.sides(base, top, colour);
    this.face(roof, top);
  }
}
