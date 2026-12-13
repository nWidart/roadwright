// Details below the roofs. All distances are measured from the centre of
// the plot, first towards the road, then along it.
import type { Fills } from './draw';
import type { Faces, Vertex } from './solids';
import { passenger } from './vehicles';
import { ring } from './architecture';
import { INK, LOTS, STREET, TREES, mix } from '../theme';

const PAVING = [LOTS, 0xefd2a1, 0xc3d3de, 0xb5aba2];
const CARS = [0xd95f52, 0x4b89c8, 0xe4b84a, 0x56a87a, 0x8a72b8, 0xe8e4dc];

interface Lot {
  faces?: Faces;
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

export function parkedCar(lot: Lot, f: number, a: number, d: number, w: number, paint: number) {
  const { objects, accents, part, faces, at2 } = lot;
  const colour = CARS[Math.floor(paint * CARS.length)];
  if (faces) {
    const direction = paint < 0.4 ? -1 : 1;
    passenger(faces, (x, y, z) => [...at2(f + direction * x * d, a + direction * y * w), z], colour);
  }
  objects.add(INK, part(f, a, d + 0.18, w + 0.18));
  objects.add(colour, part(f, a, d, w));
  accents.add(0x465269, part(f + d * 0.44, a, d * 0.17, w * 0.86));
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

// A footway across the front of the plot, broken at the drive.
export function footway(lot: Lot, drive: number) {
  const { pads, part, wide, deep } = lot;
  const span = (wide - drive) / 2;
  if (span <= 0) return;
  for (const side of [-1, 1]) {
    pads.add(0xf1e8d2, part(deep * 0.965, side * (wide - span), deep * 0.035, span));
  }
}

// A lorry backed up to one door and pallets waiting at the other.
export function loadingBay(lot: Lot, side: number, cargo: number, count: number) {
  const { pads, objects, accents, part, wide, deep } = lot;
  pads.add(0x8e8990, part(deep * 0.64, 0, deep * 0.29, wide * 0.91));
  for (const bay of [-0.75, -0.33, 0.33, 0.75]) {
    pads.add(0xf6d589, part(deep * 0.63, wide * bay, deep * 0.23, 0.26));
  }
  const along = side * wide * 0.54;
  const { faces } = lot;
  if (faces) {
    faces.block(slab(lot, deep * 0.64, along, deep * 0.24, wide * 0.095), 0.54, INK);
    faces.block(slab(lot, deep * 0.59, along, deep * 0.17, wide * 0.082, 0.54), 2.8, 0xf7eed7);
    faces.block(slab(lot, deep * 0.81, along, deep * 0.05, wide * 0.077, 0.54), 1.8, cargo);
  }
  objects.add(INK, part(deep * 0.64, along, deep * 0.24, wide * 0.095));
  accents.add(0xf7eed7, part(deep * 0.59, along, deep * 0.17, wide * 0.082));
  accents.add(cargo, part(deep * 0.81, along, deep * 0.05, wide * 0.077));
  for (let i = 0; i < count; i++) {
    const a = -along + (i % 2 - 0.5) * wide * 0.17;
    const f = deep * (0.54 + Math.floor(i / 2) * 0.21);
    faces?.block(slab(lot, f, a, deep * 0.092, wide * 0.074), 1.25, cargo);
    faces?.face(0xffedc4, slab(lot, f, a, deep * 0.092, wide * 0.012, 1.27));
    objects.add(cargo, part(f, a, deep * 0.092, wide * 0.074));
    accents.add(0xffedc4, part(f, a, deep * 0.092, wide * 0.012));
  }
}
