type Point = [number, number];

/** The first two clicks set the baseline. The third tries to build the grid. */
export class Grid {
  origin: Point | null = null;
  axis: Point | null = null;

  /** The same 15 degree steps for the preview and the second click. */
  endpoint(x: number, y: number, assist: boolean): Point {
    if (!this.origin || !assist) return [x, y];
    const [ox, oy] = this.origin;
    const dx = x - ox;
    const dy = y - oy;
    const dist = Math.hypot(dx, dy);
    if (dist < 1) return [x, y];
    const step = Math.PI / 12;
    const angle = Math.round(Math.atan2(dy, dx) / step) * step;
    return [ox + Math.cos(angle) * dist, oy + Math.sin(angle) * dist];
  }

  /** Whether the click set a new end of the baseline. */
  start(x: number, y: number, assist: boolean) {
    if (!this.origin) {
      this.origin = [x, y];
      return true;
    }
    const point = this.endpoint(x, y, assist);
    if (this.axis || Math.hypot(point[0] - this.origin[0], point[1] - this.origin[1]) < 12) return false;
    this.axis = point;
    return true;
  }

  back() {
    if (this.axis) this.axis = null;
    else if (this.origin) this.origin = null;
    else return false;
    return true;
  }

  reset() {
    this.origin = null;
    this.axis = null;
  }
}
