// The buildings of the town, seen from above: each model has its own shape.

import type { Graphics } from 'pixi.js';
import { model_count, model_facts, model_kind, model_name, model_size } from './pkg/sim_wasm.js';
import { Fills, box, noise } from './draw';
import {
  FACTORY_ROOF,
  HEDGE,
  HOME_ROOFS,
  INK,
  LEISURE_ROOF,
  LOTS,
  OFFICE_ROOF,
  PARK,
  PITCH,
  SHADE,
  SHADOW,
  STREET,
  TREES,
  WATER,
  WATER_EDGE,
  WORK_ROOF,
  mix,
} from './theme';

/** A model of building, as the simulation describes it. */
export interface Model {
  name: string;
  /** What it is for: 0 homes, 1 work, 2 leisure. */
  kind: number;
  /** How much of the road it takes up, and how far back it goes, m. */
  width: number;
  depth: number;
  /** What it does for the town, a few words each. */
  facts: string[];
}

/** Every model, by the number the simulation gives it. */
export function readCatalogue(): Model[] {
  return Array.from({ length: model_count() }, (_, model) => {
    const [width, depth] = model_size(model);
    return {
      name: model_name(model),
      kind: model_kind(model),
      width,
      depth,
      facts: model_facts(model).split(' · '),
    };
  });
}

// The models, by number.
const COTTAGE = 0;
const TERRACE = 1;
const FLATS = 2;
const WORKSHOP = 3;
const FACTORY = 4;
const OFFICES = 5;
const PARK_MODEL = 6;
const CAFE = 7;

/** Thickness of the outline round a building, m. */
const OUTLINE = 0.4;
/** Where the light comes from: the north west. */
const LIGHT = [-Math.SQRT1_2, -Math.SQRT1_2];
/** Width of the drive of each kind of building, m. */
const DRIVES = [2.6, 5.5, 3.4];

/** The corners of the ground that a building stands on. `facing` is the
 *  direction it faces, in radians. */
export function footprint(x: number, y: number, facing: number, width: number, depth: number): number[] {
  return box(x, y, Math.cos(facing), Math.sin(facing), depth / 2, width / 2);
}

/** A round shape, as corners. */
function disc(x: number, y: number, radius: number): number[] {
  const corners: number[] = [];
  for (let corner = 0; corner < 14; corner++) {
    const turn = (corner / 14) * 2 * Math.PI;
    corners.push(x + radius * Math.cos(turn), y + radius * Math.sin(turn));
  }
  return corners;
}

/** Draws the garden and the drive of every building on `drives`, to go
 *  under the roads, and the building itself on `layer`. `buildings` has x,
 *  y, the direction the building faces in radians and its model for each.
 *  `pavement` is how far a building is from the edge of its road, m. */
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
  // Within each of these a colour is drawn over those first used before
  // it. So whatever goes on top of an outline is added after that outline.

  for (let at = 0; at < buildings.length; at += 4) {
    const [x, y, facing, model] = [buildings[at], buildings[at + 1], buildings[at + 2], buildings[at + 3]];
    const { kind, width, depth } = catalogue[model];
    // `front` points at the road; `side` runs along it.
    const [frontX, frontY] = [Math.cos(facing), Math.sin(facing)];
    const [sideX, sideY] = [-frontY, frontX];
    // Half the plot along the road, and half of it away from the road.
    const [wide, deep] = [width / 2, depth / 2];
    const at2 = (forward: number, along: number): [number, number] => [
      x + frontX * forward + sideX * along,
      y + frontY * forward + sideY * along,
    ];
    /** A box `halfDeep` by `halfWide`, its middle `forward` metres towards
     *  the road from the middle of the plot and `along` metres along it. */
    const part = (forward: number, along: number, halfDeep: number, halfWide: number) =>
      box(...at2(forward, along), frontX, frontY, halfDeep, halfWide);
    const round = (forward: number, along: number, radius: number) => disc(...at2(forward, along), radius);
    /** The walls of a building: its shadow, which is longer the taller it
     *  is, and its outline. */
    const walls = (forward: number, halfDeep: number, halfWide: number, height = 1) => {
      const shadow = part(forward, 0, halfDeep, halfWide).map((value) => value + SHADOW * height);
      shadows.add(0x000000, shadow, SHADE);
      outlines.add(INK, part(forward, 0, halfDeep + OUTLINE, halfWide + OUTLINE));
    };
    /** A pitched roof with its ridge along the road: the slope that faces
     *  the light is paler than the other. */
    const pitched = (forward: number, along: number, halfDeep: number, halfWide: number, roof: number) => {
      // In a few steps, so that a street of houses shares its colours.
      const lit = Math.round(2 * (frontX * LIGHT[0] + frontY * LIGHT[1])) / 2;
      roofs.add(mix(roof, 0xffffff, 0.14 + 0.14 * lit), part(forward + halfDeep / 2, along, halfDeep / 2, halfWide));
      roofs.add(mix(roof, INK, 0.1 + 0.14 * lit), part(forward - halfDeep / 2, along, halfDeep / 2, halfWide));
      details.add(INK, part(forward, along, 0.16, halfWide));
      tops.add(INK, part(forward - halfDeep * 0.5, along + halfWide * 0.5, 0.75, 0.75));
      tops.add(STREET, part(forward - halfDeep * 0.5, along + halfWide * 0.5, 0.42, 0.42));
    };
    const seed = Math.round(x * 31 + y * 17);
    const homeRoof = (unit: number) => HOME_ROOFS[Math.floor(noise(seed + unit) * HOME_ROOFS.length)];

    // Mown ground round the building, and a drive from it to under the
    // edge of the road.
    gardens.add(LOTS, part(0, 0, deep + 1, wide + 1));
    if (model !== PARK_MODEL) {
      const [from, to] = [0, deep + pavement + 0.5];
      const drive = DRIVES[kind] / 2;
      kerbs.add(INK, part((from + to) / 2, 0, (to - from) / 2, drive + OUTLINE));
      pads.add(STREET, part((from + to) / 2, 0, (to - from) / 2 + 0.5, drive));
    }

    if (model === COTTAGE) {
      walls(0, deep * 0.68, wide * 0.84);
      pitched(0, 0, deep * 0.68, wide * 0.84, homeRoof(0));
    } else if (model === TERRACE) {
      // Three houses under one ridge, each with its own roof.
      walls(0, deep * 0.66, wide * 0.9);
      for (const unit of [-1, 0, 1]) {
        pitched(0, unit * wide * 0.6, deep * 0.66, wide * 0.3, homeRoof(unit));
        if (unit < 1) details.add(INK, part(0, (unit + 0.5) * wide * 0.6, deep * 0.66, 0.14));
      }
    } else if (model === FLATS) {
      // A tall block: a flat roof with a raised edge and a stair head.
      const roof = mix(homeRoof(0), 0xffffff, 0.3);
      walls(-deep * 0.06, deep * 0.78, wide * 0.84, 2.6);
      roofs.add(roof, part(-deep * 0.06, 0, deep * 0.78, wide * 0.84));
      roofs.add(mix(roof, 0xffffff, 0.45), part(-deep * 0.06, 0, deep * 0.62, wide * 0.7));
      for (const along of [-0.42, 0.42]) {
        tops.add(INK, part(-deep * 0.06, wide * along, 1.5, 1.5));
        tops.add(mix(roof, INK, 0.25), part(-deep * 0.06, wide * along, 1.1, 1.1));
      }
    } else if (model === WORKSHOP) {
      // A flat roof with a raised edge and machinery on it.
      walls(0, deep * 0.86, wide * 0.86);
      roofs.add(WORK_ROOF, part(0, 0, deep * 0.86, wide * 0.86));
      roofs.add(mix(WORK_ROOF, 0xffffff, 0.35), part(0, 0, deep * 0.64, wide * 0.64));
      for (const along of [-0.34, 0.2]) {
        tops.add(INK, part(-deep * 0.3, wide * along, 0.95, 1.15));
        tops.add(0xeef2f8, part(-deep * 0.3, wide * along, 0.62, 0.82));
      }
    } else if (model === FACTORY) {
      // A long shed at the back of a yard, its roof in saw teeth, and a
      // chimney.
      pads.add(STREET, part(deep * 0.6, 0, deep * 0.4 + 0.5, wide * 0.9));
      walls(-deep * 0.3, deep * 0.62, wide * 0.92, 1.8);
      const teeth = 7;
      for (let tooth = 0; tooth < teeth; tooth++) {
        const along = ((tooth + 0.5) / teeth - 0.5) * 2 * wide * 0.92;
        const half = (wide * 0.92) / teeth;
        roofs.add(mix(FACTORY_ROOF, 0xffffff, 0.3), part(-deep * 0.3, along - half / 2, deep * 0.62, half / 2));
        roofs.add(mix(FACTORY_ROOF, INK, 0.12), part(-deep * 0.3, along + half / 2, deep * 0.62, half / 2));
      }
      shadows.add(0x000000, round(-deep * 0.62 + 3, -wide * 0.7 + 3, 1.9), SHADE);
      tops.add(INK, round(-deep * 0.62, -wide * 0.7, 1.9));
      tops.add(0xf1d9c8, round(-deep * 0.62, -wide * 0.7, 1.45));
      tops.add(INK, round(-deep * 0.62, -wide * 0.7, 0.7));
    } else if (model === OFFICES) {
      // A tall block with a grid of roof lights.
      walls(0, deep * 0.8, wide * 0.8, 2.6);
      roofs.add(OFFICE_ROOF, part(0, 0, deep * 0.8, wide * 0.8));
      for (const forward of [-0.45, 0, 0.45]) {
        for (const along of [-0.45, 0, 0.45]) {
          roofs.add(mix(OFFICE_ROOF, 0xffffff, 0.55), part(deep * forward, wide * along, deep * 0.15, wide * 0.15));
        }
      }
    } else if (model === PARK_MODEL) {
      // A lawn inside a hedge, a path to a pond, and trees.
      outlines.add(HEDGE, part(0, 0, deep, wide));
      roofs.add(PARK, part(0, 0, deep - 0.7, wide - 0.7));
      details.add(STREET, part(deep * 0.55, 0, deep * 0.45 + pavement / 2, 1));
      details.add(STREET, round(deep * 0.1, 0, 4.4));
      details.add(WATER_EDGE, round(deep * 0.1, 0, 3.3));
      tops.add(WATER, round(deep * 0.1, 0, 2.8));
      const trees = [
        [-0.62, -0.7, 2.3],
        [-0.55, 0.62, 2.7],
        [0.5, -0.66, 2.1],
        [0.58, 0.7, 2.4],
        [-0.7, -0.05, 1.9],
      ];
      trees.forEach(([forward, along, radius], tree) => {
        // The seed is below zero where the park's place on the map is.
        const { crown, light } = TREES[Math.abs(seed + tree) % TREES.length];
        const [treeX, treeY] = at2(deep * forward, wide * along);
        shadows.add(0x000000, disc(treeX + radius * 0.45, treeY + radius * 0.45, radius), SHADE);
        details.add(INK, disc(treeX, treeY, radius * 1.12));
        tops.add(crown, disc(treeX, treeY, radius));
        tops.add(light, disc(treeX - radius * 0.26, treeY - radius * 0.26, radius * 0.55));
      });
    } else if (model === CAFE) {
      // A striped awning, and tables outside.
      walls(-deep * 0.1, deep * 0.72, wide * 0.84);
      roofs.add(LEISURE_ROOF, part(-deep * 0.1, 0, deep * 0.72, wide * 0.84));
      for (const along of [-0.6, -0.2, 0.2, 0.6]) {
        details.add(0xfff6d6, part(-deep * 0.1, wide * 0.84 * along, deep * 0.72, wide * 0.084));
      }
      for (const along of [-0.62, 0.62]) {
        tops.add(INK, round(deep * 0.84, wide * along, 1.05));
        tops.add(0xff8fa3, round(deep * 0.84, wide * along, 0.72));
      }
    } else {
      // A pitch with its lines, and a pavilion by the road.
      outlines.add(INK, part(-deep * 0.12, 0, deep * 0.8 + OUTLINE, wide * 0.94 + OUTLINE));
      roofs.add(PITCH, part(-deep * 0.12, 0, deep * 0.8, wide * 0.94));
      const [halfDeep, halfWide, line] = [deep * 0.66, wide * 0.8, 0.22];
      for (const forward of [-1, 1]) {
        details.add(0xffffff, part(-deep * 0.12 + forward * halfDeep, 0, line, halfWide));
      }
      for (const along of [-1, 0, 1]) {
        details.add(0xffffff, part(-deep * 0.12, along * halfWide, halfDeep, line));
      }
      details.add(0xffffff, round(-deep * 0.12, 0, 3.4));
      tops.add(PITCH, round(-deep * 0.12, 0, 3));
      tops.add(0xffffff, part(-deep * 0.12, 0, 3, line));
      shadows.add(0x000000, part(deep * 0.84, -wide * 0.62, 1.9, wide * 0.3).map((value) => value + SHADOW), SHADE);
      tops.add(INK, part(deep * 0.84, -wide * 0.62, 1.9 + OUTLINE, wide * 0.3 + OUTLINE));
      tops.add(LEISURE_ROOF, part(deep * 0.84, -wide * 0.62, 1.9, wide * 0.3));
      tops.add(0xfff6d6, part(deep * 0.84, -wide * 0.62, 0.5, wide * 0.3));
    }
  }

  gardens.drawOn(drives);
  kerbs.drawOn(drives);
  pads.drawOn(drives);
  shadows.drawOn(layer);
  outlines.drawOn(layer);
  roofs.drawOn(layer);
  details.drawOn(layer);
  tops.drawOn(layer);
}
