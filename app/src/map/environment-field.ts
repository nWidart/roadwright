export const AIR_CAP = 0.45, NOISE_CAP = 0.35;

/** Sample at texel centres in map metres. A point source is a zero-length street. */
export function spread(values: Float32Array, size: number, x: number, y: number, strength: number,
  radius: number, cap: number, dx = 0, dy = 0, street = false) {
  if (strength <= 0 || radius <= 0) return;
  const length2 = dx * dx + dy * dy;
  const left = Math.max(0, Math.ceil(x + Math.min(dx, 0) - radius));
  const right = Math.min(size - 1, Math.floor(x + Math.max(dx, 0) + radius));
  const top = Math.max(0, Math.ceil(y + Math.min(dy, 0) - radius));
  const bottom = Math.min(size - 1, Math.floor(y + Math.max(dy, 0) + radius));
  for (let row = top; row <= bottom; row++) {
    for (let col = left; col <= right; col++) {
      const u = col - x, v = row - y;
      const t = length2 ? Math.min(1, Math.max(0, (u * dx + v * dy) / length2)) : 0;
      const d2 = (u - t * dx) ** 2 + (v - t * dy) ** 2;
      if (d2 >= radius * radius) continue;
      const fade = Math.max(0, (Math.sqrt(d2) / radius - 0.25) / 0.75);
      const value = strength * (1 - fade * fade * (3 - 2 * fade));
      const i = row * size + col;
      // Use the nearest part of the street, even where a bend has many vertices.
      values[i] = Math.min(cap, street ? Math.max(values[i], value) : values[i] + value);
    }
  }
}

export function field(air: Float32Array, noise: Float32Array, size: number,
  left: number, top: number, step: number, sources: Float32Array, roads: Float32Array,
  moving?: [number, number]) {
  air.fill(0);
  noise.fill(0);
  for (let i = 0; i < roads.length;) {
    const strength = roads[i], radius = roads[i + 1], end = i + 3 + roads[i + 2] * 2;
    for (let j = i + 3; j + 3 < end; j += 2) {
      spread(noise, size, (roads[j] - left) / step - 0.5, (roads[j + 1] - top) / step - 0.5,
        strength, radius / step, NOISE_CAP, (roads[j + 2] - roads[j]) / step, (roads[j + 3] - roads[j + 1]) / step, true);
    }
    i = end;
  }
  for (let i = 0; i < sources.length; i += 6) {
    if (moving && sources[i] === Math.fround(moving[0]) && sources[i + 1] === Math.fround(moving[1])) continue;
    const x = (sources[i] - left) / step - 0.5, y = (sources[i + 1] - top) / step - 0.5;
    spread(air, size, x, y, sources[i + 2], sources[i + 3] / step, AIR_CAP);
    spread(noise, size, x, y, sources[i + 4], sources[i + 5] / step, NOISE_CAP);
  }
}
