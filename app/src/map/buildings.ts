// The 16 large city and production buildings, seen from above: each has a
// distinct architectural footprint so the city reads clearly zoomed out.

import type { LotLayout } from './parking';
import type { Graphics } from 'pixi.js';
import { house, ring } from './architecture';
import type { Faces } from './solids';
import {
  model_count,
  model_facts,
  model_kind,
  model_name,
  model_placement,
  model_size,
} from '../pkg/sim_wasm.js';
import { flowerBeds, footway, hedge, loadingBay, lotGround, parkingEdge, paving, shrub, wheelStop } from './lots';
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
  OFFICE_ROOF,
  SHADE,
  SHADOW,
  STEEL_ROOF,
  STREET,
  WATER,
  mix,
} from '../theme';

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

const AWNINGS = [0xffc343, 0xe96a52, 0x348b91];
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

interface BuildingMesh {
  faces: Faces;
  /** End of each plot in the triangle index, for picking. */
  ends: number[];
  closed: Set<number>;
  /** Takes the flat roofs and shadows of the buildings drawn in 3D, for
   *  the overhead view only. In the tilted view they would show round the
   *  foot of the solid building. */
  overhead?: Graphics;
  /** Takes the soft edges of the lots, for the tilted view only. */
  edges?: Graphics;
  /** Takes the hedges and flower beds of the gardens, which stand in 3D on
   *  the map but are no part of the home that a click finds. */
  garden?: Faces;
}

export function drawBuildings(
  drives: Graphics,
  layer: Graphics,
  buildings: Float32Array,
  catalogue: Model[],
  pavement: number,
  solids?: BuildingMesh, designs?: ArrayLike<number>,
) {
  drives.clear();
  layer.clear();
  solids?.overhead?.clear();
  solids?.edges?.clear();
  return paintBuildings(drives, layer, buildings, catalogue, pavement, 1, 1, solids, designs);
}

/** Leave the reach circle visible underneath, and show more of the obstruction
 *  through a refused building. */
export function drawBuildingGhost(
  preview: Graphics, site: Float32Array, catalogue: Model[], pavement: number | null, buildable: boolean, faces?: Faces,
  designs?: ArrayLike<number>,
) {
  paintBuildings(preview, preview, site, catalogue, pavement, buildable ? 0.55 : 0.3, buildable ? 0.82 : 0.5,
    // The garden goes into the ghost too, so that it looks like the home.
    faces ? { faces, ends: [], closed: new Set(), garden: faces } : undefined, designs);
}

function paintBuildings(
  drives: Graphics, layer: Graphics, buildings: Float32Array, catalogue: Model[],
  pavement: number | null, groundOpacity: number, roofOpacity: number,
  solids?: BuildingMesh, designs?: ArrayLike<number>,
) {
  const layouts: LotLayout[] = [];
  const gardens = new Fills();
  const edges = solids?.edges ? new Fills() : undefined;
  const kerbs = new Fills();
  const pads = new Fills();
  const objects = new Fills();
  const accents = new Fills();
  const art = () => ({
    shadows: new Fills(), outlines: new Fills(), roofs: new Fills(), details: new Fills(), tops: new Fills(),
  });
  const [flat, raised] = [art(), art()];
  let { shadows, outlines, roofs, details, tops } = flat;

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

    const faces = solids && !solids.closed.has(at / 6) ? solids.faces : undefined;
    ({ shadows, outlines, roofs, details, tops } = faces && solids?.overhead ? raised : flat);
    /** A round tower, such as a silo or a chimney, with a soft shade round its foot. */
    const tower = (forward: number, along: number, radius: number, height: number, colour: number, roof?: number) => {
      if (!faces) return;
      const base = ring(...at2(forward, along), radius, 0);
      faces.contact(base, 1.4);
      faces.block(base, height, colour, roof);
    };
    const walls = (forward: number, along: number, halfDeep: number, halfWide: number, height: number,
      colour: number, gable?: boolean) => {
      if (faces) {
        const metres = height * (kind === 2 ? 6 : 4);
        house(faces, ...at2(forward, along), facing, halfDeep, halfWide, metres, colour, kind, gable);
      }
      const shadow = part(forward, along, halfDeep, halfWide).map((v) => v + SHADOW * height);
      shadows.add(INK, shadow, 0.25);
      outlines.add(INK, part(forward, along, halfDeep + OUTLINE, halfWide + OUTLINE));
    };

    // A ridge either parallel to the street or running back from it.
    const pitched = (f: number, a: number, d: number, w: number, roof: number, turn = false) => {
      const lit = turn ? sideX * LIGHT[0] + sideY * LIGHT[1] : frontX * LIGHT[0] + frontY * LIGHT[1];
      const light = Math.round(2 * lit) / 2;
      const slope = (side: number) => turn
        ? part(f, a + side * w / 2, d, w / 2)
        : part(f + side * d / 2, a, d / 2, w);
      roofs.add(mix(roof, 0xffffff, 0.16 + 0.15 * light), slope(1));
      roofs.add(mix(roof, INK, 0.15 + 0.15 * light), slope(-1));
      details.add(INK, turn ? part(f, a, d, 0.22) : part(f, a, 0.22, w));
    };

    const seed = designs?.[at / 6] ?? Math.round(x * 31 + y * 17);
    const homeRoof = (u: number) => HOME_ROOFS[Math.floor(noise(seed + u) * HOME_ROOFS.length)];
    const cottage = (f: number, a: number, d: number, w: number, index: number, turn: boolean) => {
      walls(f, a, d, w, model === MED_RES ? 1.9 : 1.4, homeRoof(index), turn);
      pitched(f, a, d, w, homeRoof(index), turn);
      const chimney = a + w * (noise(seed + 60 + index) > 0.5 ? 0.53 : -0.53);
      details.add(INK, part(f - d * 0.42, chimney, d * 0.19, w * 0.22));
      tops.add(0xffe6c6, part(f - d * 0.42, chimney, d * 0.12, w * 0.14));
    };

    const lot = { faces, garden: faces && solids?.garden, at2, pads, objects, accents, part, round, wide, deep };
    const side = noise(seed + 31) < 0.5 ? -1 : 1;

    const layout: LotLayout = { heading: facing + Math.PI, bays: [] };
    layouts.push(layout);
    // Small groups of bays on the apron of a home or workplace.
    const row = (f: number, a: number, count: number) => {
      pads.add(0x858c99, part(f, a, 2.62, count * 1.4));
      for (let i = 0; i <= count; i++) {
        const edge = a + (i - count / 2) * 2.8;
        accents.add(0xf7f9fc, part(f, edge, 2.52, 0.085));
        if (i < count) layout.bays.push(at2(f, edge + 1.4));
      }
    };

    // Draws an asphalt parking lot split around the central entrance drive,
    // with crisp white stall divider lines and raised wheel stops.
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
        parkingEdge(lot, forward, halfDeep, halfWide, side, aisleHalf);
        const inner = side * (aisleHalf + 0.4);
        // Back curb line along the rear of the stalls
        accents.add(0xf7f9fc, part(stallCenter - stallDeep * 0.86, inner + side * (baySpan / 2), 0.24, baySpan / 2));
        for (let i = 0; i <= stallsPerSide; i++) {
          const lineAlong = inner + side * (i * stallW);
          accents.add(0xf7f9fc, part(stallCenter, lineAlong, stallDeep * 0.86, 0.22));
        }
        for (let i = 0; i < stallsPerSide; i++) {
          const carAlong = inner + side * ((i + 0.5) * stallW);
          wheelStop(lot, stallCenter - 2.46, carAlong, stallW * 0.28);
          layout.bays[2 * i + (side > 0 ? 1 : 0)] = at2(stallCenter, carAlong);
        }
      }
    };

    // Base lot & driveway apron
    const mine = model === COPPER_MINE || model === IRON_MINE;
    const lotColor = model === FARM ? FARM_FIELD : mine ? 0xc4b89e : paving(kind, noise(seed + 32));
    lotGround(lot, gardens, edges, lotColor, seed, 1);
    if (kind === 0) flowerBeds(lot, seed);
    // Away from a road the drive stops at the plot boundary.
    const apron = (deep + (pavement === null ? -0.5 : pavement + 0.6)) / 2;
    const drive = (DRIVES[kind] ?? 4.5) / 2;
    kerbs.add(INK, part(apron, 0, apron, drive + OUTLINE));
    pads.add(STREET, part(apron, 0, apron + 0.5, drive));

    if (kind < 3) footway(lot, drive + OUTLINE);
    if (model >= FOOD_FACTORY) {
      const cargo = model === FOOD_FACTORY ? FOOD_ROOF : model === COPPER_FACTORY ? COPPER_ORE : STEEL_ROOF;
      loadingBay(lot, side, cargo, 1 + Math.floor(noise(seed + 16) * 4));
      layout.loading = at2(deep * 0.68, side * wide * 0.54);
      row(deep * 0.7, 0, 6);
    }

    if (model === SMALL_RES) {
      // A detached house with a side wing, or two cottages with a shared drive.
      const style = Math.floor(noise(seed + 40) * 3);
      if (style === 0) {
        cottage(-deep * 0.18, -side * wide * 0.31, deep * 0.54, wide * 0.54, 0, false);
        cottage(-deep * 0.32, side * wide * 0.55, deep * 0.38, wide * 0.28, 1, true);
        pads.add(0xe4d6be, part(deep * 0.45, side * wide * 0.44, deep * 0.4, wide * 0.44));
        shrub(lot, deep * 0.61, -side * wide * 0.58, wide * 0.2);
      } else {
        for (const sign of [-1, 1]) {
          const along = wide * sign * 0.48;
          const gable = style === 1 && sign === side;
          const halfDepth = deep * (gable ? 0.58 : 0.49);
          cottage(-deep * 0.14, along, halfDepth, wide * 0.37, sign > 0 ? 1 : 0, gable);
          pads.add(0xe4d6be, part(deep * 0.59, along, deep * 0.29, wide * 0.07));
          shrub(lot, deep * 0.64, along * 1.6, wide * (gable ? 0.14 : 0.17));
        }
      }
      hedge(lot, -deep * 0.87, 0, deep * 0.075, wide * 0.87);
      row(deep * 0.71, style === 0 ? side * wide * 0.38 : 0, 3);
    } else if (model === MED_RES) {
      // Row of four townhouses + front resident parking spaces
      parkingLot(deep * 0.56, deep * 0.32, wide * 0.9, 3);
      for (let i = 0; i < 4; i++) {
        const along = ((i + 0.5) / 4 - 0.5) * 2 * wide * 0.88;
        const gable = noise(seed + i + 21) > 0.48;
        cottage(-deep * 0.28, along, deep * (gable ? 0.48 : 0.42), wide * 0.19, i, gable);
      }
    } else if (model === LARGE_RES) {
      // Big U-shaped apartment complex with courtyard + front parking lot
      parkingLot(deep * 0.64, deep * 0.28, wide * 0.92, 5);
      const roof = mix(homeRoof(0), 0xffffff, 0.22);
      walls(-deep * 0.44, 0, deep * 0.36, wide * 0.9, 2.8, roof);
      roofs.add(roof, part(-deep * 0.44, 0, deep * 0.36, wide * 0.9));
      roofs.add(mix(roof, 0xffffff, 0.35), part(-deep * 0.44, 0, deep * 0.22, wide * 0.78));
      for (const side of [-0.62, 0.62]) {
        walls(deep * 0.04, wide * side, deep * 0.28, wide * 0.28, 2.8, roof);
        roofs.add(roof, part(deep * 0.04, wide * side, deep * 0.28, wide * 0.28));
      }
      pads.add(0xe4d6be, part(deep * 0.12, 0, deep * 0.24, wide * 0.09));
      for (const sign of [-1, 1]) {
        shrub(lot, deep * 0.16, sign * wide * 0.21, wide * 0.105);
        details.add(0xffeed9, part(-deep * 0.44, wide * 0.46 * sign, deep * 0.1, wide * 0.18));
      }
    } else if (model === SMALL_COM) {
      // Corner shop with striped awning
      pads.add(STREET, part(deep * 0.55, 0, deep * 0.35, wide * 0.82));
      walls(-deep * 0.28, 0, deep * 0.52, wide * 0.84, 1.3, COMMERCIAL_ROOF);
      roofs.add(COMMERCIAL_ROOF, part(-deep * 0.28, 0, deep * 0.52, wide * 0.84));
      roofs.add(mix(COMMERCIAL_ROOF, 0xffffff, 0.42), part(-deep * 0.28, 0, deep * 0.38, wide * 0.68));
      const awning = AWNINGS[Math.floor(noise(seed + 12) * AWNINGS.length)];
      details.add(awning, part(deep * 0.25, 0, deep * 0.15, wide * 0.77));
      for (let i = -4; i <= 4; i += 2) {
        tops.add(0xfff6dc, part(deep * 0.25, wide * i * 0.14, deep * 0.15, wide * 0.07));
      }
      details.add(0x327392, part(-deep * 0.34, side * wide * 0.31, deep * 0.18, wide * 0.22));
      tops.add(0xe2f8ff, part(-deep * 0.34, side * wide * 0.31, deep * 0.13, wide * 0.18));
      row(deep * 0.67, -wide * 0.48, 4);
      layout.loading = at2(deep * 0.68, wide * 0.47);
      layout.loadingHeading = facing + Math.PI / 2;
    } else if (model === MED_COM) {
      layout.loading = at2(deep * 0.62, 0);
      // Shopping plaza with painted customer parking lot & skylight strip
      parkingLot(deep * 0.58, deep * 0.32, wide * 0.92, 4);
      walls(-deep * 0.28, 0, deep * 0.52, wide * 0.9, 1.7, COMMERCIAL_ROOF);
      roofs.add(COMMERCIAL_ROOF, part(-deep * 0.28, 0, deep * 0.52, wide * 0.9));
      roofs.add(mix(COMMERCIAL_ROOF, 0xffffff, 0.45), part(-deep * 0.28, 0, deep * 0.36, wide * 0.74));
      for (const s of [-0.45, 0, 0.45]) {
        tops.add(0xe9f8ff, part(-deep * 0.28, wide * s, deep * 0.15, wide * 0.14));
      }
    } else if (model === LARGE_COM) {
      layout.loading = at2(deep * 0.62, 0);
      // Big retail mall with twin glass domes & spacious customer parking lot
      parkingLot(deep * 0.62, deep * 0.3, wide * 0.94, 6);
      walls(-deep * 0.26, 0, deep * 0.56, wide * 0.92, 2.2, COMMERCIAL_ROOF);
      roofs.add(COMMERCIAL_ROOF, part(-deep * 0.26, 0, deep * 0.56, wide * 0.92));
      roofs.add(mix(COMMERCIAL_ROOF, 0xffffff, 0.38), part(-deep * 0.26, 0, deep * 0.42, wide * 0.8));
      for (const s of [-0.36, 0.36]) {
        details.add(INK, round(-deep * 0.26, wide * s, deep * 0.21));
        details.add(0xdff7ff, round(-deep * 0.26, wide * s, deep * 0.16));
        tops.add(0xffffff, round(-deep * 0.32, wide * s - deep * 0.06, deep * 0.065));
      }
    } else if (model === SMALL_OFF || model === MED_OFF || model === LARGE_OFF) {
      // Crisp glass office towers scaling in height and wing count; medium &
      // large towers sit behind a visible employee parking lot.
      const tier = model === LARGE_OFF ? 3 : model === MED_OFF ? 2 : 1;
      if (tier >= 2) {
        parkingLot(deep * 0.6, deep * 0.31, wide * 0.92, tier === 3 ? 6 : 4);
      } else {
        row(deep * 0.66, -wide * 0.5, 2);
        row(deep * 0.66, wide * 0.5, 2);
      }
      const centerF = -deep * 0.26;
      const halfD = deep * 0.54;
      walls(centerF, 0, halfD, wide * 0.84, 1.8 + tier * 0.8, OFFICE_ROOF);
      roofs.add(OFFICE_ROOF, part(centerF, 0, halfD, wide * 0.84));
      roofs.add(mix(OFFICE_ROOF, 0xffffff, 0.45), part(centerF, 0, halfD * 0.78, wide * 0.7));
      // Sunlight catches a pair of panes on one side of the roof.
      roofs.add(0xbdddf3, part(centerF, side * wide * 0.35, halfD * 0.77, wide * 0.15));
      details.add(0x36538a, part(centerF + halfD * 0.94, 0, halfD * 0.1, wide * 0.29));
      // Glass grid lines
      for (let i = -tier; i <= tier; i++) {
        details.add(mix(OFFICE_ROOF, INK, 0.35), part(centerF, (i / (tier + 1)) * wide * 0.65, halfD * 0.78, 0.35));
      }
      if (model === LARGE_OFF) {
        tops.add(INK, round(centerF, 0, 5.2));
        tops.add(0xe9eff8, round(centerF, 0, 4.3));
        for (const v of [-1.4, 1.4]) tops.add(OFFICE_ROOF, part(centerF, v, 2.4, 0.5));
        tops.add(OFFICE_ROOF, part(centerF, 0, 0.5, 1.4));
      } else {
        tops.add(0xe4edf8, part(centerF - halfD * 0.26, -side * wide * 0.28, halfD * 0.26, wide * 0.16));
      }
    } else if (model === FARM) {
      row(deep * 0.82, -wide * 0.28, 3);
      // Striped crop rows + red barn + twin grain silos
      const stripes = noise(seed + 14) < 0.5 ? 6 : 8;
      for (let s = 0; s < stripes; s++) {
        const along = ((s + 0.5) / stripes - 0.5) * 2 * wide * 0.92;
        const c = s % 2 === 0 ? 0xd8b648 : side > 0 ? 0x8cc852 : 0xb3ce5c;
        pads.add(c, part(-deep * 0.23, along, deep * 0.67, (wide * 0.9) / stripes));
      }
      // Bales on the headland, clear of the cart track.
      const bales = side > 0 ? 3 : 2;
      for (let bale = 0; bale < bales; bale++) {
        const a = wide * (0.32 + bale * 0.2);
        objects.add(0xb88939, part(deep * 0.73, a, deep * 0.09, wide * 0.08));
        accents.add(0xffe899, part(deep * 0.71, a, deep * 0.07, wide * 0.08));
      }
      // Red barn near front-left + twin silos
      walls(deep * 0.32, -wide * 0.48, deep * 0.36, wide * 0.28, 1.4, FARM_BARN, false);
      pitched(deep * 0.32, -wide * 0.48, deep * 0.36, wide * 0.28, FARM_BARN);
      const silo = Math.min(4.2, wide * 0.16, deep * 0.21);
      for (const offset of [0.27, 0.65]) {
        tower(deep * 0.34, wide * offset, silo, 10, 0xece6d8, 0xfffbeb);
        shadows.add(0x000000, round(deep * 0.34 + 1, wide * offset + 1, silo), SHADE);
        tops.add(INK, round(deep * 0.34, wide * offset, silo));
        tops.add(0xece6d8, round(deep * 0.34, wide * offset, silo * 0.8));
      }
    } else if (mine) {
      // A conveyor across the yard between the pit and the ore heap.
      const ore = model === COPPER_MINE ? COPPER_ORE : IRON_ORE;
      const pit = -side * wide * 0.39;
      const heap = side * wide * 0.43;
      const radius = Math.min(deep, wide) * (0.32 + noise(seed + 47) * 0.12);
      pads.add(0x9a8f7a, part(0, 0, deep * 0.88, wide * 0.92));
      pads.add(INK, part(-deep * 0.32, 0, deep * 0.08, wide * 0.43));
      objects.add(0xc5c3c0, part(-deep * 0.32, 0, deep * 0.035, wide * 0.43));
      roofs.add(mix(ore, INK, 0.35), round(-deep * 0.32, pit, radius));
      roofs.add(ore, round(-deep * 0.32, pit, radius * 0.68));
      const pile = Math.min(deep, wide) * 0.3;
      details.add(INK, round(-deep * 0.32, heap, pile));
      details.add(ore, round(-deep * 0.32, heap, pile * 0.85));
      tops.add(mix(ore, 0xffffff, 0.25), round(-deep * 0.38, heap, pile * 0.46));
      row(deep * 0.64, -side * wide * 0.55, 5);
      // Processing shed
      const shed = side * wide * 0.18;
      walls(deep * 0.42, shed, deep * 0.32, wide * 0.42, 1.6, FACTORY_ROOF);
      roofs.add(FACTORY_ROOF, part(deep * 0.42, shed, deep * 0.32, wide * 0.42));
      details.add(ore, part(deep * 0.42, shed, 1.1, wide * 0.34));
    } else if (model === FISHING_HARBOUR) {
      // Timber quay + blue boathouse + docked trawler boats
      pads.add(HARBOUR_WOOD, part(0, 0, deep * 0.88, wide * 0.92));
      roofs.add(WATER, part(-deep * 0.42, 0, deep * 0.46, wide * 0.84));
      // Pier fingers
      for (const p of [-0.52, 0.0, 0.52]) {
        details.add(HARBOUR_WOOD, part(-deep * 0.35, wide * p, deep * 0.44, wide * 0.09));
      }
      row(deep * 0.53, wide * 0.55, 3);
      // Boathouse
      walls(deep * 0.36, -wide * 0.32, deep * 0.34, wide * 0.46, 1.5, 0x3b86c4, false);
      pitched(deep * 0.36, -wide * 0.32, deep * 0.34, wide * 0.46, 0x3b86c4);
      // Docked white boats
      for (const b of [-0.26, 0.26]) {
        const berth = -deep * (0.37 + 0.12 * noise(seed + (b > 0 ? 8 : 9)));
        details.add(INK, part(berth, wide * b, deep * 0.3, wide * 0.09));
        tops.add(0xffffff, part(berth, wide * b, deep * 0.25, wide * 0.065));
        tops.add(0x337699, part(berth, wide * b, deep * 0.08, wide * 0.055));
      }
    } else if (model === FOOD_FACTORY) {
      // Clean amber/white processing hall + storage silos
      walls(-deep * 0.22, 0, deep * 0.62, wide * 0.9, 1.9, FOOD_ROOF);
      roofs.add(FOOD_ROOF, part(-deep * 0.22, 0, deep * 0.62, wide * 0.9));
      roofs.add(0xfff7e2, part(-deep * 0.22, -wide * 0.14, deep * 0.46, wide * 0.56));
      for (const skylight of [-0.45, -0.14, 0.17]) {
        details.add(0xf6d190, part(-deep * 0.22, wide * skylight, deep * 0.35, wide * 0.075));
      }
      for (const sy of [-0.45, -0.05, 0.35]) {
        tower(deep * sy - deep * 0.22, wide * 0.64, 3.5, 13, 0xfff6dc);
        tops.add(INK, round(deep * sy - deep * 0.22, wide * 0.64, 4.0));
        tops.add(0xfaf4e6, round(deep * sy - deep * 0.22, wide * 0.64, 3.2));
      }
    } else if (model === COPPER_FACTORY) {
      // Sawtooth roof factory with copper trim & tall chimney
      walls(-deep * 0.22, 0, deep * 0.62, wide * 0.92, 2.0, COPPER_ORE);
      const teeth = 5;
      for (let t = 0; t < teeth; t++) {
        const along = ((t + 0.5) / teeth - 0.5) * 2 * wide * 0.9;
        const half = (wide * 0.9) / teeth;
        roofs.add(mix(COPPER_ORE, 0xffffff, 0.24), part(-deep * 0.22, along - half / 2, deep * 0.62, half / 2));
        roofs.add(mix(COPPER_ORE, INK, 0.16), part(-deep * 0.22, along + half / 2, deep * 0.62, half / 2));
      }
      tower(-deep * 0.5, -wide * 0.66, 2.6, 26, COPPER_ORE, INK);
      shadows.add(0x000000, round(-deep * 0.5 + 3, -wide * 0.66 + 3, 3.4), SHADE);
      tops.add(INK, round(-deep * 0.5, -wide * 0.66, 3.4));
      tops.add(0xf3d4b8, round(-deep * 0.5, -wide * 0.66, 2.5));
    } else if (model === STEEL_MILL) {
      // Massive dark industrial steelworks with twin blast furnaces & slag yard
      walls(-deep * 0.22, 0, deep * 0.64, wide * 0.94, 2.6, STEEL_ROOF);
      const bays = 6;
      for (let b = 0; b < bays; b++) {
        const along = ((b + 0.5) / bays - 0.5) * 2 * wide * 0.92;
        const half = (wide * 0.92) / bays;
        roofs.add(mix(STEEL_ROOF, 0xffffff, 0.2), part(-deep * 0.22, along - half / 2, deep * 0.64, half / 2));
        roofs.add(mix(STEEL_ROOF, INK, 0.22), part(-deep * 0.22, along + half / 2, deep * 0.64, half / 2));
      }
      // Twin blast furnace smokestacks with glowing orange vents
      for (const sx of [-0.62, -0.34]) {
        tower(-deep * 0.52, wide * sx, 3.4, 32, STEEL_ROOF, 0xd96b43);
        shadows.add(0x000000, round(-deep * 0.52 + 4, wide * sx + 4, 4.4), SHADE);
        tops.add(INK, round(-deep * 0.52, wide * sx, 4.4));
        tops.add(0xd96b43, round(-deep * 0.52, wide * sx, 3.1));
      }
    }
    if (solids) solids.ends.push(solids.faces.indices.length);
  }

  if (edges) edges.drawOn(solids!.edges!, groundOpacity);
  for (const fills of [gardens, kerbs, pads, objects, accents]) fills.drawOn(drives, groundOpacity);
  for (const [set, target] of [[flat, layer], [raised, solids?.overhead]] as const) {
    if (!target) continue;
    for (const fills of [set.shadows, set.outlines, set.roofs, set.details, set.tops]) fills.drawOn(target, roofOpacity);
  }
  return layouts;
}
