// Bake the web instruments and town sounds for offline playback. No audio
// device or browser is needed, and the phone never has to synthesize notes.
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { SOUNDS } from '../app/src/audio/effects.ts';
import { compositions, arrange } from '../app/src/audio/score-pieces.ts';
import { keyboard } from '../app/src/audio/score-sound.ts';
import { playStreet } from '../app/src/audio/street.ts';
import { passingCar, texture, wildlife } from '../app/src/audio/environment-sounds.ts';

// The folder, and `takes` for the street sounds of iOS.
const dir = process.argv[2];
mkdirSync(dir, { recursive: true });
cpSync('app/public/sounds', dir, { recursive: true });

// These generators only use the channel arrays of a Web Audio buffer.
const context = {
  createBuffer(count, length, sampleRate) {
    const channels = Array.from({ length: count }, () => new Float32Array(length));
    return { length, sampleRate, getChannelData: i => channels[i] };
  },
};

function wave(name, buffer, gain = 1) {
  const { length, sampleRate } = buffer;
  const data = Buffer.alloc(44 + length * 4);
  data.write('RIFF');
  data.writeUInt32LE(data.length - 8, 4);
  data.write('WAVEfmt ', 8);
  data.writeUInt32LE(16, 16);
  data.writeUInt16LE(1, 20);
  data.writeUInt16LE(2, 22);
  data.writeUInt32LE(sampleRate, 24);
  data.writeUInt32LE(sampleRate * 4, 28);
  data.writeUInt16LE(4, 32);
  data.writeUInt16LE(16, 34);
  data.write('data', 36);
  data.writeUInt32LE(length * 4, 40);
  for (const side of [0, 1]) {
    const channel = buffer.getChannelData(side);
    for (let i = 0; i < length; i++) {
      data.writeInt16LE(Math.round(channel[i] * gain * 32767), 44 + 4 * i + 2 * side);
    }
  }
  writeFileSync(join(dir, name), data);
}

wave('wind.wav', texture(context, 4.7, [[125, 680, 0.00135]]), 2);
wave('river.wav', texture(context, 5.9, [[85, 200, 0.001], [225, 740, 0.0028], [1200, 3840, 0.0015]]), 2);
wave('traffic.wav', texture(context, 6.7, [[85, 270, 0.0037], [410, 1160, 0.0013]]), 2);
wave('car.wav', passingCar(context), 2);
wave('birds.wav', wildlife(context, false), 2);
wave('night.wav', wildlife(context, true), 2);

// Only a Mac has afconvert. Use ffmpeg where it is missing, or when
// ROADWRIGHT_FFMPEG is 1 to try that path on a Mac.
function convert(mac, other) {
  if (process.env.ROADWRIGHT_FFMPEG !== '1') {
    try {
      execFileSync('afconvert', mac, { cwd: dir });
      return;
    } catch (error) {
      if (error.code !== 'ENOENT') throw error;
    }
  }
  execFileSync('ffmpeg', ['-v', 'error', '-y', ...other], { cwd: dir });
}

// A recording in one channel at 44.1 kHz.
function recording(name) {
  const mp3 = name + '.mp3';
  convert(
    ['-f', 'WAVE', '-d', 'LEI16@44100', '-c', '1', mp3, 'decoded.wav'],
    ['-i', mp3, '-ac', '1', '-ar', '44100', '-c:a', 'pcm_s16le', 'decoded.wav']);
  const file = readFileSync(join(dir, 'decoded.wav'));
  unlinkSync(join(dir, 'decoded.wav'));
  // Find the samples behind the chunks that describe them.
  let at = 12;
  while (file.toString('latin1', at, at + 4) !== 'data') at += 8 + file.readUInt32LE(at + 4);
  const count = Math.min(file.readUInt32LE(at + 4), file.length - at - 8) >> 1;
  return Float32Array.from({ length: count }, (_, i) => file.readInt16LE(at + 8 + 2 * i) / 32768);
}

// The sounds of `app/src/audio/street.ts`, muffled as from a distance.
function street(name, cutoff, layers) {
  const rate = 44100;
  const parts = layers.map(([file, speed, gain, delay = 0]) =>
    ({ data: recording(file), speed, gain, start: Math.round(delay * rate) }));
  // A tenth of a second for the filter to fall silent.
  const ends = parts.map(({ data, speed, start }) => start + data.length / speed);
  const buffer = context.createBuffer(2, Math.ceil(Math.max(...ends) + rate / 10), rate);
  const mix = buffer.getChannelData(0);
  for (const { data, speed, gain, start } of parts) {
    for (let i = 0; ; i++) {
      const j = Math.floor(i * speed);
      if (j + 1 >= data.length) break;
      mix[start + i] += gain * (data[j] + (data[j + 1] - data[j]) * (i * speed - j));
    }
  }
  // The low pass of a BiquadFilterNode, whose Q of 1 is in decibels.
  const w = 2 * Math.PI * cutoff / rate;
  const alpha = Math.sin(w) / (2 * 10 ** (1 / 20));
  const cos = Math.cos(w);
  let x1 = 0, x2 = 0, y1 = 0, y2 = 0;
  for (let i = 0; i < mix.length; i++) {
    const x = mix[i];
    const y = ((1 - cos) * (x / 2 + x1 + x2 / 2) + 2 * cos * y1 - (1 - alpha) * y2) / (1 + alpha);
    x2 = x1; x1 = x; y2 = y1; y1 = y;
    mix[i] = y;
  }
  buffer.getChannelData(1).set(mix);
  wave(name + '.wav', buffer, 2);
}
if (process.argv[3] === 'takes') {
  // Three of each for iOS, as the web plays them with its own chances. The
  // phone picks one and changes nothing but the side.
  for (const sound of ['door', 'steps', 'mill']) {
    for (const take of [1, 2, 3]) {
      const layers = [];
      const node = { connect: next => next };
      const filter = { ...node, frequency: {} };
      filter.context = {
        currentTime: 0,
        createBiquadFilter: () => filter,
        createStereoPanner: () => ({ ...node, pan: {} }),
        createGain: () => ({ ...node, gain: {} }),
        createBufferSource: () => ({
          playbackRate: {},
          connect(level) { this.level = level.gain; return level; },
          start(when) { layers.push([this.buffer, this.playbackRate.value, this.level.value, when]); },
        }),
      };
      playStreet({ sound, pan: 0 }, filter, { get: name => name });
      street(sound + take, filter.frequency.value, layers);
    }
  }
} else {
  // One of each. The phone moves it to its side and changes its pitch a little.
  street('door', 1150, [['thump', 0.73, 0.036], ['latch', 0.76, 0.026, 0.04]]);
  street('steps', 1150, [0, 1, 2, 3].map(i =>
    ['footstep_concrete_00' + i % 3, [0.88, 0.95, 0.85, 0.92][i], 0.028 - i * 0.004, 0.45 * i]));
  street('mill', 350, [['impactMining_001', 0.38, 0.035], ['thump', 0.33, 0.024, 0.27]]);
}

const sample = keyboard(context);
const rate = 16000;
function render(piece) {
  const track = context.createBuffer(2, piece.seconds * rate, rate);
  for (const note of arrange(piece, 500)) {
    const generator = sample(note.instrument, note.midi);
    let step = generator.next();
    while (!step.done) step = generator.next();
    const { buffer, playbackRate } = step.value;
    const source = buffer.getChannelData(0);
    const start = Math.round(note.at * rate);
    const decay = note.instrument === 'pad' ? 1.85 : 4.3;
    const level = 0.053 * piece.gain * note.level;
    const left = track.getChannelData(0), right = track.getChannelData(1);
    const angle = (1 + note.pan) * Math.PI / 4;
    const l = Math.cos(angle), r = Math.sin(angle);
    for (let i = 0; start + i < track.length; i++) {
      const t = i * playbackRate;
      const j = Math.floor(t);
      if (j + 1 >= source.length) break;
      const value = source[j] + (source[j + 1] - source[j]) * (t - j);
      const volume = level * Math.exp(-Math.max(0, i / rate - note.duration) * decay);
      left[start + i] += l * value * volume;
      right[start + i] += r * value * volume;
    }
  }
  return track;
}

function compress(name) {
  convert(
    ['-f', 'm4af', '-d', 'aac', '-b', '48000', 'score.wav', name],
    ['-i', 'score.wav', '-c:a', 'aac', '-b:a', '48000', name]);
}

const songs = compositions.map(piece => {
  const name = piece.name + '.m4a';
  wave('score.wav', render(piece), 2.8);
  compress(name);
  unlinkSync(join(dir, 'score.wav'));
  return name;
});

// News from the town, as the web plays it: the bell of a home that went up,
// higher, for a letter, and the chime of a milestone, softer, for a thank-you.
const effects = {
  ...SOUNDS,
  letter: { ...SOUNDS.grow, rate: 1.5, gain: SOUNDS.grow.gain * 1.5 },
  thanks: { ...SOUNDS.unlock, gain: SOUNDS.unlock.gain * 0.6 },
};
writeFileSync(join(dir, 'bank.json'), JSON.stringify({ songs, effects }));
