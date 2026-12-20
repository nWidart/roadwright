import { Buffer, BufferUsage } from 'pixi.js';
import { Projection } from './projection';
import { Solids } from './solids';
import { vehicleBody } from './vehicle-body';

export { passenger, vehicleBody } from './vehicle-body';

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
