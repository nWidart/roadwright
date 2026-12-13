// Sounds for what the player does and for what the town does by itself.
// See public/sounds/CREDITS.txt for the sources.

import { sample } from './audio/sample';
import { audioPreferences, onAudioChange } from './audio/preferences';

/** The kinds of sound. Each kind has its own most sounds at once, so that a
 *  row of buildings never drowns out the clicks of the tools. */
type Bus = 'ui' | 'build' | 'world';

const MOST_AT_ONCE: Record<Bus, number> = { ui: 4, build: 6, world: 3 };

interface Sound {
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

const SOUNDS = {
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

/** How far the pitch of each play strays, either way, so that a sound heard
 *  often never sounds the same twice. */
const PITCH_SPREAD = 0.05;
/** How far to the side a sound at the edge of the window goes, -1 to 1. */
const WIDEST_PAN = 0.6;
const MUTED_KEY = 'roadwright-muted';

// The files load once the page has, out of the way of the game's own. No
// sound can be heard before the player first presses something anyway.
const buffers = new Map<string, AudioBuffer>();
function loadSounds() {
  let decoder: OfflineAudioContext;
  try {
    decoder = new OfflineAudioContext(1, 1, 44100);
  } catch {
    // The game can still open and play synthesized sounds without a decoder.
    return;
  }
  const names = new Set<string>();
  for (const sound of Object.values<Sound>(SOUNDS)) {
    for (const layer of [sound, ...(sound.layers ?? [])]) {
      for (const name of layer.files) names.add(name);
    }
  }
  for (const name of names) {
    fetch(`${import.meta.env.BASE_URL}sounds/${name}.mp3`)
      .then((response) => response.arrayBuffer())
      .then((data) => decoder.decodeAudioData(data))
      .then((buffer) => buffers.set(name, buffer))
      .catch(() => {
        // A sound that will not load is left out.
      });
  }
}

// The menu and town load this module dynamically, often after window.load.
if (document.readyState === 'complete') loadSounds();
else window.addEventListener('load', loadSounds, { once: true });

let out: ReturnType<typeof mixer> | undefined;
let suspendTimer: number | undefined;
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

function mixer() {
  const context = new AudioContext();
  const master = context.createGain();
  master.gain.value = 0;
  // Leave quiet sounds alone. Round off loud peaks when impacts overlap.
  const headroom = context.createGain();
  // A shaper only sees -1 to 1. Scale down before it and undo that in the curve.
  const range = 4;
  headroom.gain.value = 1 / range;
  const ceiling = context.createWaveShaper();
  const steps = 4096;
  ceiling.curve = Float32Array.from({ length: steps + 1 }, (_, i) => {
    const x = (2 * i / steps - 1) * range;
    const over = Math.abs(x) - 0.6;
    return over <= 0 ? x : Math.sign(x) * (0.6 + 0.32 * Math.tanh(over / 0.32));
  });
  headroom.connect(ceiling).connect(master).connect(context.destination);
  function channel() {
    const gain = context.createGain();
    gain.gain.value = 0;
    gain.connect(headroom);
    return gain;
  }
  return { context, master, effects: channel(), environment: channel(), music: channel(), buffers };
}

function quiet() {
  return muted || document.hidden || !audioPreferences().master;
}

/** Fade before suspension. The audio clock stops too, so no notes pile up
 *  while another tab is open. */
function mix() {
  if (!out) return;
  const { context, master, effects, environment, music } = out;
  const levels = audioPreferences();
  const now = context.currentTime;
  const silent = quiet();
  master.gain.setTargetAtTime(silent ? 0 : levels.master / 100, now, silent ? 0.008 : 0.025);
  effects.gain.setTargetAtTime(levels.effects / 100, now, 0.005);
  // Match the softer synthesized voices to the recorded tool sounds.
  music.gain.setTargetAtTime(levels.frequency === 'off' ? 0 : levels.music * 0.028, now, 0.04);
  environment.gain.setTargetAtTime(levels.environment * 0.02, now, 0.04);
  clearTimeout(suspendTimer);
  if (silent) {
    suspendTimer = window.setTimeout(() => {
      if (quiet()) void context.suspend().catch(() => {});
    }, 80);
  } else {
    void context.resume().catch(() => {});
  }
}

/** Some browsers need a second gesture, for example after a modifier key. */
function start() {
  if (quiet() || typeof AudioContext === 'undefined') return;
  if (!out) {
    try { out = mixer(); }
    catch { return; } // A browser can limit the number of open audio contexts.
    mix();
  } else if (out.context.state !== 'running') {
    void out.context.resume().catch(() => {});
  }
}
for (const event of ['pointerdown', 'keydown', 'pointerup', 'touchend']) {
  window.addEventListener(event, start, { capture: true, passive: true });
}
document.addEventListener('visibilitychange', mix);
onAudioChange(() => out ? mix() : start());

export function townAudio() {
  if (out && !quiet() && out.context.state === 'running') return out;
}

/** Any one of `files` but `last`, when there is a choice. */
function pick(files: string[], last?: string): string {
  const choice = files.length > 1 ? files.filter((file) => file !== last) : files;
  return choice[Math.floor(Math.random() * choice.length)];
}

/** Plays a sound. `x` is where it happens across the window, px, and puts
 *  it to that side. `rate` raises its pitch, or lowers it below 1. */
export function play(name: SoundName, { x, rate = 1, gain = 1 }: { x?: number; rate?: number; gain?: number } = {}) {
  if (!out || quiet() || !audioPreferences().effects) return;
  const sound: Sound = SOUNDS[name];
  const now = performance.now();
  const last = lastPlayed.get(name);
  if (last && now - last.at < sound.gap) return;
  if (playing[sound.bus] >= MOST_AT_ONCE[sound.bus]) return;
  const ready = sound.files.filter((file) => buffers.has(file));
  if (!ready.length) return;
  const file = pick(ready, last?.file);
  lastPlayed.set(name, { at: now, file });

  const { context, effects } = out;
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
  end.connect(effects);

  const pitch = rate * (1 + (Math.random() * 2 - 1) * PITCH_SPREAD);
  const start = context.currentTime;
  const main = sample(volume, buffers.get(file)!, sound.gain, start, pitch);
  for (const layer of sound.layers ?? []) {
    const buffer = buffers.get(pick(layer.files));
    if (buffer) sample(volume, buffer, layer.gain, start + (layer.delay ?? 0), pitch * (layer.rate ?? 1));
  }
  playing[sound.bus] += 1;
  main.onended = () => (playing[sound.bus] -= 1);
}

export function isMuted(): boolean {
  return muted;
}

export function setMuted(now: boolean) {
  muted = now;
  if (out) mix();
  else start();
  try {
    localStorage.setItem(MUTED_KEY, muted ? '1' : '0');
  } catch {
    // Not remembered: it is muted for this visit only.
  }
}
