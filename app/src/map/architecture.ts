import { INK, mix } from '../theme';
import { noise } from './draw';
import type { Faces, Vertex } from './solids';

export function ring(x: number, y: number, radius: number, height: number, count = 8): Vertex[] {
  return Array.from({ length: count }, (_, i) => {
    const angle = -i * Math.PI * 2 / count;
    return [x + radius * Math.cos(angle), y + radius * Math.sin(angle), height];
  });
}

/** A rounded shrub: a low ring, a wide middle and a smaller top towards
 *  the light. */
export function shrub(faces: Faces, x: number, y: number, r: number, high: number, seed: number, crown: number, light: number) {
  const foot = ring(x, y, r * 0.72, 0, 6).reverse();
  const middle = ring(x, y, r, high * 0.48, 6).reverse();
  const top = ring(x - r * 0.12, y - r * 0.12, r * 0.55, high, 6).reverse();
  for (let i = 0; i < 6; i++) {
    middle[i][2] += r * (noise(seed + i) - 0.5) * 0.4;
    top[i][2] -= r * noise(seed + i + 6) * 0.25;
  }
  faces.sides(foot, middle, crown);
  faces.sides(middle, top, light);
  faces.face(light, top);
}

/** The highest ridge of a one-floor home, m. With its chimney it stays
 *  under a road one level (9 m) up, so the road reads as above the roof. */
const LOW_RIDGE = 8.4;

/** Local X points towards the street, local Y runs along it. */
export function house(faces: Faces, x: number, y: number, facing: number, d: number, w: number,
  height: number, roof: number, kind: number, gable?: boolean) {
  const c = Math.cos(facing), s = Math.sin(facing);
  const point = (u: number, v: number, h: number): Vertex => [x + c * u - s * v, y + s * u + c * v, h];
  const rect = (u: number, v: number, a: number, b: number, h: number) =>
    [point(u + a, v + b, h), point(u + a, v - b, h), point(u - a, v - b, h), point(u - a, v + b, h)];
  const walls = [0xffedcc, 0xfff3d9, 0xc3e6f4, 0xe7d5bc][kind];
  const floors = kind === 3 ? 1 : Math.max(1, Math.round(height / 4));
  // Taller buildings gather a wider shade round their foot.
  faces.contact(rect(0, 0, d, w, 0), Math.min(3, 1.6 + height * 0.06));
  faces.sides(rect(0, 0, d, w, 0), rect(0, 0, d, w, height), walls, floors, kind === 2 || kind === 1);
  // A recessed entry and a short canopy over the front door.
  const entrance = Math.min(w * 0.26, kind === 0 ? 0.85 : 2);
  faces.face(INK, [point(d + 0.04, -entrance, 0), point(d + 0.04, entrance, 0),
    point(d + 0.04, entrance, 2.7), point(d + 0.04, -entrance, 2.7)]);
  faces.block(rect(d + 0.5, 0, 0.65, entrance * 1.4, 2.7), 0.25, INK, roof);

  const edge = rect(0, 0, d + 0.38, w + 0.38, height);
  if (gable !== undefined) {
    // Roll the four corners along by one to turn the ridge through 90°.
    if (gable) edge.push(edge.shift()!);
    const [a, b, e, f] = edge;
    const highest = kind === 0 && floors === 1 ? LOW_RIDGE - height : 4.5;
    const rise = Math.min(4.5, highest, (gable ? w : d) * 0.65);
    const ridge = (l: Vertex, r: Vertex): Vertex => [(l[0] + r[0]) / 2, (l[1] + r[1]) / 2, height + rise];
    const left = ridge(a, f), right = ridge(b, e);
    const light = (a[0] + b[0] - 2 * x + a[1] + b[1] - 2 * y) / (gable ? w : d);
    const slope = (amount: number) => mix(roof, amount > 0 ? INK : 0xffffff, Math.abs(amount) * 0.1);
    faces.face(slope(light), [a, b, right, left]);
    faces.face(slope(-light), [e, f, left, right]);
    faces.face(mix(walls, INK, 0.12), [a, left, f]);
    faces.face(mix(walls, INK, 0.24), [b, right, e]);
    if (kind === 0) {
      faces.block(rect(-d * 0.42, w * 0.44, 0.52, 0.52, height), rise + 0.55, 0xb26951, 0xffdfbb);
    }
    return;
  }

  faces.block(edge, 0.55, INK, roof);
  faces.face(mix(roof, 0xffffff, 0.26), rect(0, 0, d - 0.6, w - 0.6, height + 0.6));
  if (kind === 1) {
    // A red and cream awning along the shopfront.
    for (let i = -4; i <= 4; i++) {
      const col = i % 2 ? 0xfff5dc : 0xf16649;
      faces.block(rect(d + 0.95, i * w / 5, 1.15, w / 10, 3.2), 0.45, col);
    }
  }
  if (kind === 3) {
    for (let i = -2; i <= 2; i++) {
      faces.block(rect(0, i * w * 0.32, d * 0.86, w * 0.07, height + 0.6), 0.6, INK, 0xd4e7e8);
    }
  } else {
    faces.block(rect(-d * 0.28, w * 0.36, d * 0.3, w * 0.24, height + 0.6), 1.2, 0xb0becb, 0xe7eef2);
    faces.block(rect(d * 0.3, -w * 0.34, d * 0.38, w * 0.17, height + 0.6), 0.4, INK, 0x527899);
  }
}
