// Sounds for what the player does and for what the town does by itself.
// See public/sounds/CREDITS.txt for the sources.

import { sample } from './audio/sample';
import { audioPreferences, onAudioChange } from './audio/preferences';
import { SOUNDS, MOST_AT_ONCE, type Bus, type Sound, type SoundName } from './audio/effects';
export type { SoundName } from './audio/effects';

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
