import { Buffer, BufferUsage } from 'pixi.js';
import { INK } from '../theme';
import { Projection } from './projection';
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

/** Low-floor city bus. Keep the kerbside double doors on the right
 *  and all the trim inside the simulated vehicle's footprint. */
function cityBus(faces: Faces, length: number, width: number) {
  const w = width / 2, teal = 0x10b6ae, cream = 0xfffdf5, glass = 0x355572;
  function box(a: number, b: number, z: number, y: number, depth: number, height: number, paint: number) {
    const l = y - depth / 2, r = y + depth / 2;
    faces.block([[-a,r,z], [-a,l,z], [-b,l,z], [-b,r,z]], height, paint);
  }
  box(0.1, length - 0.1, 0.16, 0, width - 0.26, 0.28, INK);
  box(0.03, length - 0.03, 0.38, 0, width - 0.1, 0.84, teal);
  box(0.06, length - 0.06, 1.22, 0, width - 0.12, 1.47, INK);
  box(0.04, length - 0.04, 2.69, 0, width - 0.08, 0.27, teal);
  box(0.36, length - 0.36, 2.96, 0, width - 0.35, 0.1, cream);
  for (const centre of [2.35, length - 2.6]) {
    box(centre - 0.81, centre + 0.81, 3.06, 0, 1.37, 0.16, 0x9eb7c2);
    for (const d of [-0.48, -0.16, 0.16, 0.48]) {
      box(centre + d, centre + d + 0.15, 3.22, 0, 1.07, 0.025, 0x50687e);
    }
  }
  for (const side of [-1, 1]) {
    const panel = (a: number, b: number, bottom: number, top: number, paint: number, inset = 0.026) => {
      const y = side * (w - inset);
      faces.face(paint, [[-a,y,bottom], [-b,y,bottom], [-b,y,top], [-a,y,top]]);
    };
    panel(0.1, length - 0.1, 0.98, 1.19, cream);
    for (let i = 0; i < 7; i++) {
      const a = 0.14 + i * (length - 0.2) / 7;
      const b = a + (length - 0.2) / 7 - 0.1;
      if (side > 0 && (i === 0 || i === 3)) {
        panel(a, b, 0.39, 2.65, INK, 0.018);
        const middle = (a + b) / 2;
        for (const start of [a, middle]) panel(start + 0.06, start + (b - a) / 2 - 0.06, 0.61, 2.43, glass, 0.008);
      } else {
        panel(a, b, 1.34, 2.56, glass);
        panel(a, b, 2.34, 2.56, 0x63849b, 0.02);
      }
    }
    for (const axle of [2.12, length - 2.14]) {
      for (const [radius, paint, inset] of [[0.24, 0x96a6b0, 0], [0.45, INK, 0.012]]) {
        const wheel = Array.from({ length: 12 }, (_, i): Vertex => [
          -axle + radius * Math.cos(i * Math.PI / 6), side * (w - inset), 0.45 + radius * Math.sin(i * Math.PI / 6),
        ]);
        faces.face(paint, wheel);
      }
    }
    box(0, 0.04, 0.59, side * 0.83, 0.42, 0.2, 0xffe6a1);
    box(length - 0.05, length, 0.59, side * 0.92, 0.22, 0.42, 0xef5140);
  }
  box(0.01, 0.07, 1.08, 0, 2.14, 1.24, glass);
  box(length - 0.1, length - 0.04, 1.42, 0, 2, 0.96, glass);
  box(0.01, 0.07, 2.31, 0, 2.1, 0.38, INK);
  faces.face(0xffc857, [[0,-0.75,2.44], [0,0.55,2.44], [0,0.55,2.56], [0,-0.75,2.56]]);
}

/** The origin is the front bumper. White panels take the vehicle's paint. */
export function vehicleBody(kind: number, length: number, width: number) {
  const faces = new Faces();
  if (kind === 0) {
    passenger(faces, (x, y, z) => [(x - 1) * length / 2, y * width / 2, z], 0xffffff);
    return faces;
  }
  if (kind === 3) {
    cityBus(faces, length, width);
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
  const cab = kind === 2 ? 2.45 : 2.1;
  box(0, cab, 0.38, 0.94, 0xffffff);
  const roof = kind === 2 ? 2.5 : 2;
  box(0.32, cab, 0.94, roof - 0.15, INK, 0.1);
  box(0.66, cab - 0.24, roof - 0.15, roof, 0xffffff, 0.14);
  box(cab + 0.24, length, 0.42, roof + 0.52, 0xffffff);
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

  /** Trace the pointer against the same interpolated bus that was drawn.
   *  The simulation selects a vehicle by its centre on the road. */
  busAt([x, y]: [number, number], view: Projection, length: number) {
    if (!this.visible || !this.geometry) return;
    let best;
    for (let i = 0; i < this.geometry.instanceCount * 9; i += 9) {
      const px = this.data[i], py = this.data[i + 1], c = this.data[i + 2], s = this.data[i + 3];
      const z = this.data[i + 7], grade = this.data[i + 8];
      const [dx, dy] = view.ground(0, -z * view.rise);
      const u = x - px - dx, v = y - py - dy;
      if (Math.abs(u) > 24 || Math.abs(v) > 24) continue;
      const local = new Projection(view.angle + Math.atan2(s, c), view.elevation);
      const h = this.heightAt(0, this.end, u * c + v * s, v * c - u * s, local, grade);
      if (h > 0 && (!best || h + z > best.height)) {
        best = { x: px - c * length / 2, y: py - s * length / 2, height: h + z };
      }
    }
    return best;
  }

  draw() {
    this.visible = this.count > 0;
    this.geometry!.instanceCount = this.count;
    if (this.count) this.buffer.update(this.count * 36);
    this.count = 0;
  }
}
