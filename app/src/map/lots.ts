// Details below the roofs. All distances are measured from the centre of
// the plot, first towards the road, then along it.
import type { Fills } from './draw';
import { INK, LOTS, STREET, TREES, mix } from '../theme';

const PAVING = [LOTS, 0xefd2a1, 0xc3d3de, 0xb5aba2];
const CARS = [0xd95f52, 0x4b89c8, 0xe4b84a, 0x56a87a, 0x8a72b8, 0xe8e4dc];

interface Lot {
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
  const { objects, accents, part } = lot;
  objects.add(INK, part(f, a, d + 0.18, w + 0.18));
  objects.add(CARS[Math.floor(paint * CARS.length)], part(f, a, d, w));
  accents.add(0x465269, part(f + d * 0.44, a, d * 0.17, w * 0.86));
}

export function shrub(lot: Lot, f: number, a: number, radius: number) {
  const { objects, accents, round } = lot;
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
  objects.add(INK, part(deep * 0.64, along, deep * 0.24, wide * 0.095));
  accents.add(0xf7eed7, part(deep * 0.59, along, deep * 0.17, wide * 0.082));
  accents.add(cargo, part(deep * 0.81, along, deep * 0.05, wide * 0.077));
  for (let i = 0; i < count; i++) {
    const a = -along + (i % 2 - 0.5) * wide * 0.17;
    const f = deep * (0.54 + Math.floor(i / 2) * 0.21);
    objects.add(cargo, part(f, a, deep * 0.092, wide * 0.074));
    accents.add(0xffedc4, part(f, a, deep * 0.092, wide * 0.012));
  }
}
