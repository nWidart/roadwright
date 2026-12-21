// The colours of the map. One place, so that the whole town reads as one
// drawing: flat fills, one ink for every outline, light from the north west.

/** The outline round everything. */
export const INK = 0x2b3350;
export const BUS_SIGN = 0x2459a7;

export const GRASS = 0xa8d672;
/** Lighter and darker patches on the grass. */
export const MEADOW = 0xb9e283;
export const ROUGH = 0x98cb69;
/** The ground beside a road: packed earth and gravel at its edge, then
 *  dry, worn grass before the meadow. Lighter and warmer than the lawn. */
export const ROADSIDE_EARTH = 0xd8caa3;
export const ROADSIDE_GRASS = 0xbccb88;
/** Lush green fertile soil where Farms must be placed. */
export const FERTILE = 0x73c44b;

export const SAND = 0xf3e3a6;
export const WATER = 0x74c7ec;
export const SHALLOWS = 0x86dfdf;
export const WATER_EDGE = 0x3f93c4;

/** A mountain from its foot to its top. */
export const ROCK = [0x8a8fa6, 0xa3a8bc, 0xc2c6d6, 0xffffff];

/** Crown and highlight of each kind of tree: two leafy ones and a fir. */
export const TREES = [
  { crown: 0x5fb04e, light: 0x86d166 },
  { crown: 0x4f9d4b, light: 0x72bf5a },
  { crown: 0x3c8a5a, light: 0x57a873 },
];
/** Crown and highlight of bushes: a little paler than trees. */
export const SHRUBS = TREES.slice(0, 2).map(({ crown, light }) => ({ crown: mix(crown, GRASS, 0.45), light: mix(light, GRASS, 0.45) }));

/** Road surfaces, from a town street to a motorway. */
export const STREET = 0xfbf7ec;
const AVENUE = 0xffe9a8;
const BOULEVARD = 0xefbb78;
const COUNTRY = 0xb3b0a4;
export const MOTORWAY = 0x69778f;
export const ROAD_COLOURS = [STREET, AVENUE, BOULEVARD, COUNTRY, MOTORWAY];
export const SHOULDER_SHADE = 0.23;

/** The map and toolbar use the same surface for a speed limit in m/s.
 *  Round as the simulation does before looking up the limit. */
export function roadColour(speed: number): number {
  switch (Math.round(speed * 3.6)) {
    case 120: return MOTORWAY;
    case 90: return COUNTRY;
    case 70: return BOULEVARD;
    default: return speed >= 12 ? AVENUE : STREET;
  }
}

/** Light paint stands out on the dark surface of a motorway. */
export function roadInk(speed: number): number {
  return roadColour(speed) === MOTORWAY ? PAPER : INK;
}

/** The deck of a bridge, either side of its road. */
export const BRIDGE = 0xd8cdbb;

/** The colour of each level a road can be at, from the ground up: a raised
 *  road is tinted with it, and the level chip and buttons show it. */
export const LEVELS = [STREET, 0x6fbdf0, 0xb88cf0];
/** How much of the colour of its level a raised road takes on. */
export const LEVEL_TINT = 0.38;
/** The pillars under a raised road. */
export const PILLAR = 0xc9c1b1;

/** The ground round a building: mown, so paler than the country. */
export const LOTS = 0xd3ecaa;

/** Roofs of homes: a street of houses is not all one colour. */
export const HOME_ROOFS = [0xf2695c, 0xe8804a, 0xd9534f];
export const COMMERCIAL_ROOF = 0x2ea7c8;
export const WORK_ROOF = 0x3f8fe8;
export const FACTORY_ROOF = 0x7f8fb5;
export const OFFICE_ROOF = 0x4b74c9;
export const LEISURE_ROOF = 0xf6c12c;
export const FARM_FIELD = 0xe4c75c;
export const FARM_BARN = 0xc94f3d;
export const COPPER_ORE = 0xd9753b;
export const IRON_ORE = 0x6c758a;
export const STEEL_ROOF = 0x525c73;
export const HARBOUR_WOOD = 0xb68a5c;
export const FOOD_ROOF = 0xf2ae43;
/** The lawn of a park, the hedge round it, and the grass of a pitch. */
export const PARK = 0xb9e283;
export const HEDGE = 0x4f9d4b;
export const PITCH = 0x7ccf63;

/** Paint of the cars. */
export const CARS = [
  0xef5d5d, 0xff9f43, 0xffd43b, 0x51cf66, 0x22b8cf, 0x4c8dff, 0x9775fa, 0xf783ac, 0xf8f9fa,
];

/** Lanes in the traffic overlay, by the seconds that traffic loses on them:
 *  each colour is for lanes that lose less than `upTo`. They are drawn on
 *  ink. From the second on they darken as well as redden, so that slow lanes
 *  can be told from slower ones without colour. */
export const DELAYS = [
  { upTo: 6, color: 0x8fe07a },
  { upTo: 12, color: 0xdcea5c },
  { upTo: 20, color: 0xffd43b },
  { upTo: 35, color: 0xff9530 },
  { upTo: 60, color: 0xee4a3c },
  { upTo: Infinity, color: 0xa3215a },
];

/** Roads in the congestion overlay, by how many times as long as at their
 *  speed limit traffic takes to drive them: each colour is for roads slower
 *  than the one before and less slow than `upTo`. The colours are those of
 *  the traffic overlay. */
export const SLOWNESS = [1.25, 1.6, 2.2, 3, 5, Infinity].map((upTo, step) => ({
  upTo,
  color: DELAYS[step].color,
}));

/** Homes in the happiness overlay, by how happy those who live there are,
 *  from 0 to 1: each colour is for homes less happy than `upTo`. */
export const MOODS = [
  { upTo: 0.4, color: 0xee4a3c, name: 'bored' },
  { upTo: 0.7, color: 0xffd43b, name: 'all right' },
  { upTo: Infinity, color: 0x8fe07a, name: 'happy' },
];

/** A road being drawn that can be built, and one that cannot or is to go. */
export const BUILDABLE = 0x39a0ff;
export const REFUSED = 0xff5a4d;
/** Where a road being built meets a road or a junction there already. */
export const MEETS = 0x7dffb0;
/** Circles round buildings that pollute the air or make noise. */
export const POLLUTED = 0xf2695c;
export const NOISY = 0xa64df0;
/** A place of work that closed: greyed out. */
export const CLOSED = 0x9aa0b4;

/** Rings round the places of the person being looked at, by the kind the
 *  simulation gives them: where they are, home, work, where they are going. */
export const PLACE_RINGS = [0xffffff, 0x7dffb0, 0x7db8ff, 0xffc857];
export const ROUTE = 0xffd43b;
/** The paper of the page, for what is drawn on the map as a note is. */
export const PAPER = 0xfffdf5;

/** How dark a shadow is, and how far it falls to the south east, m. */
export const SHADE = 0.16;
export const SHADOW = 1.6;
/** The colour of the shadows and contact shades of the solids in the
 *  tilted view: red, green and blue, from 0 to 1. */
export const SOLID_SHADOW = [0.033, 0.045, 0.084];

/** A colour as CSS writes it. */
export function hex(color: number): string {
  return `#${color.toString(16).padStart(6, '0')}`;
}

/** One colour moved `share` of the way to another. */
export function mix(from: number, to: number, share: number): number {
  const channel = (shift: number) => {
    const [a, b] = [(from >> shift) & 255, (to >> shift) & 255];
    return Math.round(a + (b - a) * share) << shift;
  };
  return channel(16) | channel(8) | channel(0);
}

/** A colour as a shader writes it, to three places. */
export function glsl(colour: number): string {
  return `vec3(${[16, 8, 0].map(shift => (((colour >> shift) & 255) / 255).toFixed(3)).join(', ')})`;
}

/** The colours of the lamps of traffic lights. */
export const LAMPS = { red: 0xe5484d, amber: 0xffb224, green: 0x3fbf5a };
