// The highest overtone we need is just above 6 kHz. Keep the notes small
// enough to share a whole keyboard, even on a phone.
const rate = 16000;
const tau = Math.PI * 2;
export type Instrument = 'keys' | 'wood' | 'pad';

/** A little filtered noise for the hammer, breath and room. */
function noise(low: number, high: number, sampleRate: number) {
  const a = 1 - Math.exp(-tau * low / sampleRate);
  const b = 1 - Math.exp(-tau * high / sampleRate);
  let slow = 0, fast = 0;
  return () => {
    const white = Math.random() * 2 - 1;
    fast += b * (white - fast);
    slow += a * (fast - slow);
    return fast - slow;
  };
}

// A damped sine. Advance by a fixed angle and decay each sample, so even
// the first note of a chord needs very few trig calls on the game thread.
function partial(data: Float32Array, hz: number, level: number, phase: number, decay: number) {
  const angle = tau * hz / rate;
  const r = Math.exp(-1 / (rate * decay));
  const a = 2 * r * Math.cos(angle);
  const b = r * r;
  let previous = level * Math.sin(phase - angle) / r;
  let sample = level * Math.sin(phase);
  const end = Math.min(data.length, Math.ceil(rate * decay * 9));
  for (let i = 0; i < end; i++) {
    data[i] += sample;
    const next = a * sample - b * previous;
    previous = sample;
    sample = next;
  }
}

function* strike(data: Float32Array, hz: number, wood: boolean) {
  const decay = (wood ? 0.72 : 1.65) * (220 / hz) ** 0.34;
  const weights = wood
    ? [1, 0.38, 0.16, 0.08, 0.04, 0.055]
    : [1, 0.41, 0.175, 0.057, 0.032, 0.019, 0.012, 0.007];
  for (const [i, weight] of weights.entries()) {
    const n = i + 1;
    const f = hz * n * (1 + 0.000059 * (n * n - 1));
    const d = decay / (1 + 0.49 * i);
    // Three strings just out of tune with each other.
    partial(data, f, weight / 1.57, 0, d);
    yield;
    partial(data, f * 1.00145, weight * 0.42 / 1.57, 0.29, d);
    yield;
    partial(data, f * 0.9989, weight * 0.17 / 1.57, 0.1, d);
    yield;
  }
  const hammer = noise(260, 1550, rate);
  for (let i = 0; i < rate * 0.25; i++) {
    const t = i / rate;
    data[i] *= 1 - Math.exp(-t / (wood ? 0.005 : 0.012));
    data[i] += 0.17 * hammer() * (1 - Math.exp(-300 * t)) * Math.exp(-49 * t);
  }
}

function* pad(data: Float32Array, hz: number) {
  const breath = noise(280, 1300, rate);
  const speed = 0.17 + Math.random() * 0.11;
  const sin = Math.sin;
  for (let i = 0; i < data.length; i++) {
    const t = i / rate;
    if (i % 8192 === 0) yield;
    const phase = tau * hz * t;
    const wave = sin(tau * speed * t);
    const tone = sin(phase + 0.23 * wave) + 0.25 * sin(2 * phase)
      + 0.115 * sin(3 * phase + 0.31 * wave) + 0.055 * sin(4.001 * phase);
    data[i] = (tone * (1 + 0.07 * wave) + 0.18 * breath())
      * 0.27 * (1 - Math.exp(-2.4 * t)) * (1 - Math.exp(-7 * t));
  }
}

/** Sample every six semitones. Nearby notes share a recording, with a
 *  slightly different touch and tuning on each play. */
export function keyboard(context: AudioContext) {
  const samples = new Map<string, AudioBuffer>();
  return function* (instrument: Instrument, midi: number) {
    const root = Math.round(midi / 6) * 6;
    const key = instrument + root;
    let buffer = samples.get(key);
    if (!buffer) {
      const hz = 440 * 2 ** ((root - 69) / 12);
      const seconds = instrument === 'pad' ? 12 : instrument === 'wood' ? 6 : 10;
      buffer = context.createBuffer(1, rate * seconds, rate);
      const data = buffer.getChannelData(0);
      if (instrument === 'pad') yield* pad(data, hz);
      else yield* strike(data, hz, instrument === 'wood');
      samples.set(key, buffer);
    }
    const playbackRate = 2 ** ((midi - root + (Math.random() - 0.5) * 0.042) / 12);
    return { buffer, playbackRate };
  };
}

/** Four close reflections, then a soft stereo tail. */
export function* room(context: AudioContext) {
  const sr = context.sampleRate;
  const impulse = context.createBuffer(2, 3 * sr, sr);
  for (let side = 0; side < 2; side++) {
    const channel = impulse.getChannelData(side);
    const reflection = noise(140, 3700, sr);
    let energy = 0;
    for (let i = Math.floor(0.03 * sr); i < channel.length; i++) {
      if (i % 8192 === 0) yield;
      const t = i / sr;
      channel[i] = reflection() * Math.exp(-1.86 * t) * (1 - Math.exp(-18 * t));
      energy += channel[i] ** 2;
    }
    const gain = 0.25 / Math.sqrt(energy);
    for (let i = 0; i < channel.length; i++) channel[i] *= gain;
    for (const delay of [0.031, 0.052, 0.086, 0.129]) {
      channel[Math.round((delay + (Math.random() - 0.5) * 0.012) * sr)] += 0.085;
    }
  }
  return impulse;
}
