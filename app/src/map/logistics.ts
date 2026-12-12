import { Container, Graphics } from 'pixi.js';
import type { Bounds } from './camera';
import { INK } from '../theme';

const MAX_LINKS = 450;
const STRIDE = 5;

interface Site {
  x: number;
  y: number;
  members: number[];
}

function districts(sites: Float32Array, size: number) {
  const suppliers = new Map<number, Map<string, Site>>();
  const customers = new Map<number, Map<string, Site>>();
  for (let i = 0; i < sites.length; i += STRIDE) {
    const x = sites[i], y = sites[i + 1];
    const cell = size ? Math.floor(x / size) + ',' + Math.floor(y / size) : String(i);
    function add(groups: typeof suppliers, resource: number) {
      let area = groups.get(resource);
      if (!area) groups.set(resource, area = new Map());
      let site = area.get(cell);
      if (!site) area.set(cell, site = { x: 0, y: 0, members: [] });
      const n = site.members.push(i);
      site.x += (x - site.x) / n;
      site.y += (y - site.y) / n;
    }
    const output = sites[i + 2];
    if (output) add(suppliers, output);
    for (let inputs = sites[i + 3]; inputs; inputs &= inputs - 1) add(customers, inputs & -inputs);
  }
  let count = 0;
  for (const [resource, from] of suppliers) count += from.size * (customers.get(resource)?.size ?? 0);
  return { suppliers, customers, count };
}

/** Keep individual lines where possible. In dense towns combine nearby
 *  producers of the same goods before pairing them with their customers. */
export class Logistics {
  readonly layer = new Container();
  private lines: { shape: Graphics; bounds: Bounds; from: Site; middle: { x: number; y: number } }[] = [];
  private buildings = -1;
  grouped = false;
  zoom = 0;

  update(sites: Float32Array, buildings: number, zoom: number) {
    if (buildings !== this.buildings || zoom !== this.zoom) {
      this.buildings = buildings;
      this.zoom = zoom;
      for (const line of this.lines) line.shape.destroy();
      this.lines = [];
      let groups = districts(sites, 0);
      this.grouped = groups.count > MAX_LINKS;
      for (let size = 200; groups.count > MAX_LINKS; size *= 2) groups = districts(sites, size);
      for (const [resource, sources] of groups.suppliers) {
        const targets = groups.customers.get(resource);
        if (!targets) continue;
        for (const from of sources.values()) {
          for (const to of targets.values()) this.connect(from, to);
        }
      }
    }
    return Float32Array.from(this.lines, ({ from }) => {
      let health = 1;
      for (const member of from.members) health = Math.min(health, sites[member + 4]);
      return health;
    });
  }

  position(index: number) {
    return this.lines[index]?.middle;
  }

  draw(groups: Int8Array, bands: { color: number }[], filter: number) {
    this.lines.forEach(({ shape }, i) => {
      shape.tint = bands[groups[i]].color;
      shape.renderable = filter < 0 || groups[i] === filter;
    });
  }

  private connect(from: Site, to: Site) {
    const pixel = 1 / this.zoom;
    const dx = to.x - from.x, dy = to.y - from.y;
    const distance = Math.hypot(dx, dy);
    if (distance < 1) return;
    const bend = Math.min(40 / distance, 0.14);
    const x = (from.x + to.x) / 2 - dy * bend;
    const y = (from.y + to.y) / 2 + dx * bend;
    const radius = Math.max(3, 5 * pixel);
    const shape = this.layer.addChild(new Graphics());
    shape.moveTo(from.x, from.y).quadraticCurveTo(x, y, to.x, to.y)
      .stroke({ width: Math.max(2.2, 4.5 * pixel), color: INK, alpha: 0.55 })
      .moveTo(from.x, from.y).quadraticCurveTo(x, y, to.x, to.y)
      .stroke({ width: Math.max(1.3, 2.8 * pixel), color: 0xffffff, alpha: 0.92 });
    shape.circle(to.x, to.y, radius).fill(0xffffff);
    // A quadratic stays inside the triangle formed by its three points.
    const bounds = {
      left: Math.min(from.x, to.x, x) - radius, right: Math.max(from.x, to.x, x) + radius,
      top: Math.min(from.y, to.y, y) - radius, bottom: Math.max(from.y, to.y, y) + radius,
    };
    // The point halfway along the quadratic distinguishes links from one supplier.
    const middle = { x: (from.x + 2 * x + to.x) / 4, y: (from.y + 2 * y + to.y) / 4 };
    this.lines.push({ shape, bounds, from, middle });
  }

  cull(view: Bounds) {
    for (const { shape, bounds } of this.lines) {
      shape.visible = bounds.left <= view.right && bounds.right >= view.left &&
        bounds.top <= view.bottom && bounds.bottom >= view.top;
    }
  }
}
