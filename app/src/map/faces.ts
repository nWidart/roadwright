import { INK, mix } from '../theme';

export type Vertex = [x: number, y: number, z: number];

/** How a vertex takes the light, as three numbers. The first is 1 on a
 *  wall, 0 on a roof or other level face, and between them on a steep
 *  slope; -1 marks a contact shade on the ground. The second is how much a
 *  wall faces the sun, from -1 to 1. The third is the strength of a contact
 *  shade, from 1 at the wall to 0 at its outer edge. */
const CONTACT = -1;

/** Faces steeper than this count as walls in full. */
const STEEP = 0.4;
/** Faces flatter than this count as level. A roof pitch of 35° is level. */
const LEVEL = 0.8;

export class Faces {
  vertices: number[] = [];
  indices: number[] = [];
  paint: number[] = [];
  windows: number[] = [];
  light: number[] = [];
  /** Triangles of the contact shades, kept apart from `indices` so that
   *  they cast no shadow and picking never finds them. */
  shade: number[] = [];

  /** `sun` says how much a wall faces the light. Only `sides` knows it. */
  face(colour: number, points: Vertex[], columns = 0, rows = 0, style = 0, start = 0, sun = 0) {
    const first = this.vertices.length / 3;
    const wall = upright(points);
    for (let i = 0; i < points.length; i++) {
      this.vertices.push(...points[i]);
      this.addPaint(colour);
      this.windows.push(i === 1 || i === 2 ? columns : start, i >= 2 ? rows : 0, style);
      this.light.push(wall, wall && sun, 0);
      if (i >= 2) this.indices.push(first, first + i - 1, first + i);
    }
  }

  /** A face with its own colour at each corner, lit evenly, like a level
   *  face, whatever way it leans. */
  shaded(points: Vertex[], colours: number[]) {
    const first = this.vertices.length / 3;
    points.forEach((point, i) => {
      this.vertices.push(...point);
      this.addPaint(colours[i]);
      this.windows.push(0, 0, 0);
      this.light.push(0, 0, 0);
      if (i >= 2) this.indices.push(first, first + i - 1, first + i);
    });
  }

  private addPaint(colour: number) {
    this.paint.push((colour >> 16) / 255, ((colour >> 8) & 255) / 255, (colour & 255) / 255);
  }

  /** Connect two clockwise outlines, lit from the north west. */
  sides(base: Vertex[], top: Vertex[], colour: number, floors = 0, glass = false) {
    base.forEach((a, i) => {
      const j = (i + 1) % base.length, b = base[j];
      const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
      const towards = (b[0] - a[0] + a[1] - b[1]) / length;
      const shade = 0.22 + 0.15 * towards;
      this.face(mix(colour, INK, shade), [a, b, top[j], top[i]],
        Math.max(1, Math.round(length / 3.5)), floors, floors ? glass ? 2 : 1 : 0, 0,
        length ? -towards * Math.SQRT1_2 : 0);
    });
  }

  block(base: Vertex[], height: number, colour: number, roof = colour) {
    const top = base.map(([x, y, z]): Vertex => [x, y, z + height]);
    this.sides(base, top, colour);
    this.face(roof, top);
  }

  /** A soft shade on the ground round a convex footprint, strongest at the
   *  wall and gone `reach` metres out, so the building sits on the ground. */
  contact(base: Vertex[], reach: number) {
    const n = base.length;
    if (n < 3) return;
    const first = this.vertices.length / 3;
    const [cx, cy] = base.reduce(([x, y], p) => [x + p[0] / n, y + p[1] / n], [0, 0]);
    // The outward normal of the side from corner i to the next corner.
    const normals = base.map((a, i) => {
      const b = base[(i + 1) % n];
      const length = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      let [nx, ny] = [(b[1] - a[1]) / length, (a[0] - b[0]) / length];
      if (nx * (a[0] + b[0] - 2 * cx) + ny * (a[1] + b[1] - 2 * cy) < 0) [nx, ny] = [-nx, -ny];
      return [nx, ny];
    });
    base.forEach(([x, y], i) => {
      // Meet both neighbouring sides at the full reach.
      const [ax, ay] = normals[(i + n - 1) % n], [bx, by] = normals[i];
      const scale = reach / Math.max(0.5, 1 + ax * bx + ay * by);
      const outer: Vertex = [x + (ax + bx) * scale, y + (ay + by) * scale, 0];
      this.vertices.push(x, y, 0, ...outer);
      this.paint.push(0, 0, 0, 0, 0, 0);
      this.windows.push(0, 0, 0, 0, 0, 0);
      this.light.push(CONTACT, 0, 1, CONTACT, 0, 0);
      const j = (i + 1) % n;
      this.shade.push(first + 2 * i, first + 2 * j, first + 2 * j + 1,
        first + 2 * i, first + 2 * j + 1, first + 2 * i + 1);
    });
  }
}

/** 1 for a wall, 0 for a level face, from the steepness of its normal. */
function upright(points: Vertex[]) {
  let nx = 0, ny = 0, nz = 0;
  for (let i = 0; i < points.length; i++) {
    const [x, y, z] = points[i], [u, v, w] = points[(i + 1) % points.length];
    nx += (y - v) * (z + w);
    ny += (z - w) * (x + u);
    nz += (x - u) * (y + v);
  }
  const size = Math.hypot(nx, ny, nz);
  if (size < 1e-9) return 0;
  const up = Math.abs(nz) / size;
  return Math.min(1, Math.max(0, (LEVEL - up) / (LEVEL - STEEP)));
}
