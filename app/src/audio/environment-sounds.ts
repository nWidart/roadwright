// The highest call is under 5 kHz. Web Audio resamples these small buffers
// to the device rate when it plays them.
const RATE = 12000;
const TAU = Math.PI * 2;
export const between = (low: number, high: number) => low + Math.random() * (high - low);

type Band = [low: number, high: number, rms: number];

/** Mix independent bands of noise. Two passes soften the edges of each band.
 * Start the filters in the tail so the noise can wrap without a click. */
function rustle(samples: Float32Array, bands: Band[]) {
  const noise = new Float32Array(samples.length);
  for (const [low, high, rms] of bands) {
    for (let i = 0; i < noise.length; i++) noise[i] = Math.random() * 2 - 1;
    const slow = 1 - Math.exp(-TAU * low / RATE);
    const fast = 1 - Math.exp(-TAU * high / RATE);
    for (let pass = 0; pass < 2; pass++) {
      let bass = 0, mid = 0;
      for (let i = -256; i < noise.length; i++) {
        const sample = noise[i < 0 ? noise.length + i : i];
        bass += slow * (sample - bass);
        mid += fast * (sample - bass - mid);
        if (i >= 0) noise[i] = mid;
      }
    }
    let energy = 0;
    for (let i = 0; i < noise.length; i++) energy += noise[i] * noise[i];
    const scale = rms / Math.sqrt(energy / noise.length);
    for (let i = 0; i < noise.length; i++) samples[i] += noise[i] * scale;
  }
}

export function texture(context: AudioContext, seconds: number, bands: Band[]) {
  const sound = context.createBuffer(2, Math.round(RATE * seconds), RATE);
  rustle(sound.getChannelData(0), bands);
  rustle(sound.getChannelData(1), bands);
  return sound;
}

/** Tyres, air and a soft engine note. Distance shapes loudness, stereo
 * position and the slight drop in pitch as the car passes. */
export function passingCar(context: AudioContext) {
  const length = Math.round(RATE * between(3.6, 5.2));
  const sound = context.createBuffer(2, length, RATE);
  const left = sound.getChannelData(0);
  const right = sound.getChannelData(1);
  rustle(left, [[100, 310, 0.012], [390, 1320, 0.009], [1300, 3600, 0.004]]);
  const pitch = between(96, 136);
  const speed = between(2.7, 4.1) * (Math.random() < 0.5 ? -1 : 1);
  const width = between(0.56, 0.77);
  for (let i = 0; i < length; i++) {
    const x = (i - length / 2) * speed / RATE;
    const distance = Math.sqrt(1 + x * x);
    const phase = TAU * (pitch * i / RATE - 4 * distance);
    const engine = 0.005 * Math.sin(phase) + 0.002 * Math.sin(2 * phase);
    const fade = Math.min(1, i * 2 / RATE, (length - 1 - i) * 2 / RATE);
    const sample = (left[i] + engine) * fade / distance;
    const pan = width * x / distance;
    left[i] = sample * Math.sqrt((1 - pan) / 2);
    right[i] = sample * Math.sqrt((1 + pan) / 2);
  }
  return sound;
}

/** A few rising and falling notes, or a quieter, pulsed trill after dusk. */
export function wildlife(context: AudioContext, night: boolean) {
  const sound = context.createBuffer(2, RATE, RATE);
  const left = sound.getChannelData(0);
  const right = sound.getChannelData(1);
  const angle = between(0.32, 1.25);
  const pitch = night ? between(3650, 4250) : between(1900, 2150);
  const volume = night ? 0.0025 : 0.0058;
  const count = night ? 8 : Math.floor(between(2, 4));
  let start = 0;
  for (let note = 0; note < count; note++) {
    const length = Math.round(RATE * (night ? 0.034 : between(0.1, 0.2)));
    const sweep = night ? 65 : between(390, 600);
    let phase = 0;
    for (let i = 0; i < length; i++) {
      const t = i / length;
      const arc = Math.sin(Math.PI * t);
      phase += TAU * (pitch + sweep * (note % 2 ? 1 - t : t) + 110 * arc) / RATE;
      const sample = volume * arc * arc * Math.sin(phase);
      left[start + i] = sample * Math.cos(angle);
      right[start + i] = sample * Math.sin(angle);
    }
    const gap = night ? 0.025 : between(0.04, 0.16);
    start += length + Math.round(RATE * (night && note === 3 ? 0.25 : gap));
  }
  return sound;
}
