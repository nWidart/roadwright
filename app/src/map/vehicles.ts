import { Buffer, BufferUsage } from 'pixi.js';
import { INK } from '../theme';
import { Faces, Solids, type Vertex } from './solids';

/** The origin is the front bumper. White panels take the vehicle's paint. */
export function vehicleBody(kind: number, length: number, width: number) {
  const faces = new Faces();
  function box(front: number, back: number, bottom: number, top: number, colour: number, inset = 0) {
    const w = width / 2 - inset;
    const footprint: Vertex[] = [
      [-front, w, bottom], [-front, -w, bottom], [-back, -w, bottom], [-back, w, bottom],
    ];
    faces.block(footprint, top - bottom, colour);
  }
  box(0.1, length - 0.1, 0, 0.38, INK, 0.08);
  const cab = kind === 2 ? 2.45 : kind === 1 ? 2.1 : length;
  if (kind === 3) {
    box(0, length, 0.38, 1.24, 0x10b6ae);
    box(0.06, length - 0.06, 1.24, 2.64, INK, 0.04);
    box(0, length, 2.64, 2.96, 0x10b6ae);
    box(1, length - 1, 2.96, 3.14, 0xfffdf5, 0.36);
  } else {
    box(0, cab, 0.38, 0.94, 0xffffff);
    const roof = kind === 2 ? 2.5 : kind === 1 ? 2 : 1.5;
    const front = kind === 0 ? 1.1 : 0.32;
    const back = kind === 0 ? cab - 0.8 : cab;
    box(front, back, 0.94, roof - 0.15, INK, 0.1);
    box(front + 0.34, back - 0.24, roof - 0.15, roof, 0xffffff, 0.14);
    if (kind === 1 || kind === 2) box(cab + 0.24, length, 0.42, roof + 0.52, 0xffffff);
  }
  return faces;
}

/** All vehicles of one kind on a deck share a mesh. Only their positions,
 *  headings and colours are sent to the GPU each frame. */
export class Fleet extends Solids {
  private data = new Float32Array(7 * 32);
  private buffer = new Buffer({ data: this.data, usage: BufferUsage.VERTEX | BufferUsage.COPY_DST });
  private count = 0;

  constructor(kind: number, length: number, width: number) {
    super(true);
    this.replace(vehicleBody(kind, length, width));
    const attribute = { buffer: this.buffer, stride: 28, instance: true };
    this.geometry!.addAttribute('aPose', { ...attribute, format: 'float32x4', offset: 0 });
    this.geometry!.addAttribute('aTint', { ...attribute, format: 'float32x3', offset: 16 });
  }

  vehicle(x: number, y: number, heading: number, tint: number) {
    const i = this.count++ * 7;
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
  }

  draw() {
    this.visible = this.count > 0;
    this.geometry!.instanceCount = this.count;
    if (this.count) this.buffer.update(this.count * 28);
    this.count = 0;
  }
}
