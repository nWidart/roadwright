// Bake the web instruments and town sounds for offline playback. No audio
// device or browser is needed, and the phone never has to synthesize notes.
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, unlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { SOUNDS } from '../app/src/audio/effects.ts';
import { compositions, arrange } from '../app/src/audio/score-pieces.ts';
import { keyboard } from '../app/src/audio/score-sound.ts';
import { passingCar, texture, wildlife } from '../app/src/audio/environment-sounds.ts';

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

// Only a Mac has afconvert. Use ffmpeg where it is missing, or when
// ROADWRIGHT_FFMPEG is 1 to try that path on a Mac.
function compress(name) {
  if (process.env.ROADWRIGHT_FFMPEG !== '1') {
    try {
      execFileSync('afconvert', ['-f', 'm4af', '-d', 'aac', '-b', '48000', 'score.wav', name], { cwd: dir });
      return;
    } catch (error) {
      if (error.code !== 'ENOENT') throw error;
    }
  }
  execFileSync('ffmpeg', ['-v', 'error', '-y', '-i', 'score.wav', '-c:a', 'aac', '-b:a', '48000', name], { cwd: dir });
}

const songs = compositions.map(piece => {
  const name = piece.name + '.m4a';
  wave('score.wav', render(piece), 2.8);
  compress(name);
  unlinkSync(join(dir, 'score.wav'));
  return name;
});
writeFileSync(join(dir, 'bank.json'), JSON.stringify({ songs, effects: SOUNDS }));
