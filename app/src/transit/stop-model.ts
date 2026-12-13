import { ring } from '../map/architecture';
import { Faces, type Vertex } from '../map/solids';
import { INK } from '../theme';
import type { Stop } from './map';

export interface Kerb {
  kerb: Stop;
  along: Stop;
}

export const seats = [-7, 17, -20, 6, 33, -34];
export const coats = [0xf46557, 0x4e83db, 0xf6c84c, 0x9062bb, 0x2aae88, 0xe58941];
export const canopy = 3.05;

// Metres along the kerb and back from the road. Keep the whole stop
// inside the 2.5 m pavement even when a driveway puts it on the far side.
function frame(faces: Faces, { kerb: [x, y], along: [u, v] }: Kerb) {
  const point = (a: number, b: number, z: number): Vertex => [x + a * u + b * v, y + a * v - b * u, z];
  function box(a: number, b: number, z: number, width: number, depth: number, height: number, colour: number) {
    const w = width / 2, d = depth / 2;
    faces.block([point(a - w, b - d, z), point(a - w, b + d, z),
      point(a + w, b + d, z), point(a + w, b - d, z)], height, colour);
  }
  return { point, box };
}

export function stopModel(faces: Faces, site: Kerb) {
  const { box, point } = frame(faces, site);
  const teal = 0x18858f, glass = 0x91dadc, timber = 0xf4a358;
  box(0, 1.25, 0, 8.6, 2.5, 0.26, 0xe5dfcf);
  for (let i = -7; i <= 7; i++) box(i * 0.54, 0.17, 0.26, 0.5, 0.22, 0.02, 0xffc857);

  // Open front, low glass windbreaks and a slatted bench.
  for (const x of [-3.88, 3.88]) {
    for (const y of [0.98, 2.28]) box(x, y, 0.26, 0.13, 0.13, 2.62, INK);
    box(x, 1.63, 0.41, 0.07, 1.2, 1.02, glass);
    box(x, 1.63, 1.43, 0.1, 1.25, 0.08, teal);
  }
  for (const x of [-2.55, 0, 2.55]) box(x, 1.7, 0.26, 0.15, 0.59, 0.51, INK);
  for (const y of [1.46, 1.71, 1.96]) box(0, y, 0.77, 5.85, 0.22, 0.1, timber);
  for (const h of [1.02, 1.28]) box(0, 2.04, h, 5.85, 0.1, 0.21, timber);
  for (const x of [-2.86, 0, 2.86]) {
    box(x, 2.13, 0.72, 0.09, 0.09, 0.68, INK);
    box(x, 1.79, 1.07, 0.09, 0.67, 0.08, INK);
  }

  // A shallow roof leaves the waiting passengers visible from above.
  box(0, 1.96, canopy - 0.24, 8.36, 1.03, 0.2, teal);
  for (const x of [-2.7, 0, 2.7]) {
    box(x, 1.99, canopy - 0.04, 2.55, 0.68, 0.04, glass);
    faces.face(0xe5ffff, [point(x-1, 1.66, canopy+0.01), point(x-0.7, 2.32, canopy+0.01),
      point(x-0.39, 2.32, canopy+0.01), point(x-0.69, 1.66, canopy+0.01)]);
  }
  for (const x of [-3.88, 3.88]) box(x, 1.55, 2.73, 0.14, 1.33, 0.12, INK);
  // Double-sided stop flag, with a white bus on blue.
  box(3.75, 0.5, 0.26, 0.12, 0.12, 2.09, INK);
  box(3.75, 0.5, 2.24, 1.02, 0.14, 1.08, 0x2466bb);
  box(3.75, 0.5, 2.49, 0.65, 0.16, 0.58, 0xfffdf5);
  box(3.75, 0.5, 2.74, 0.5, 0.18, 0.23, INK);
  for (const x of [3.53, 3.97]) box(x, 0.5, 2.39, 0.13, 0.17, 0.11, INK);
}

export function waitingPeople(faces: Faces, site: Kerb, count: number) {
  const { box, point } = frame(faces, site);
  for (let i = 0; i < Math.min(seats.length, count); i++) {
    const x = seats[i] / 10;
    const seated = i < 4, y = seated ? 1.45 : 0.89, waist = seated ? 0.88 : 1.08;
    for (const dx of [-0.14, 0.14]) {
      const leg = x + dx, knee = seated ? 1.04 : y;
      box(leg, knee, 0.26, 0.19, 0.21, waist - 0.26, INK);
      if (seated) box(leg, 1.26, waist, 0.2, 0.62, 0.15, INK);
    }
    box(x, y, waist, 0.48, 0.41, 0.57, coats[i]);
    for (const dx of [-0.31, 0.31]) {
      box(x + dx, y, waist + 0.11, 0.14, 0.25, 0.4, coats[i]);
      box(x + dx, y - 0.09, waist, 0.13, 0.18, 0.14, 0xffc48f);
    }
    const [a, b] = point(x, y - 0.04, 0);
    faces.block(ring(a, b, 0.21, waist + 0.57), 0.29, i % 3 === 1 ? 0xb57555 : 0xffc48f);
    faces.block(ring(a, b, 0.23, waist + 0.86), 0.12, [0x633f32, INK, 0xc36a31][i % 3]);
  }
}
