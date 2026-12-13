import { Buffer, BufferUsage } from 'pixi.js';
import { INK } from '../theme';
import { Faces, Solids, type Vertex } from './solids';

/** A parked car uses the same body as a moving one, scaled to its bay.
 *  Coordinates run from the centre to each end and side of the car. */
export function passenger(faces: Faces, point: (x: number, y: number, z: number) => Vertex, paint: number) {
  const rect = (front: number, back: number, w: number, z: number) =>
    [point(front, w, z), point(front, -w, z), point(back, -w, z), point(back, w, z)];
  faces.block(rect(0.94, -0.94, 0.83, 0.1), 0.28, INK);
  faces.block(rect(0.995, -0.995, 0.97, 0.36), 0.55, paint);
  const roof = rect(0.25, -0.51, 0.78, 1.43);
  faces.sides(rect(0.56, -0.72, 0.92, 0.91), roof, 0x426585);
  faces.block(roof, 0.09, paint);
  for (const side of [-1, 1]) {
    const pane = (x: number, y: number, z: number) => point(x, side * y, z);
    for (const x of [-0.64, 0.64]) {
      const tyre = Array.from({ length: 8 }, (_, i) =>
        pane(x + 0.145 * Math.cos(i * Math.PI / 4), 1, 0.31 + 0.31 * Math.sin(i * Math.PI / 4)));
      faces.face(INK, tyre);
    }
    faces.face(paint, [pane(-0.15, 0.93, 0.91), pane(-0.09, 0.93, 0.91),
      pane(-0.09, 0.79, 1.43), pane(-0.15, 0.79, 1.43)]);
    for (const end of [-1, 1]) {
      const light = (y: number, z: number) => pane(end, y, z);
      faces.face(end > 0 ? 0xffe6a1 : 0xe94c39, [light(0.57, 0.67), light(0.94, 0.67),
        light(0.94, 0.92), light(0.57, 0.92)]);
    }
  }
}

/** The origin is the front bumper. White panels take the vehicle's paint. */
export function vehicleBody(kind: number, length: number, width: number) {
  const faces = new Faces();
  if (kind === 0) {
    passenger(faces, (x, y, z) => [(x - 1) * length / 2, y * width / 2, z], 0xffffff);
    return faces;
  }
  function box(front: number, back: number, bottom: number, top: number, colour: number, inset = 0) {
    const w = width / 2 - inset;
    const footprint: Vertex[] = [
      [-front, w, bottom], [-front, -w, bottom], [-back, -w, bottom], [-back, w, bottom],
    ];
    faces.block(footprint, top - bottom, colour);
  }
  box(0.1, length - 0.1, 0, 0.38, INK, 0.08);
  if (kind === 3) {
    box(0, length, 0.38, 1.24, 0x10b6ae);
    box(0.06, length - 0.06, 1.24, 2.64, INK, 0.04);
    box(0, length, 2.64, 2.96, 0x10b6ae);
    box(1, length - 1, 2.96, 3.14, 0xfffdf5, 0.36);
  } else {
    const cab = kind === 2 ? 2.45 : 2.1;
    box(0, cab, 0.38, 0.94, 0xffffff);
    const roof = kind === 2 ? 2.5 : 2;
    box(0.32, cab, 0.94, roof - 0.15, INK, 0.1);
    box(0.66, cab - 0.24, roof - 0.15, roof, 0xffffff, 0.14);
    box(cab + 0.24, length, 0.42, roof + 0.52, 0xffffff);
  }
  return faces;
}

/** All vehicles of one kind on a deck share a mesh. Only their positions,
 *  headings and colours are sent to the GPU each frame. */
export class Fleet extends Solids {
  private data = new Float32Array(9 * 32);
  private buffer = new Buffer({ data: this.data, usage: BufferUsage.VERTEX | BufferUsage.COPY_DST });
  private count = 0;

  constructor(kind: number, length: number, width: number) {
    super('vehicle');
    this.replace(vehicleBody(kind, length, width));
    const attribute = { buffer: this.buffer, stride: 36, instance: true };
    this.geometry!.addAttribute('aPose', { ...attribute, format: 'float32x4', offset: 0 });
    this.geometry!.addAttribute('aRoad', { ...attribute, format: 'float32x2', offset: 28 });
    this.geometry!.addAttribute('aTint', { ...attribute, format: 'float32x3', offset: 16 });
  }

  vehicle(x: number, y: number, heading: number, tint: number, height: number, grade: number) {
    const i = this.count++ * 9;
    if (i === this.data.length) {
      const larger = new Float32Array(this.data.length * 2);
      larger.set(this.data);
      this.buffer.data = this.data = larger;
    }
    this.data[i] = x;
    this.data[i + 1] = y;
    this.data[i + 2] = Math.cos(heading);
    this.data[i + 3] = Math.sin(heading);
    this.data[i + 4] = (tint >> 16) / 255;
    this.data[i + 5] = ((tint >> 8) & 255) / 255;
    this.data[i + 6] = (tint & 255) / 255;
    this.data[i + 7] = height;
    this.data[i + 8] = grade;
  }

  draw() {
    this.visible = this.count > 0;
    this.geometry!.instanceCount = this.count;
    if (this.count) this.buffer.update(this.count * 36);
    this.count = 0;
  }
}
