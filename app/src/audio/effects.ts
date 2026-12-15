// The web mixer and the iOS build use the same recordings and levels.
export type Bus = 'ui' | 'build' | 'world';

// Keep a row of buildings from drowning out the clicks of the tools.
export const MOST_AT_ONCE: Record<Bus, number> = { ui: 4, build: 6, world: 3 };

export interface Sound {
  /** Names of files in `public/sounds`, played in turn at random. */
  files: string[];
  bus: Bus;
  /** How loud, 0 to 1. */
  gain: number;
  /** The least time between two plays, ms. */
  gap: number;
  /** Each layer plays one file with the main sound. Delay is in seconds. */
  layers?: { files: string[]; gain: number; delay?: number; rate?: number }[];
}

const numbered = (name: string, numbers: number[]) =>
  numbers.map((number) => `${name}_${String(number).padStart(3, '0')}`);

export const SOUNDS = {
  tool: { files: numbered('click', [2, 3, 4, 5]), bus: 'ui', gain: 0.43, gap: 40 },
  choose: { files: numbered('select', [1, 2]), bus: 'ui', gain: 0.25, gap: 40 },
  /** A mark of the ruler along a road being drawn. */
  tick: { files: numbered('tick', [1, 2, 4]), bus: 'ui', gain: 0.13, gap: 45 },
  roadStart: { files: numbered('impactWood_light', [0, 1, 2]), bus: 'build', gain: 0.34, gap: 60 },
  /** A thud, and gravel on top. */
  roadBuilt: {
    files: numbered('impactPlank_medium', [0, 1, 2, 3]),
    bus: 'build',
    gain: 0.45,
    gap: 80,
    layers: [
      { files: ['thump'], gain: 0.42 },
      { files: numbered('footstep_concrete', [0, 1, 2]), gain: 0.24, delay: 0.018 },
    ],
  },
  refused: { files: numbered('error', [4, 8]), bus: 'ui', gain: 0.22, gap: 150 },
  upgrade: { files: numbered('confirmation', [1]), bus: 'ui', gain: 0.23, gap: 150 },
  up: { files: numbered('maximize', [3]), bus: 'ui', gain: 0.3, gap: 60 },
  down: { files: numbered('minimize', [3]), bus: 'ui', gain: 0.3, gap: 60 },
  /** A knock, and a little sparkle on top. */
  place: {
    files: numbered('impactWood_medium', [0, 1, 2]),
    bus: 'build',
    gain: 0.52,
    gap: 70,
    layers: [
      { files: ['thump'], gain: 0.36, rate: 1.28 },
      { files: numbered('glass', [2, 3]), gain: 0.13, delay: 0.025 },
    ],
  },
  demolish: {
    files: numbered('impactMining', [0, 1, 2]),
    bus: 'build',
    gain: 0.46,
    gap: 120,
    layers: [{ files: ['thump'], gain: 0.48, rate: 0.82 }],
  },
  sign: { files: numbered('switch', [2, 4, 5]), bus: 'build', gain: 0.4, gap: 60 },
  look: { files: numbered('question', [2]), bus: 'ui', gain: 0.11, gap: 100 },
  close: { files: ['latch'], bus: 'ui', gain: 0.22, gap: 60 },
  pause: { files: numbered('toggle', [1, 2]), bus: 'ui', gain: 0.3, gap: 60 },
  undo: { files: numbered('back', [1, 2, 3, 4]), bus: 'ui', gain: 0.35, gap: 50 },
  /** A home that went up by itself. */
  grow: { files: numbered('bong', [1]), bus: 'world', gain: 0.1, gap: 400 },
  unlock: { files: numbered('confirmation', [3]), bus: 'ui', gain: 0.32, gap: 500 },
} satisfies Record<string, Sound>;

export type SoundName = keyof typeof SOUNDS;
