/** Elevation at which one metre looks equally long on all three axes. */
export const ISO = Math.asin(1 / Math.sqrt(3));
export const OVERHEAD = Math.PI / 2;

/** Rotate the town, then tilt it away from the viewer. Coordinates here
 *  are in metres, before the camera adds its zoom and screen position. */
export class Projection {
  readonly angle: number;
  readonly elevation: number;
  readonly sin: number;
  readonly cos: number;
  readonly squash: number;
  readonly rise: number;

  constructor(angle: number, elevation: number) {
    this.angle = angle;
    this.elevation = elevation;
    this.sin = Math.sin(angle);
    this.cos = Math.cos(angle);
    this.squash = Math.sin(elevation);
    this.rise = Math.cos(elevation);
  }

  get tilted() { return this.elevation !== OVERHEAD; }

  project(x: number, y: number): [number, number] {
    return [x * this.cos - y * this.sin, (x * this.sin + y * this.cos) * this.squash];
  }

  ground(x: number, y: number): [number, number] {
    y /= this.squash;
    return [x * this.cos + y * this.sin, y * this.cos - x * this.sin];
  }

  groundBounds(l: number, t: number, r: number, b: number) {
    const corners = [this.ground(l, t), this.ground(l, b), this.ground(r, t), this.ground(r, b)];
    const xs = corners.map(p => p[0]), ys = corners.map(p => p[1]);
    return { left: Math.min(...xs), top: Math.min(...ys), right: Math.max(...xs), bottom: Math.max(...ys) };
  }
}
