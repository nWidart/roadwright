// The 16 large city and production buildings, seen from above: each has a
// distinct architectural footprint so the city reads clearly zoomed out.

import type { Graphics } from 'pixi.js';
import {
  model_count,
  model_facts,
  model_kind,
  model_name,
  model_placement,
  model_size,
} from './pkg/sim_wasm.js';
import { Fills, box, noise } from './draw';
import {
  COMMERCIAL_ROOF,
  COPPER_ORE,
  FACTORY_ROOF,
  FARM_BARN,
  FARM_FIELD,
  FOOD_ROOF,
  HARBOUR_WOOD,
  HOME_ROOFS,
  INK,
  IRON_ORE,
  LOTS,
  OFFICE_ROOF,
  SHADE,
  SHADOW,
  STEEL_ROOF,
  STREET,
  WATER,
  mix,
} from './theme';

/** A model of building, as the simulation describes it. */
export interface Model {
  name: string;
  /** 0 residential, 1 commercial, 2 office, 3 production. */
  kind: number;
  /** 0 dry land, 1 green fertile soil, 2 near mountain, 3 near water. */
  placement: number;
  width: number;
  depth: number;
  facts: string[];
}

export function readCatalogue(): Model[] {
  return Array.from({ length: model_count() }, (_, model) => {
    const [width, depth] = model_size(model);
    return {
      name: model_name(model),
      kind: model_kind(model),
      placement: model_placement(model),
      width,
      depth,
      facts: model_facts(model).split(' · '),
    };
  });
}

// Model indices matching `sim::catalogue::Model::ALL`.
const SMALL_RES = 0;
const MED_RES = 1;
const LARGE_RES = 2;
const SMALL_COM = 3;
const MED_COM = 4;
const LARGE_COM = 5;
const SMALL_OFF = 6;
const MED_OFF = 7;
const LARGE_OFF = 8;
const FARM = 9;
const COPPER_MINE = 10;
const IRON_MINE = 11;
const FISHING_HARBOUR = 12;
const FOOD_FACTORY = 13;
const COPPER_FACTORY = 14;
const STEEL_MILL = 15;

const OUTLINE = 0.55;
const LIGHT = [-Math.SQRT1_2, -Math.SQRT1_2];
const DRIVES = [3.6, 5.5, 4.6, 6.4];

export function footprint(x: number, y: number, facing: number, width: number, depth: number): number[] {
  return box(x, y, Math.cos(facing), Math.sin(facing), depth / 2, width / 2);
}

function disc(x: number, y: number, radius: number): number[] {
  const corners: number[] = [];
  for (let corner = 0; corner < 14; corner++) {
    const turn = (corner / 14) * 2 * Math.PI;
    corners.push(x + radius * Math.cos(turn), y + radius * Math.sin(turn));
  }
  return corners;
}

export function drawBuildings(
  drives: Graphics,
  layer: Graphics,
  buildings: Float32Array,
  catalogue: Model[],
  pavement: number,
) {
  drives.clear();
  layer.clear();
  const gardens = new Fills();
  const kerbs = new Fills();
  const pads = new Fills();
  const shadows = new Fills();
  const outlines = new Fills();
  const roofs = new Fills();
  const details = new Fills();
  const tops = new Fills();

  for (let at = 0; at < buildings.length; at += 6) {
    const [x, y, facing, model, width, depth] = [
      buildings[at],
      buildings[at + 1],
      buildings[at + 2],
      buildings[at + 3],
      buildings[at + 4],
      buildings[at + 5],
    ];
    const entry = catalogue[model];
    if (!entry) continue;
    const { kind } = entry;
    const [frontX, frontY] = [Math.cos(facing), Math.sin(facing)];
    const [sideX, sideY] = [-frontY, frontX];
    const [wide, deep] = [width / 2, depth / 2];

    const at2 = (forward: number, along: number): [number, number] => [
      x + frontX * forward + sideX * along,
      y + frontY * forward + sideY * along,
    ];
    const part = (forward: number, along: number, halfDeep: number, halfWide: number) =>
      box(...at2(forward, along), frontX, frontY, halfDeep, halfWide);
    const round = (forward: number, along: number, radius: number) => disc(...at2(forward, along), radius);

    const walls = (forward: number, along: number, halfDeep: number, halfWide: number, height = 1.2) => {
      const shadow = part(forward, along, halfDeep, halfWide).map((v) => v + SHADOW * height);
      shadows.add(0x000000, shadow, SHADE);
      outlines.add(INK, part(forward, along, halfDeep + OUTLINE, halfWide + OUTLINE));
    };

    const pitched = (forward: number, along: number, halfDeep: number, halfWide: number, roof: number) => {
      const lit = Math.round(2 * (frontX * LIGHT[0] + frontY * LIGHT[1])) / 2;
      roofs.add(mix(roof, 0xffffff, 0.14 + 0.14 * lit), part(forward + halfDeep / 2, along, halfDeep / 2, halfWide));
      roofs.add(mix(roof, INK, 0.1 + 0.14 * lit), part(forward - halfDeep / 2, along, halfDeep / 2, halfWide));
      details.add(INK, part(forward, along, 0.24, halfWide));
    };

    const seed = Math.round(x * 31 + y * 17);
    const homeRoof = (u: number) => HOME_ROOFS[Math.floor(noise(seed + u) * HOME_ROOFS.length)];
    const PARKED_CARS = [0xd95f52, 0x4b89c8, 0xe4b84a, 0x56a87a, 0x8a72b8, 0xe8e4dc];

    // Draws an asphalt parking lot split around the central entrance drive,
    // with crisp white stall divider lines and a few parked cars.
    const parkingLot = (forward: number, halfDeep: number, halfWide: number, stallsPerSide: number) => {
      const asphalt = 0x7c8498;
      const bayBorder = 0x525a6e;
      kerbs.add(bayBorder, part(forward, 0, halfDeep + 0.45, halfWide + 0.45));
      pads.add(asphalt, part(forward, 0, halfDeep, halfWide));
      // Central entrance lane cutting cleanly to the street
      const aisleHalf = Math.min(3.0, halfWide * 0.16);
      pads.add(STREET, part(forward, 0, halfDeep + 0.4, aisleHalf));
      // Left and right stall bays
      const baySpan = halfWide - aisleHalf - 0.8;
      if (baySpan < 2.2 || stallsPerSide < 1) return;
      const stallW = baySpan / stallsPerSide;
      const stallDeep = Math.min(halfDeep * 0.78, 3.6);
      const stallCenter = forward - halfDeep * 0.12;
      for (const side of [-1, 1]) {
        const inner = side * (aisleHalf + 0.4);
        // Back curb line along the rear of the stalls
        pads.add(0xf7f9fc, part(stallCenter - stallDeep * 0.86, inner + side * (baySpan / 2), 0.24, baySpan / 2));
        for (let i = 0; i <= stallsPerSide; i++) {
          const lineAlong = inner + side * (i * stallW);
          pads.add(0xf7f9fc, part(stallCenter, lineAlong, stallDeep * 0.86, 0.22));
        }
        // Subtle parked cars in ~45% of spaces so lots feel lived-in
        for (let i = 0; i < stallsPerSide; i++) {
          const h = noise(seed + (side > 0 ? 50 : 10) + i * 7);
          if (h > 0.48) continue;
          const carAlong = inner + side * ((i + 0.5) * stallW);
          const carColor = PARKED_CARS[Math.floor(noise(seed + i * 13 + side) * PARKED_CARS.length)];
          const carHalfW = Math.min(stallW * 0.34, 1.05);
          const carHalfD = Math.min(stallDeep * 0.56, 1.9);
          pads.add(INK, part(stallCenter, carAlong, carHalfD + 0.22, carHalfW + 0.22));
          pads.add(carColor, part(stallCenter, carAlong, carHalfD, carHalfW));
        }
      }
    };

    // Base lot & driveway apron
    const lotColor = model === FARM ? FARM_FIELD : model === COPPER_MINE || model === IRON_MINE ? 0xc4b89e : LOTS;
    gardens.add(lotColor, part(0, 0, deep + 1, wide + 1));
    const [from, to] = [0, deep + pavement + 0.6];
    const drive = (DRIVES[kind] ?? 4.5) / 2;
    kerbs.add(INK, part((from + to) / 2, 0, (to - from) / 2, drive + OUTLINE));
    pads.add(STREET, part((from + to) / 2, 0, (to - from) / 2 + 0.5, drive));

    if (model === SMALL_RES) {
      // Pair of cozy pitched houses with gardens
      for (const side of [-0.46, 0.46]) {
        const setback = deep * (0.03 - 0.22 * noise(seed + side));
        pads.add(0xe4d6be, part(deep * 0.68, wide * side, deep * 0.27, 0.85));
        pads.add(0x508651, part(-deep * 0.88, wide * side, 0.7, wide * 0.39));
        pads.add(0x66984c, round(deep * 0.74, wide * side * 1.65, 1.45));
        walls(setback, wide * side, deep * 0.58, wide * 0.38, 1.1);
        pitched(setback, wide * side, deep * 0.58, wide * 0.38, homeRoof(side > 0 ? 1 : 0));
      }
    } else if (model === MED_RES) {
      // Row of four townhouses + front resident parking spaces
      parkingLot(deep * 0.56, deep * 0.32, wide * 0.9, 3);
      for (let i = 0; i < 4; i++) {
        const along = ((i + 0.5) / 4 - 0.5) * 2 * wide * 0.88;
        walls(-deep * 0.28, along, deep * 0.46, wide * 0.19, 1.6);
        pitched(-deep * 0.28, along, deep * 0.46, wide * 0.19, homeRoof(i));
      }
    } else if (model === LARGE_RES) {
      // Big U-shaped apartment complex with courtyard + front parking lot
      parkingLot(deep * 0.64, deep * 0.28, wide * 0.92, 5);
      const roof = mix(homeRoof(0), 0xffffff, 0.22);
      walls(-deep * 0.44, 0, deep * 0.36, wide * 0.9, 2.8);
      roofs.add(roof, part(-deep * 0.44, 0, deep * 0.36, wide * 0.9));
      roofs.add(mix(roof, 0xffffff, 0.35), part(-deep * 0.44, 0, deep * 0.22, wide * 0.78));
      for (const side of [-0.62, 0.62]) {
        walls(deep * 0.04, wide * side, deep * 0.28, wide * 0.28, 2.8);
        roofs.add(roof, part(deep * 0.04, wide * side, deep * 0.28, wide * 0.28));
      }
      tops.add(0x7ccf63, part(deep * 0.06, 0, deep * 0.22, wide * 0.26));
    } else if (model === SMALL_COM) {
      // Corner shop with striped awning
      pads.add(STREET, part(deep * 0.55, 0, deep * 0.35, wide * 0.82));
      walls(-deep * 0.15, 0, deep * 0.65, wide * 0.84, 1.3);
      roofs.add(COMMERCIAL_ROOF, part(-deep * 0.15, 0, deep * 0.65, wide * 0.84));
      roofs.add(mix(COMMERCIAL_ROOF, 0xffffff, 0.42), part(-deep * 0.15, 0, deep * 0.48, wide * 0.68));
      tops.add(0xffd84d, part(deep * 0.46, 0, 1.3, wide * 0.72));
    } else if (model === MED_COM) {
      // Shopping plaza with painted customer parking lot & skylight strip
      parkingLot(deep * 0.58, deep * 0.32, wide * 0.92, 4);
      walls(-deep * 0.28, 0, deep * 0.52, wide * 0.9, 1.7);
      roofs.add(COMMERCIAL_ROOF, part(-deep * 0.28, 0, deep * 0.52, wide * 0.9));
      roofs.add(mix(COMMERCIAL_ROOF, 0xffffff, 0.45), part(-deep * 0.28, 0, deep * 0.36, wide * 0.74));
      for (const s of [-0.45, 0, 0.45]) {
        tops.add(0xe9f8ff, part(-deep * 0.28, wide * s, deep * 0.15, wide * 0.14));
      }
    } else if (model === LARGE_COM) {
      // Big retail mall with twin glass domes & spacious customer parking lot
      parkingLot(deep * 0.62, deep * 0.3, wide * 0.94, 6);
      walls(-deep * 0.26, 0, deep * 0.56, wide * 0.92, 2.2);
      roofs.add(COMMERCIAL_ROOF, part(-deep * 0.26, 0, deep * 0.56, wide * 0.92));
      roofs.add(mix(COMMERCIAL_ROOF, 0xffffff, 0.38), part(-deep * 0.26, 0, deep * 0.42, wide * 0.8));
      for (const s of [-0.36, 0.36]) {
        tops.add(INK, round(-deep * 0.26, wide * s, deep * 0.21));
        tops.add(0xdff7ff, round(-deep * 0.26, wide * s, deep * 0.16));
      }
    } else if (model === SMALL_OFF || model === MED_OFF || model === LARGE_OFF) {
      // Crisp glass office towers scaling in height and wing count; medium &
      // large towers sit behind a visible employee parking lot.
      const tier = model === LARGE_OFF ? 3 : model === MED_OFF ? 2 : 1;
      const hasParking = tier >= 2;
      if (hasParking) {
        parkingLot(deep * 0.6, deep * 0.31, wide * 0.92, tier === 3 ? 6 : 4);
      }
      const centerF = hasParking ? -deep * 0.26 : -deep * 0.05;
      const halfD = hasParking ? deep * 0.54 : deep * 0.78;
      walls(centerF, 0, halfD, wide * 0.84, 1.8 + tier * 0.8);
      roofs.add(OFFICE_ROOF, part(centerF, 0, halfD, wide * 0.84));
      roofs.add(mix(OFFICE_ROOF, 0xffffff, 0.45), part(centerF, 0, halfD * 0.78, wide * 0.7));
      // Glass grid lines
      for (let i = -tier; i <= tier; i++) {
        details.add(mix(OFFICE_ROOF, INK, 0.35), part(centerF, (i / (tier + 1)) * wide * 0.65, halfD * 0.78, 0.35));
      }
      if (model === LARGE_OFF) {
        tops.add(INK, round(centerF, 0, 5.2));
        tops.add(0xe9eff8, round(centerF, 0, 4.3));
        tops.add(OFFICE_ROOF, part(centerF, 0, 0.65, 2.2));
      } else {
        tops.add(0xe4edf8, part(centerF, -wide * 0.28, 2.0, 2.4));
      }
    } else if (model === FARM) {
      // Striped crop rows + red barn + twin grain silos
      const stripes = 6;
      for (let s = 0; s < stripes; s++) {
        const along = ((s + 0.5) / stripes - 0.5) * 2 * wide * 0.92;
        const c = s % 2 === 0 ? 0xd8b648 : 0x8cc852;
        roofs.add(c, part(-deep * 0.12, along, deep * 0.78, (wide * 0.9) / stripes));
      }
      // Red barn near front-left + twin silos
      walls(deep * 0.32, -wide * 0.48, deep * 0.36, wide * 0.28, 1.4);
      pitched(deep * 0.32, -wide * 0.48, deep * 0.36, wide * 0.28, FARM_BARN);
      for (const offset of [0.16, 0.42]) {
        shadows.add(0x000000, round(deep * 0.36 + 1.8, wide * offset + 1.8, 4.2), SHADE);
        tops.add(INK, round(deep * 0.36, wide * offset, 4.2));
        tops.add(0xece6d8, round(deep * 0.36, wide * offset, 3.5));
      }
    } else if (model === COPPER_MINE || model === IRON_MINE) {
      // Quarry pit + ore stockpiles + headframe shed
      const ore = model === COPPER_MINE ? COPPER_ORE : IRON_ORE;
      pads.add(0x9a8f7a, part(0, 0, deep * 0.88, wide * 0.92));
      roofs.add(mix(ore, INK, 0.35), round(-deep * 0.15, -wide * 0.32, deep * 0.44));
      roofs.add(ore, round(-deep * 0.15, -wide * 0.32, deep * 0.3));
      // Ore mounds
      tops.add(INK, round(-deep * 0.1, wide * 0.42, 6.2));
      tops.add(ore, round(-deep * 0.1, wide * 0.42, 5.4));
      tops.add(mix(ore, 0xffffff, 0.25), round(-deep * 0.14, wide * 0.4, 3.0));
      // Processing shed
      walls(deep * 0.42, wide * 0.18, deep * 0.32, wide * 0.42, 1.6);
      roofs.add(FACTORY_ROOF, part(deep * 0.42, wide * 0.18, deep * 0.32, wide * 0.42));
      details.add(ore, part(deep * 0.42, wide * 0.18, 1.1, wide * 0.34));
    } else if (model === FISHING_HARBOUR) {
      // Timber quay + blue boathouse + docked trawler boats
      pads.add(HARBOUR_WOOD, part(0, 0, deep * 0.88, wide * 0.92));
      roofs.add(WATER, part(-deep * 0.42, 0, deep * 0.46, wide * 0.84));
      // Pier fingers
      for (const p of [-0.52, 0.0, 0.52]) {
        details.add(HARBOUR_WOOD, part(-deep * 0.35, wide * p, deep * 0.44, 2.2));
      }
      // Boathouse
      walls(deep * 0.36, -wide * 0.32, deep * 0.34, wide * 0.46, 1.5);
      pitched(deep * 0.36, -wide * 0.32, deep * 0.34, wide * 0.46, 0x3b86c4);
      // Docked white boats
      for (const b of [-0.26, 0.26]) {
        tops.add(INK, part(-deep * 0.44, wide * b, 5.4, 2.2));
        tops.add(0xffffff, part(-deep * 0.44, wide * b, 4.6, 1.5));
      }
    } else if (model === FOOD_FACTORY) {
      // Clean amber/white processing hall + storage silos
      pads.add(STREET, part(deep * 0.56, 0, deep * 0.36, wide * 0.92));
      walls(-deep * 0.22, 0, deep * 0.62, wide * 0.9, 1.9);
      roofs.add(FOOD_ROOF, part(-deep * 0.22, 0, deep * 0.62, wide * 0.9));
      roofs.add(0xfff7e2, part(-deep * 0.22, -wide * 0.14, deep * 0.46, wide * 0.56));
      for (const sy of [-0.45, -0.05, 0.35]) {
        tops.add(INK, round(deep * sy - deep * 0.22, wide * 0.64, 4.0));
        tops.add(0xfaf4e6, round(deep * sy - deep * 0.22, wide * 0.64, 3.2));
      }
    } else if (model === COPPER_FACTORY) {
      // Sawtooth roof factory with copper trim & tall chimney
      pads.add(STREET, part(deep * 0.58, 0, deep * 0.36, wide * 0.92));
      walls(-deep * 0.22, 0, deep * 0.62, wide * 0.92, 2.0);
      const teeth = 5;
      for (let t = 0; t < teeth; t++) {
        const along = ((t + 0.5) / teeth - 0.5) * 2 * wide * 0.9;
        const half = (wide * 0.9) / teeth;
        roofs.add(mix(COPPER_ORE, 0xffffff, 0.24), part(-deep * 0.22, along - half / 2, deep * 0.62, half / 2));
        roofs.add(mix(COPPER_ORE, INK, 0.16), part(-deep * 0.22, along + half / 2, deep * 0.62, half / 2));
      }
      shadows.add(0x000000, round(-deep * 0.5 + 3, -wide * 0.66 + 3, 3.4), SHADE);
      tops.add(INK, round(-deep * 0.5, -wide * 0.66, 3.4));
      tops.add(0xf3d4b8, round(-deep * 0.5, -wide * 0.66, 2.5));
    } else if (model === STEEL_MILL) {
      // Massive dark industrial steelworks with twin blast furnaces & slag yard
      pads.add(STREET, part(deep * 0.6, 0, deep * 0.34, wide * 0.94));
      walls(-deep * 0.22, 0, deep * 0.64, wide * 0.94, 2.6);
      const bays = 6;
      for (let b = 0; b < bays; b++) {
        const along = ((b + 0.5) / bays - 0.5) * 2 * wide * 0.92;
        const half = (wide * 0.92) / bays;
        roofs.add(mix(STEEL_ROOF, 0xffffff, 0.2), part(-deep * 0.22, along - half / 2, deep * 0.64, half / 2));
        roofs.add(mix(STEEL_ROOF, INK, 0.22), part(-deep * 0.22, along + half / 2, deep * 0.64, half / 2));
      }
      // Twin blast furnace smokestacks with glowing orange vents
      for (const sx of [-0.62, -0.34]) {
        shadows.add(0x000000, round(-deep * 0.52 + 4, wide * sx + 4, 4.4), SHADE);
        tops.add(INK, round(-deep * 0.52, wide * sx, 4.4));
        tops.add(0xd96b43, round(-deep * 0.52, wide * sx, 3.1));
      }
    }
  }

  for (const fills of [gardens, kerbs, pads]) fills.drawOn(drives);
  for (const fills of [shadows, outlines, roofs, details, tops]) fills.drawOn(layer);
}
