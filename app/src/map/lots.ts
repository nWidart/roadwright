// Details below the roofs. All distances are measured from the centre of
// the plot, first towards the road, then along it.
import { noise, type Fills } from './draw';
import type { Faces, Vertex } from './solids';
import { ring } from './architecture';
import { GRASS, INK, LOTS, ROUGH, STREET, TREES, mix } from '../theme';

const PAVING = [LOTS, 0xefd2a1, 0xc3d3de, 0xb5aba2];
const FLOWERS = [0xff9eb5, 0xfff1a8, 0xffffff, 0xf7b267];
interface Lot {
  faces?: Faces;
  /** The hedges and flower beds, apart from the home. */
  garden?: Faces;
  at2: (forward: number, along: number) => [number, number];
  pads: Fills;
  objects: Fills;
  accents: Fills;
  part: (forward: number, along: number, halfDeep: number, halfWide: number) => number[];
  round: (forward: number, along: number, radius: number) => number[];
  wide: number;
  deep: number;
}

export function paving(kind: number, shade: number) {
  return shade < 0.5 ? PAVING[kind] : mix(PAVING[kind], STREET, 0.18);
}

function slab(lot: Lot, f: number, a: number, d: number, w: number, z = 0): Vertex[] {
  return [[d, w], [d, -w], [-d, -w], [-d, w]].map(([x, y]) => [...lot.at2(f + x, a + y), z]);
}

/** Leave the entrance clear between two rows of wheel stops. Put the
 *  lighting on the outer corners, out of the way of the cars. */
export function parkingEdge(lot: Lot, f: number, d: number, w: number, side: number, aisle: number) {
  const { faces } = lot;
  if (!faces) return;
  const kerb = 0xd4d3c7;
  faces.block(slab(lot, f, side * (w + 0.17), d + 0.32, 0.17), 0.28, kerb);
  faces.block(slab(lot, f + d + 0.15, side * (w + aisle) / 2, 0.15, (w - aisle) / 2), 0.22, kerb);
  const along = side * (w - 0.2);
  faces.block(slab(lot, f + d - 0.44, along, 0.38, 0.38), 0.52, 0xa2acb0);
  faces.block(slab(lot, f + d - 0.44, along, 0.09, 0.09, 0.52), 4.2, INK);
  faces.block(slab(lot, f + d - 0.79, along, 0.52, 0.24, 4.6), 0.22, 0xffe6a1, INK);
}

export function wheelStop(lot: Lot, f: number, a: number, wide: number) {
  lot.faces?.block(slab(lot, f, a, 0.14, wide), 0.16, 0xffce68);
}

export function shrub(lot: Lot, f: number, a: number, radius: number) {
  const { objects, accents, round } = lot;
  if (lot.faces) {
    const [x, y] = lot.at2(f, a);
    const top = ring(x, y, radius * 0.65, radius * 0.85);
    lot.faces.sides(ring(x, y, radius, 0), top, TREES[1].crown);
    lot.faces.face(TREES[0].light, top);
  }
  objects.add(TREES[1].crown, round(f, a, radius));
  accents.add(TREES[0].light, round(f, a, radius * 0.64));
}

/** A low clipped hedge, flat on the map and standing in 3D. */
export function hedge(lot: Lot, f: number, a: number, d: number, w: number) {
  lot.pads.add(0x508651, lot.part(f, a, d, w));
  lot.garden?.block(slab(lot, f, a, d, w), 0.9, 0x508651, 0x5e9c58);
}

// A footway across the front of the plot, broken at the drive.
export function footway(lot: Lot, drive: number) {
  const { pads, part, wide, deep } = lot;
  const span = (wide - drive) / 2;
  if (span <= 0) return;
  for (const side of [-1, 1]) {
    pads.add(0xf1e8d2, part(deep * 0.965, side * (wide - span), deep * 0.035, span));
  }
}

// One free loading door and pallets waiting at the other.
export function loadingBay(lot: Lot, side: number, cargo: number, count: number) {
  const { pads, objects, accents, part, wide, deep } = lot;
  pads.add(0x8e8990, part(deep * 0.64, 0, deep * 0.29, wide * 0.91));
  for (const bay of [-0.75, -0.33, 0.33, 0.75]) {
    pads.add(0xf6d589, part(deep * 0.63, wide * bay, deep * 0.23, 0.26));
  }
  const along = side * wide * 0.54;
  const { faces } = lot;
  for (let i = 0; i < count; i++) {
    const a = -along + (i % 2 - 0.5) * wide * 0.17;
    const f = deep * (0.54 + Math.floor(i / 2) * 0.21);
    faces?.block(slab(lot, f, a, deep * 0.092, wide * 0.074), 1.25, cargo);
    faces?.face(0xffedc4, slab(lot, f, a, deep * 0.092, wide * 0.012, 1.27));
    objects.add(cargo, part(f, a, deep * 0.092, wide * 0.074));
    accents.add(0xffedc4, part(f, a, deep * 0.092, wide * 0.012));
  }
}

/** A rectangle with round corners, `d` towards the road and `w` along it. */
function rounded(lot: Lot, d: number, w: number, r: number): number[] {
  const points: number[] = [];
  const corners = [[d - r, w - r], [-(d - r), w - r], [-(d - r), -(w - r)], [d - r, -(w - r)]];
  corners.forEach(([f, a], corner) => {
    for (let k = 0; k <= 3; k++) {
      const turn = (corner + k / 3) * Math.PI / 2;
      points.push(...lot.at2(f + r * Math.cos(turn), a + r * Math.sin(turn)));
    }
  });
  return points;
}

/** The mown ground of a plot, `margin` metres beyond it. In the tilted
 *  view `edges`, under the lots, eases it into the meadow: two grassy rims
 *  fade its edge and tufts of long grass break the straight line along the
 *  sides and back. The road covers the front edge. */
export function lotGround(lot: Lot, gardens: Fills, edges: Fills | undefined, colour: number, seed: number,
  margin: number) {
  const { wide, deep } = lot;
  const [d, w] = [deep + margin, wide + margin];
  gardens.add(colour, lot.part(0, 0, d, w));
  if (!edges) return;
  const rim = mix(colour, ROUGH, 0.72);
  edges.add(rim, rounded(lot, d + 1.3, w + 1.3, 2.4), 0.18);
  edges.add(rim, rounded(lot, d + 0.65, w + 0.65, 1.7), 0.32);
  const tuft = mix(colour, GRASS, 0.8);
  // Walk the back and both sides, a clump every few metres.
  const sides: [number, number, number, number][] = [
    [-d, -w, -d, w], [-d, w, d - 2, w], [-d, -w, d - 2, -w],
  ];
  let count = 0;
  for (const [f0, a0, f1, a1] of sides) {
    const length = Math.hypot(f1 - f0, a1 - a0);
    for (let at = 1.5; at < length - 1; at += 3.2) {
      const n = noise(seed + 101 + count++);
      if (n < 0.3) continue;
      const t = (at + (n - 0.5) * 1.6) / length;
      const radius = 0.7 + 0.6 * noise(seed + 211 + count);
      edges.add(n > 0.82 ? ROUGH : tuft, clump(lot, f0 + (f1 - f0) * t, a0 + (a1 - a0) * t, radius, seed + count));
    }
  }
}

/** Two small beds of flowers at the back corners of a garden, in 3D only. */
export function flowerBeds(lot: Lot, seed: number) {
  const { garden: faces, wide, deep } = lot;
  if (!faces) return;
  for (const side of [-1, 1]) {
    if (noise(seed + 71 + side) < 0.35) continue;
    const [x, y] = lot.at2(-deep * 0.8, side * wide * 0.86);
    faces.block(ring(x, y, 0.9, 0, 7), 0.22, TREES[1].crown, TREES[0].crown);
    for (let i = 0; i < 4; i++) {
      const turn = i * 1.7 + seed;
      const petal = FLOWERS[Math.floor(noise(seed + i + 13 * side) * FLOWERS.length)];
      faces.block(ring(x + 0.5 * Math.cos(turn), y + 0.5 * Math.sin(turn), 0.2, 0.22, 5), 0.14, petal);
    }
  }
}

/** An uneven blob of long grass. */
function clump(lot: Lot, f: number, a: number, radius: number, seed: number): number[] {
  const points: number[] = [];
  for (let i = 0; i < 7; i++) {
    const turn = i * Math.PI * 2 / 7;
    const r = radius * (0.65 + 0.5 * noise(seed * 7 + i));
    points.push(...lot.at2(f + r * Math.cos(turn), a + r * Math.sin(turn)));
  }
  return points;
}
