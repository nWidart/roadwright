import { BRIDGE, INK, mix } from '../theme';
import type { Faces } from './solids';
import { between, ledge, type Section } from './strips';

/** Distance from the edge of the road to the middle of the rail, in metres. */
export const RAIL_OFFSET = 1.32;

const STEEL = 0x425974;
const STONE = 0xeee4cd;

function bridgePaint(speed: number) {
  if (speed >= 120) return 0x426fa1;
  if (speed >= 90) return 0x477f83;
  if (speed >= 70) return 0xd95338;
  if (speed >= 50) return 0x367993;
  return 0xb54b39;
}

/** One open side of a crossing. Keep the road surface at the same height
 * as the traffic. All the steelwork stands on the ledge outside the kerb. */
export function bridgeSide(faces: Faces, path: Section[], side: number, width: number, speed: number) {
  const edge = width / 2;
  const rail = side * (edge + RAIL_OFFSET);
  const start = path[0].distance;
  const length = path[path.length - 1].distance - start;
  const paint = bridgePaint(speed);

  // Interpolate the same outside edge as the pavement, even on bends.
  function at(d: number, z = 0) {
    const distance = start + Math.min(length, Math.max(0, d));
    let i = 1;
    while (i < path.length - 1 && path[i].distance < distance) i++;
    return { ...between(path[i - 1], path[i], distance), z };
  }
  function beam(line: Section[], breadth: number, height: number, colour: number) {
    ledge(faces, line, rail - breadth / 2, rail + breadth / 2, 0, height, colour);
  }
  function rib(line: Section[], breadth: number, height: number) {
    beam(line, breadth, height, paint);
    const cap = line.map(p => ({ ...p, z: p.z + height }));
    beam(cap, breadth + 0.13, 0.12, mix(paint, STONE, 0.32));
  }
  function post(d: number, size: number, bottom: number, top: number, colour: number) {
    beam([at(d - size / 2, bottom), at(d + size / 2, bottom)], size, top - bottom, colour);
  }

  ledge(faces, path, side * edge, side * (edge + 1.85), 0, 0.22, BRIDGE, 'slabs');
  ledge(faces, path, rail - 0.35, rail + 0.35, 0.22, 0.48, STEEL);
  ledge(faces, path, rail - 0.12, rail + 0.12, 0.99, 1.17, STEEL);
  const posts = Math.ceil(length / 3);
  for (let i = 1; i < posts; i++) post(length * i / posts, 0.17, 0.45, 1, STEEL);
  const count = Math.max(1, Math.ceil(length / (speed >= 120 ? 100 : 65)));
  const span = length / count;
  for (let i = 0; i <= count; i++) {
    const d = i * span;
    post(d, 1.65, 0.22, 1.45, STONE);
    post(d, 1.8, 1.45, 1.68, STEEL);
  }
  if (span < 12 || width < 5) return;
  for (let i = 0; i < count; i++) {
    const from = i * span + 0.65;
    const run = span - 1.3;
    const x = (t: number) => from + t * run;
    if (speed >= 120) {
      // A fan of stays on either side of a blue and white pylon.
      const peak = Math.min(24, 2.8 + run * 0.33);
      post(x(0.5), 1.48, 0.22, 2.1, STEEL);
      post(x(0.5), 1.06, 2.1, peak, STONE);
      post(x(0.5), 1.12, peak * 0.72, peak + 0.4, paint);
      post(x(0.5), 1.22, peak + 0.4, peak + 0.68, STONE);
      const pairs = Math.max(2, Math.round(run / 10));
      for (let j = 1; j <= pairs; j++) {
        const t = j / pairs;
        for (const dir of [-1, 1]) {
          beam([at(x(0.5), peak * (0.63 + 0.35 * t)), at(x(0.5 + dir * 0.48 * t), 0.55)],
            0.16, 0.23, 0xfff6dc);
        }
      }
    } else if (speed >= 70) {
      // A steel truss with a level top chord and sloping ends.
      const high = Math.min(7.5, 1.35 + run * 0.145);
      const panels = Math.max(4, 2 * Math.round(run / 11));
      const top: Section[] = [];
      let previous: Section | undefined;
      for (let j = 0; j <= panels; j++) {
        const d = x(j / panels);
        const corner = at(d, j % 2 ? high : 0.8);
        if (previous) beam([previous, corner], 0.36, 0.46, paint);
        previous = corner;
        if (j % 2) {
          top.push(corner);
          post(d, 0.21, 1.1, high, STEEL);
          post(d, 0.53, high - 0.13, high + 0.36, paint);
        } else if (j > 0 && j < panels) {
          post(d, 0.61, 0.42, 1.36, paint);
        }
      }
      rib(top, 0.55, 0.44);
    } else {
      // Tied arches. Vertical hangers meet the underside of each rib.
      const rise = Math.min(10, run * (speed >= 50 ? 0.2 : 0.145));
      const panels = 2 * Math.max(3, Math.round(run / 7));
      const arch: Section[] = [];
      for (let j = 0; j <= panels; j++) {
        const t = j / panels, d = x(t), z = 1.1 + rise * 4 * t * (1 - t);
        arch.push(at(d, z));
        if (j > 0 && j < panels) post(d, 0.17, 1, z + 0.1, STEEL);
      }
      rib(arch, 0.49, 0.52);
    }
  }
}
