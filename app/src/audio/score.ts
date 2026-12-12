import { compositions, arrange, type Note } from './score-pieces.ts';
import { keyboard, room } from './score-sound.ts';

export const pieces: readonly { name: string; seconds: number }[] =
  compositions.map(({ name, seconds }) => ({ name, seconds }));

/** The player owns the clock, volume and transitions between pieces. */
export function createScore(context: AudioContext, output: AudioNode) {
  const sample = keyboard(context);
  const voices = new Set<AudioBufferSourceNode>();
  let impulse: AudioBuffer | undefined;
  let wet: ConvolverNode | undefined;
  let dry: GainNode | undefined;
  let notes: Note[] = [];
  const sounds: { buffer: AudioBuffer; playbackRate: number }[] = [];
  let preparation: Generator<void> | undefined;
  let next = 0;
  let origin = 0;

  // Use the quiet lead-in to make the samples one overtone at a time.
  // Cache only finished buffers so an interrupted start is safe to retry.
  function* prepare(reverb: ConvolverNode) {
    impulse ??= yield* room(context);
    reverb.buffer = impulse;
    for (const note of notes) {
      sounds.push(yield* sample(note.instrument, note.midi));
    }
  }

  function stop() {
    for (const voice of voices) voice.stop();
    voices.clear();
    // Discard the old room's tail even on an immediate restart.
    wet?.disconnect();
    dry?.disconnect();
    wet = undefined;
    dry = undefined;
    notes = [];
    sounds.length = 0;
    preparation = undefined;
    next = 0;
  }

  function tick() {
    if (!dry || !preparation) return;
    if (sounds.length < notes.length) preparation.next();
    const now = context.currentTime;
    while (next < notes.length && origin + notes[next].at <= now + 0.24) {
      const index = next++;
      const note = notes[index];
      const at = origin + note.at;
      // Don't pile up a missed phrase after a long frame.
      if (at < now - 0.08) continue;
      // A slow frame can leave a note due before its sample is ready.
      while (sounds.length <= index) preparation.next();
      const sound = sounds[index];
      const voice = context.createBufferSource();
      voice.buffer = sound.buffer;
      voice.playbackRate.value = sound.playbackRate;
      const envelope = context.createGain();
      const position = context.createStereoPanner();
      const start = Math.max(now, at);
      const release = start + note.duration;
      const pad = note.instrument === 'pad';
      envelope.gain.value = note.level;
      envelope.gain.setTargetAtTime(0, release, 1 / (pad ? 1.85 : 4.3));
      position.pan.value = note.pan;
      voice.connect(envelope).connect(position).connect(dry);
      voices.add(voice);
      voice.onended = () => voices.delete(voice);
      voice.start(start);
      voice.stop(release + (pad ? 3.6 : 1.8));
    }
  }

  function start(index: number, people: number) {
    stop();
    origin = context.currentTime;
    const piece = compositions[index];
    notes = arrange(piece, people);
    dry = context.createGain();
    dry.gain.value = 0.053 * piece.gain;
    dry.connect(output);
    wet = context.createConvolver();
    wet.normalize = false;
    preparation = prepare(wet);
    dry.connect(wet).connect(output);
    tick();
  }

  return { start, tick, stop };
}
