type XY = [number, number];

/** Keep the pointer trace separate from the pin the engine snaps to a road. */
export class RoadStroke {
  direct = false;
  private trace: XY[] = [];
  private origin: XY;
  private zoom: number;
  private down: number;

  constructor(origin: XY, zoom: number, down = performance.now()) {
    this.origin = origin;
    this.zoom = zoom;
    this.down = down;
  }

  move(point: XY, now = performance.now()) {
    const travel = Math.hypot(point[0] - this.origin[0], point[1] - this.origin[1]) * this.zoom;
    if (travel > 22 && now - this.down < 185) this.direct = true;
    if (this.trace.length >= 128) this.trace = this.trace.filter((_, i) => i % 2 === 0);
    this.trace.push(point);
  }

  corner(pin: XY, direct = this.direct): XY | undefined {
    const end = this.trace.at(-1);
    if (!end) return;
    if (!direct && Math.hypot(pin[0] - this.origin[0], pin[1] - this.origin[1]) * this.zoom > 22) {
      return this.origin;
    }
    const [x, y] = direct ? this.origin : pin;
    const dx = end[0] - x, dy = end[1] - y;
    const length = Math.hypot(dx, dy);
    if (!length) return;
    // Interpolate where the trace crosses the perpendicular bisector.
    let previous = 0, offset = 0;
    for (const [u, v] of this.trace) {
      const along = ((u - x) * dx + (v - y) * dy) / length;
      const across = ((v - y) * dx - (u - x) * dy) / length;
      if (along >= length / 2) {
        const bow = offset + (across - offset) * (length / 2 - previous) / (along - previous);
        if (Math.abs(bow) * this.zoom <= 5) return;
        const pull = Math.min(1.4, Math.max(-1.4, 2 * bow / length));
        return [x + dx / 2 - dy * pull, y + dy / 2 + dx * pull];
      }
      previous = along;
      offset = across;
    }
  }
}
