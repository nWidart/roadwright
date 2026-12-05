// Sounds for what the player does and for what the town does by itself.
// The files are Kenney's (CC0), in `public/sounds`.

/** The kinds of sound. Each kind has its own most sounds at once, so that a
 *  row of buildings never drowns out the clicks of the tools. */
type Bus = 'ui' | 'build' | 'world';

const MOST_AT_ONCE: Record<Bus, number> = { ui: 4, build: 6, world: 3 };

interface Sound {
  /** Names of files in `public/sounds`, played in turn at random. */
  files: string[];
  bus: Bus;
  /** How loud, 0 to 1. The files are all equally loud at their peak. */
  gain: number;
  /** The least time between two plays, ms. */
  gap: number;
  /** Quieter files that play with it, one of them each time. */
  layer?: { files: string[]; gain: number };
}

const numbered = (name: string, numbers: number[]) =>
  numbers.map((number) => `${name}_${String(number).padStart(3, '0')}`);

const SOUNDS = {
  tool: { files: numbered('click', [2, 3, 4, 5]), bus: 'ui', gain: 0.35, gap: 40 },
  choose: { files: numbered('select', [1, 2]), bus: 'ui', gain: 0.25, gap: 40 },
  /** A mark of the ruler along a road being drawn. */
  tick: { files: numbered('tick', [1, 2, 4]), bus: 'ui', gain: 0.18, gap: 30 },
  roadStart: { files: numbered('impactWood_light', [0, 1, 2]), bus: 'build', gain: 0.5, gap: 60 },
  /** A thud, and gravel on top. */
  roadBuilt: {
    files: numbered('impactPlank_medium', [0, 1, 2, 3]),
    bus: 'build',
    gain: 0.6,
    gap: 80,
    layer: { files: numbered('footstep_concrete', [0, 1, 2]), gain: 0.3 },
  },
  refused: { files: numbered('error', [4, 8]), bus: 'ui', gain: 0.22, gap: 150 },
  upgrade: { files: numbered('confirmation', [1]), bus: 'ui', gain: 0.3, gap: 150 },
  up: { files: numbered('maximize', [3]), bus: 'ui', gain: 0.3, gap: 60 },
  down: { files: numbered('minimize', [3]), bus: 'ui', gain: 0.3, gap: 60 },
  /** A knock, and a little sparkle on top. */
  place: {
    files: numbered('impactWood_medium', [0, 1, 2]),
    bus: 'build',
    gain: 0.6,
    gap: 70,
    layer: { files: numbered('glass', [2, 3]), gain: 0.15 },
  },
  demolish: { files: numbered('impactMining', [0, 1, 2]), bus: 'build', gain: 0.5, gap: 120 },
  sign: { files: numbered('switch', [2, 4, 5]), bus: 'build', gain: 0.4, gap: 60 },
  look: { files: numbered('question', [2]), bus: 'ui', gain: 0.18, gap: 100 },
  close: { files: numbered('close', [1]), bus: 'ui', gain: 0.25, gap: 100 },
  pause: { files: numbered('toggle', [1, 2]), bus: 'ui', gain: 0.3, gap: 60 },
  undo: { files: numbered('back', [1, 2, 3, 4]), bus: 'ui', gain: 0.35, gap: 50 },
  /** A home that went up by itself. */
  grow: { files: numbered('bong', [1]), bus: 'world', gain: 0.1, gap: 400 },
  unlock: { files: numbered('confirmation', [3]), bus: 'ui', gain: 0.4, gap: 500 },
} satisfies Record<string, Sound>;

export type SoundName = keyof typeof SOUNDS;

/** How far the pitch of each play strays, either way, so that a sound heard
 *  often never sounds the same twice. */
const PITCH_SPREAD = 0.05;
/** How far to the side a sound at the edge of the window goes, -1 to 1. */
const WIDEST_PAN = 0.6;
const MUTED_KEY = 'roadwright-muted';

// The files load once the page has, out of the way of the game's own. No
// sound can be heard before the player first presses something anyway.
const buffers = new Map<string, AudioBuffer>();
window.addEventListener(
  'load',
  () => {
    const decoder = new OfflineAudioContext(1, 1, 44100);
    const names = new Set(
      Object.values(SOUNDS).flatMap((sound: Sound) => [...sound.files, ...(sound.layer?.files ?? [])]),
    );
    for (const name of names) {
      fetch(`${import.meta.env.BASE_URL}sounds/${name}.mp3`)
        .then((response) => response.arrayBuffer())
        .then((data) => decoder.decodeAudioData(data))
        .then((buffer) => buffers.set(name, buffer))
        .catch(() => {
          // A sound that will not load is left out.
        });
    }
  },
  { once: true },
);

let out: { context: AudioContext; master: GainNode } | null = null;
const playing: Record<Bus, number> = { ui: 0, build: 0, world: 0 };
const lastPlayed = new Map<SoundName, { at: number; file: string }>();
let muted = readMuted();

function readMuted(): boolean {
  try {
    return localStorage.getItem(MUTED_KEY) === '1';
  } catch {
    return false;
  }
}

/** Opens the way out for sound on the player's first press: browsers let a
 *  page make sound only after that. */
function start() {
  if (out) return;
  const context = new AudioContext();
  const master = context.createGain();
  master.gain.value = muted ? 0 : 1;
  master.connect(context.destination);
  out = { context, master };
}
for (const event of ['pointerdown', 'keydown']) {
  window.addEventListener(event, start, { capture: true, once: true });
}

/** Any one of `files` but `last`, when there is a choice. */
function pick(files: string[], last?: string): string {
  const choice = files.length > 1 ? files.filter((file) => file !== last) : files;
  return choice[Math.floor(Math.random() * choice.length)];
}

/** Plays a sound. `x` is where it happens across the window, px, and puts
 *  it to that side. `rate` raises its pitch, or lowers it below 1. */
export function play(name: SoundName, { x, rate = 1, gain = 1 }: { x?: number; rate?: number; gain?: number } = {}) {
  if (!out || muted) return;
  const sound: Sound = SOUNDS[name];
  const now = performance.now();
  const last = lastPlayed.get(name);
  if (last && now - last.at < sound.gap) return;
  if (playing[sound.bus] >= MOST_AT_ONCE[sound.bus]) return;
  const file = pick(sound.files, last?.file);
  if (!buffers.has(file)) return;
  lastPlayed.set(name, { at: now, file });

  const { context, master } = out;
  // Everything that plays this time goes through one volume and one side.
  const volume = context.createGain();
  volume.gain.value = gain;
  let end: AudioNode = volume;
  if (x !== undefined) {
    const panner = context.createStereoPanner();
    const side = (x / window.innerWidth) * 2 - 1;
    panner.pan.value = Math.max(-1, Math.min(1, side)) * WIDEST_PAN;
    end = end.connect(panner);
  }
  end.connect(master);

  const pitch = rate * (1 + (Math.random() * 2 - 1) * PITCH_SPREAD);
  const voice = (buffer: AudioBuffer | undefined, loudness: number) => {
    if (!buffer) return;
    const source = context.createBufferSource();
    source.buffer = buffer;
    source.playbackRate.value = pitch;
    const level = context.createGain();
    level.gain.value = loudness;
    source.connect(level).connect(volume);
    source.start();
    return source;
  };
  const main = voice(buffers.get(file), sound.gain)!;
  if (sound.layer) voice(buffers.get(pick(sound.layer.files)), sound.layer.gain);
  playing[sound.bus] += 1;
  main.onended = () => (playing[sound.bus] -= 1);
}

export function isMuted(): boolean {
  return muted;
}

export function setMuted(now: boolean) {
  muted = now;
  if (out) out.master.gain.value = muted ? 0 : 1;
  try {
    localStorage.setItem(MUTED_KEY, muted ? '1' : '0');
  } catch {
    // Not remembered: it is muted for this visit only.
  }
}
