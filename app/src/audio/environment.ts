import type { Bounds } from '../map/camera';
import { between, passingCar, texture, wildlife } from './environment-sounds.ts';

/** Distance from the camera to the nearest river bank or lake. Rivers are
 * open lines with a width, lakes are closed outlines. Skip hills and fields. */
function waterDistance(terrain: Float32Array, x: number, y: number) {
  let nearest = Infinity;
  for (let at = 0; at < terrain.length;) {
    const kind = terrain[at++];
    const radius = terrain[at++] / 2;
    const count = terrain[at++];
    const start = at;
    at += 2 * count;
    const lake = kind === 0;
    if (!lake && kind !== 2) continue;
    let inside = false;
    let prev = lake ? at - 2 : start;
    for (let i = lake ? start : start + 2; i < at; i += 2) {
      const ax = terrain[prev], ay = terrain[prev + 1];
      const dx = terrain[i] - ax, dy = terrain[i + 1] - ay;
      const length2 = dx * dx + dy * dy;
      const t = length2 ? Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / length2)) : 0;
      nearest = Math.min(nearest, Math.hypot(x - ax - t * dx, y - ay - t * dy) - radius);
      if (lake && (ay > y) !== (terrain[i + 1] > y) && x < ax + dx * (y - ay) / dy) {
        inside = !inside;
      }
      prev = i;
    }
    if (inside) return 0;
  }
  return Math.max(0, nearest);
}

export function createEnvironment(
  context: AudioContext, output: AudioNode, terrain: Float32Array,
  street?: (bounds: Bounds, now: number) => boolean, random = Math.random,
) {
  // The caller can give us a view of WASM memory that moves on the next step.
  const ground = terrain.slice();
  const sources = new Set<AudioBufferSourceNode>();
  let stopped = false;

  function play(buffer: AudioBuffer, gain: GainNode, loop = false) {
    const source = context.createBufferSource();
    source.buffer = buffer;
    source.loop = loop;
    source.connect(gain);
    sources.add(source);
    source.onended = () => {
      source.disconnect();
      sources.delete(source);
    };
    source.start();
    return source;
  }

  function layer(buffer: AudioBuffer) {
    const gain = context.createGain();
    gain.gain.value = 0;
    gain.connect(output);
    const source = play(buffer, gain, true);
    let nextChange = 0;
    let level = 1;
    function mix(now: number, volume: number) {
      if (now >= nextChange) {
        nextChange = now + between(2, 6);
        level = between(0.9, 1.1);
        source.playbackRate.setTargetAtTime(between(0.91, 1.09), now, 1.2);
      }
      gain.gain.setTargetAtTime(volume * level, now, 0.6);
    }
    return { gain, mix };
  }

  const wind = layer(texture(context, 4.7, [[125, 680, 0.00135]]));
  const water = layer(texture(context, 5.9, [
    [85, 200, 0.001], [225, 740, 0.0028], [1200, 3840, 0.0015],
  ]));
  const road = layer(texture(context, 6.7, [[85, 270, 0.0037], [410, 1160, 0.0013]]));
  let nextDetail = context.currentTime + between(8, 20);

  function update(
    frame: Float32Array, floats: number, bounds: Bounds, zoom: number,
    paused: boolean, hour: number, plots: readonly Bounds[] = [],
  ) {
    if (stopped) return;
    const { left, right, top, bottom } = bounds;
    let visible = 0, moving = 0;
    for (let i = 0; i < frame.length; i += floats) {
      const x = frame[i], y = frame[i + 1];
      if (x < left || x > right || y < top || y > bottom) continue;
      visible++;
      // Pace is a fraction of the speed limit. A queue contributes little.
      moving += Math.max(0, Math.min(1, frame[i + 5]));
    }

    const now = context.currentTime;
    const near = zoom / (zoom + 1);
    const x = (left + right) / 2;
    const y = (top + bottom) / 2;
    const distance = waterDistance(ground, x, y);
    const bank = Math.max(0, 1 - distance / 220);
    wind.mix(now, 0.85 + 0.15 * Math.sin(now * 0.43));
    water.mix(now, (0.55 + 0.55 * near) * bank);
    // Let the river through even on a busy bridge.
    const traffic = Math.sqrt(moving / (moving + 4));
    road.mix(now, paused ? 0 : (0.66 + 0.39 * near) * traffic * (1 - 0.17 * bank));

    // One gap for the whole town. Skip sounds that fall due while paused.
    if (now < nextDetail) return;
    nextDetail = now + between(40, 95);
    if (paused) return;
    if (zoom >= 2 && hour >= 7 && hour < 21 && random() < 0.4 && street?.(bounds, now)) return;
    if (zoom >= 1 && moving > 0.6) {
      play(passingCar(context), road.gain);
    } else if (visible <= 2 && zoom >= 0.4) {
      // Count buildings in a fixed area so zooming right in on an empty
      // city street does not bring out the crickets.
      let nearby = 0;
      for (const plot of plots) {
        if (plot.right < x - 100 || plot.left > x + 100 || plot.bottom < y - 100 || plot.top > y + 100) continue;
        if (++nearby >= 8) return;
      }
      play(wildlife(context, hour < 6 || hour >= 19), wind.gain);
    }
  }

  function stop() {
    stopped = true;
    for (const source of sources) {
      source.onended = null;
      source.stop();
      source.disconnect();
    }
    sources.clear();
    wind.gain.disconnect();
    water.gain.disconnect();
    road.gain.disconnect();
  }

  return { update, stop };
}
