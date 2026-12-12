import type { Model } from '../map/buildings';
import type { Bounds } from '../map/camera';
import { sample } from './sample.ts';

const detail = ['door', 'steps', undefined, 'mill'] as const;
type Detail = { sound: 'door' | 'steps' | 'mill'; pan: number };

/** A single nearby building gets a voice, however busy the district. */
export function streetDetail(buildings: Float32Array, models: Model[], view: Bounds, closed: Set<number>) {
  const centreX = (view.left + view.right) / 2;
  const centreY = (view.top + view.bottom) / 2;
  let nearest = 100;
  let heard: Detail | undefined;
  for (let i = 0; i < buildings.length; i += 6) {
    const x = buildings[i];
    const y = buildings[i + 1];
    if (x < view.left || x > view.right || y < view.top || y > view.bottom || closed.has(i / 6)) continue;
    const sound = detail[models[buildings[i + 3]].kind];
    const distance = Math.hypot(x - centreX, y - centreY);
    if (!sound || distance >= nearest) continue;
    nearest = distance;
    heard = { sound, pan: (x - centreX) / (view.right - view.left) };
  }
  return heard;
}

/** Reuse the game's short recordings, muffled as if heard from a distance. */
export function playStreet({ sound, pan }: Detail, output: GainNode, buffers: ReadonlyMap<string, AudioBuffer>) {
  const context = output.context;
  const filter = context.createBiquadFilter();
  filter.frequency.value = sound === 'mill' ? 350 : 1150;
  const side = context.createStereoPanner();
  side.pan.value = pan;
  filter.connect(side).connect(output);
  const pitch = 0.9 + Math.random() * 0.2;
  function play(name: string, rate: number, gain: number, delay = 0) {
    const buffer = buffers.get(name);
    if (buffer) sample(filter, buffer, gain, context.currentTime + delay, rate * pitch);
  }
  if (sound === 'door') {
    play('thump', 0.73, 0.036);
    play('latch', 0.76, 0.026, 0.04);
  } else if (sound === 'steps') {
    const first = Math.floor(Math.random() * 3);
    const stride = 0.38 + Math.random() * 0.15;
    for (let i = 0; i < 4; i++) {
      play('footstep_concrete_00' + ((first + i) % 3), 0.83 + Math.random() * 0.15, 0.028 - i * 0.004, stride * i);
    }
  } else {
    play('impactMining_00' + Math.floor(Math.random() * 3), 0.38, 0.035);
    play('thump', 0.33, 0.024, 0.27);
  }
}
