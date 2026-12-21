import { DELAYS, MOODS, SLOWNESS } from '../theme.ts';

const grey = 0xb4babb, green = 0x51cf66, yellow = 0xffd43b, red = 0xee4a3c;
const penalties = [
  { upTo: 0, color: grey, label: 'N/A' },
  { upTo: Number.EPSILON, color: green, label: 'None' },
  { upTo: 0.1, color: yellow, label: '<10%' },
  { upTo: Infinity, color: red, label: '≥10%' },
];

function ranges(scale: typeof DELAYS) {
  return scale.map(({ color, upTo }, i) => {
    const from = scale[i - 1]?.upTo;
    const label = i === 0 ? `<${upTo}` : upTo === Infinity ? `≥${from}` : `${from}–${upTo}`;
    return { color, upTo, label };
  });
}

export const liveModes = [
  { color: 0x4bddb1, label: 'Walking' },
  { color: 0xff924d, label: 'Driving' },
  { color: 0x9676ff, label: 'On bus' },
];

// Native maps still receive one reading per supplier. The web map also
// distinguishes routes, potential customers and deliveries in transit.
export const supplierBands = [
  { upTo: 0, color: grey, label: 'Buyers full' },
  { upTo: 0.3, color: red, label: 'Poor' },
  { upTo: 0.7, color: yellow, label: 'Delayed' },
  { upTo: Infinity, color: green, label: 'Flowing' },
];

export const layers = {
  demand: {
    title: 'Bus demand', unit: 'workers', bands: [
      { upTo: 1, color: 0xff665e, label: 'No link' },
      { upTo: 2, color: 0xffc64a, label: '1 change' },
      { upTo: Infinity, color: 0x24d4b0, label: 'Direct' },
    ],
  },
  traffic: { title: 'Delay per lane (s)', unit: 'lanes', bands: ranges(DELAYS) },
  congestion: { title: 'Travel time vs free flow (×)', unit: 'roads', bands: ranges(SLOWNESS) },
  usage: {
    title: 'Vehicles per lane', unit: 'lanes', bands: [
      { upTo: 1, color: 0xadb5bd, label: 'Empty' },
      { upTo: 3, color: 0x4dabf7, label: '1–2' },
      { upTo: 6, color: 0x845ef7, label: '3–5' },
      { upTo: Infinity, color: 0xf06595, label: '6+' },
    ],
  },
  logistics: {
    // Each line reads what happened between one supplier and one buyer:
    // -3 no route, -2 buyer full, -1 nothing lately, 0 a load on the way,
    // above 0 the health of a recent delivery.
    title: 'Freight links', unit: 'links', bands: [
      { upTo: -2.5, color: 0xbd254a, label: 'No route' },
      { upTo: -1.5, color: 0x868e96, label: 'Buyer full' },
      { upTo: -0.5, color: grey, label: 'Could supply' },
      { upTo: Number.EPSILON, color: 0x4dabf7, label: 'On the way' },
      ...supplierBands.slice(1),
    ],
  },
  access: {
    title: 'Routes for needed trips', unit: 'plots', bands: [
      { upTo: 0, color: grey, label: 'Unknown' },
      { upTo: 1, color: green, label: 'Has route' },
      { upTo: Infinity, color: red, label: 'Blocked' },
    ],
  },
  noise: { title: 'Noise penalty', unit: 'plots', bands: penalties },
  air: { title: 'Air pollution penalty', unit: 'plots', bands: penalties },
  mood: {
    title: 'Happiness', unit: 'homes',
    bands: MOODS.map(({ color, upTo, name }) => ({ color, upTo, label: name })),
  },
};

export type Layer = keyof typeof layers;

// The map, counts and camera all use the same classification. Plot effects
// come in triples. A home without residents has no mood reading.
export function classify(layer: Layer, values: Float32Array) {
  const { bands } = layers[layer];
  const field = ['access', 'noise', 'air'].indexOf(layer);
  const stride = field < 0 ? 1 : 3;
  const groups = new Int8Array(values.length / stride);
  const counts = bands.map(() => 0);
  for (let i = 0, at = Math.max(0, field); i < groups.length; i++, at += stride) {
    const value = values[at];
    // Compare at the same precision as the simulation (for example 0.7).
    const group = layer === 'mood' && value < 0 ? -1 : bands.findIndex(band => value < Math.fround(band.upTo));
    groups[i] = group;
    if (group >= 0) counts[group]++;
  }
  return { groups, counts };
}
