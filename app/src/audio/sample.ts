/** Play a recording once at the given time on the audio clock. */
export function sample(output: AudioNode, buffer: AudioBuffer, gain: number, when: number, rate: number) {
  const source = output.context.createBufferSource();
  source.buffer = buffer;
  source.playbackRate.value = rate;
  const level = output.context.createGain();
  level.gain.value = gain;
  source.connect(level).connect(output);
  source.start(when);
  return source;
}
