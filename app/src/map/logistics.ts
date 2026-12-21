import { Container, Graphics, Text } from 'pixi.js';
import type { Bounds } from './camera';
import { duration } from '../transit/timetable';
import { INK } from '../theme';

const MAX_LINKS = 450;
const STRIDE = 5;
const PAIR = 4;
/** What the map shows for a pair that the simulation leaves out: a route
 *  exists, but no load came or is coming lately. */
const COULD_SUPPLY = -1;
/** Name each picked line only while that stays readable. */
const MOST_LABELS = 24;

interface Site {
  x: number;
  y: number;
  members: number[];
}

interface Line {
  shape: Graphics;
  bounds: Bounds;
  middle: { x: number; y: number };
  from: Site;
  to: Site;
  resource: number;
  /** For a picked building: whether the goods come in to it. */
  incoming?: boolean;
  label?: Text;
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
      const n = site.members.push(i / STRIDE);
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

function describe(reading: number, age: number) {
  if (reading <= -2.5) return 'no route';
  if (reading <= -1.5) return 'buyer full';
  if (reading < 0) return 'could supply';
  if (reading === 0) return 'on the way';
  return age < 1 / 12 ? 'just now' : duration(age) + ' ago';
}

/** Keep individual lines where possible. In dense towns combine nearby
 *  producers of the same goods before pairing them with their customers.
 *  Each line shows what the simulation knows about loads between its two
 *  ends. A picked building shows only its own freight, named and aged. */
export class Logistics {
  readonly layer = new Container();
  // Screen space keeps the names upright when the map tilts or turns.
  readonly captions = new Container();
  private lines: Line[] = [];
  private buildings = -1;
  private focus = '';
  private values = new Float32Array();
  grouped = false;
  focused = false;
  zoom = 0;

  constructor(private name: (resource: number) => string = String) {}

  /** One reading per line from `sites` and `pairs` as `supply_sites` and
   *  `supply_pairs` give them. `focus` is where the picked building stands. */
  update(sites: Float32Array, pairs: Float32Array, buildings: number, zoom: number, focus: Float32Array) {
    const key = focus.join();
    if (buildings !== this.buildings || zoom !== this.zoom || key !== this.focus) {
      this.buildings = buildings;
      this.zoom = zoom;
      this.focus = key;
      for (const { shape, label } of this.lines) {
        shape.destroy();
        label?.destroy();
      }
      this.lines = [];
      const picked = this.picked(sites, focus);
      this.focused = picked >= 0;
      this.grouped = false;
      if (this.focused) {
        this.around(sites, picked);
      } else {
        let groups = districts(sites, 0);
        this.grouped = groups.count > MAX_LINKS;
        for (let size = 200; groups.count > MAX_LINKS; size *= 2) groups = districts(sites, size);
        for (const [resource, sources] of groups.suppliers) {
          const targets = groups.customers.get(resource);
          if (!targets) continue;
          for (const from of sources.values()) {
            for (const to of targets.values()) this.connect(from, to, resource);
          }
        }
      }
    }
    const { values, age } = this.readings(sites, pairs);
    this.lines.forEach((line, i) => {
      if (!line.label) return;
      const way = line.incoming ? 'in' : 'out';
      line.label.text = `${this.name(31 - Math.clz32(line.resource))} ${way} · ${describe(values[i], age[i])}`;
    });
    this.values = values;
    return values;
  }

  /** The key's title: districts and a picked building read differently. */
  get title() {
    if (this.focused) return 'Selected building · freight';
    return this.grouped ? 'Districts · best freight link' : undefined;
  }

  /** Whether the picked building is another than the map shows. */
  focusChanged(focus: Float32Array) {
    return focus.join() !== this.focus;
  }

  /** The label on each line of the picked building, for checks. */
  labels() {
    return this.lines.flatMap(({ label }) => label ? [label.text] : []);
  }

  position(index: number) {
    return this.lines[index]?.middle;
  }

  draw(groups: Int8Array, bands: { color: number }[], filter: number) {
    this.lines.forEach(({ shape, label }, i) => {
      shape.tint = bands[groups[i]].color;
      // A line that only could carry goods steps back behind real ones.
      shape.alpha = this.values[i] === COULD_SUPPLY ? 0.5 : 1;
      shape.renderable = filter < 0 || groups[i] === filter;
      if (label) label.renderable = shape.renderable;
    });
  }

  cull(view: Bounds) {
    const occupied: { x: number; y: number }[] = [];
    for (const { shape, bounds, label, middle } of this.lines) {
      shape.visible = bounds.left <= view.right && bounds.right >= view.left &&
        bounds.top <= view.bottom && bounds.bottom >= view.top;
      if (!label) continue;
      label.visible = shape.visible && shape.renderable;
      if (!label.visible) continue;
      const { x, y } = this.layer.toGlobal(middle);
      // Keep neighbouring labels apart, even along a row of shops.
      const offset = [0, -19, 38, -38, 57].find(dy =>
        occupied.every(other => Math.abs(x - other.x) > 180 || Math.abs(y + dy - other.y) > 17));
      if (offset === undefined) {
        label.visible = false;
        continue;
      }
      label.position.set(x, y + offset);
      occupied.push({ x, y: y + offset });
    }
  }

  private picked(sites: Float32Array, focus: Float32Array) {
    if (focus.length < 2) return -1;
    for (let i = 0; i < sites.length; i += STRIDE) {
      if (sites[i] === focus[0] && sites[i + 1] === focus[1]) return i / STRIDE;
    }
    return -1;
  }

  /** A line to and from each building the picked one trades with. */
  private around(sites: Float32Array, picked: number) {
    const at = picked * STRIDE;
    const site = (i: number) => ({ x: sites[i * STRIDE], y: sites[i * STRIDE + 1], members: [i] });
    const here = site(picked);
    const output = sites[at + 2], inputs = sites[at + 3];
    for (let i = 0; i < sites.length / STRIDE; i++) {
      if (i === picked) continue;
      const theirs = sites[i * STRIDE + 2];
      if (output & sites[i * STRIDE + 3]) this.connect(here, site(i), output, false);
      if (theirs & inputs) this.connect(site(i), here, theirs, true);
    }
    if (this.lines.length > MOST_LABELS) return;
    for (const line of this.lines) {
      line.label = this.captions.addChild(new Text({
        text: '', anchor: { x: 0.5, y: 1.4 },
        style: { fontSize: 12, fontWeight: '600', fill: 0xffffff, stroke: { color: INK, width: 3 } },
      }));
    }
  }

  /** The best evidence over every pair of buildings behind each line. */
  private readings(sites: Float32Array, pairs: Float32Array) {
    const index = new Map<Site, Map<Site, number>>();
    const supplier = new Map<number, Site>();
    const customer = new Map<string, Site>();
    this.lines.forEach((line, i) => {
      let targets = index.get(line.from);
      if (!targets) index.set(line.from, targets = new Map());
      targets.set(line.to, i);
      for (const member of line.from.members) supplier.set(member, line.from);
      for (const member of line.to.members) customer.set(member + ':' + line.resource, line.to);
    });
    const values = new Float32Array(this.lines.length).fill(-Infinity);
    const age = new Float32Array(this.lines.length).fill(-1);
    const listed = new Uint32Array(this.lines.length);
    for (let p = 0; p < pairs.length; p += PAIR) {
      const from = pairs[p], to = pairs[p + 1];
      const source = supplier.get(from);
      const target = source && customer.get(to + ':' + sites[from * STRIDE + 2]);
      const i = target && index.get(source)?.get(target);
      if (i === undefined) continue;
      listed[i]++;
      if (pairs[p + 2] > values[i] || (pairs[p + 2] === values[i] && pairs[p + 3] < age[i])) {
        values[i] = pairs[p + 2];
        age[i] = pairs[p + 3];
      }
    }
    this.lines.forEach(({ from, to }, i) => {
      if (listed[i] < from.members.length * to.members.length && values[i] < COULD_SUPPLY) {
        values[i] = COULD_SUPPLY;
        age[i] = -1;
      }
    });
    return { values, age };
  }

  private connect(from: Site, to: Site, resource: number, incoming?: boolean) {
    const pixel = 1 / this.zoom;
    const dx = to.x - from.x, dy = to.y - from.y;
    const distance = Math.hypot(dx, dy);
    if (distance < 1) return;
    const bend = Math.min(40 / distance, 0.14);
    const x = (from.x + to.x) / 2 - dy * bend;
    const y = (from.y + to.y) / 2 + dx * bend;
    const radius = Math.max(3, 5 * pixel);
    // The point halfway along the quadratic distinguishes links from one
    // supplier. The curve there runs the way of from to to.
    const middle = { x: (from.x + 2 * x + to.x) / 4, y: (from.y + 2 * y + to.y) / 4 };
    const ux = dx / distance, uy = dy / distance, head = radius * 1.6;
    const shape = this.layer.addChild(new Graphics());
    shape.moveTo(from.x, from.y).quadraticCurveTo(x, y, to.x, to.y)
      .stroke({ width: Math.max(2.2, 4.5 * pixel), color: INK, alpha: 0.55 })
      .moveTo(from.x, from.y).quadraticCurveTo(x, y, to.x, to.y)
      .stroke({ width: Math.max(1.3, 2.8 * pixel), color: 0xffffff, alpha: 0.92 });
    shape.circle(to.x, to.y, radius).fill(0xffffff);
    // An arrow halfway shows which way the goods go.
    shape.poly([
      middle.x + ux * head, middle.y + uy * head,
      middle.x - ux * head - uy * head, middle.y - uy * head + ux * head,
      middle.x - ux * head + uy * head, middle.y - uy * head - ux * head,
    ]).fill(0xffffff).stroke({ width: Math.max(0.6, 1.2 * pixel), color: INK, alpha: 0.55 });
    // A quadratic stays inside the triangle formed by its three points.
    const bounds = {
      left: Math.min(from.x, to.x, x) - radius, right: Math.max(from.x, to.x, x) + radius,
      top: Math.min(from.y, to.y, y) - radius, bottom: Math.max(from.y, to.y, y) + radius,
    };
    this.lines.push({ shape, bounds, middle, from, to, resource, incoming });
  }
}
