import { Container, Graphics } from 'pixi.js';
import type { Sim } from '../pkg/sim_wasm.js';
import { INK } from '../theme';
import type { Stop } from './map';

interface Site {
  id: number;
  index: number;
  pos: Stop;
  kerb: Stop;
  along: Stop;
}

// Draw in decimetres with the front edge on the kerb, facing the street.
const HALF = 43, DEPTH = 25;
const trim = { color: INK, width: 1.4 };

function shelter() {
  const g = new Graphics();
  g.roundRect(-41, -23, 86, 25, 3).fill({ color: INK, alpha: 0.26 });
  g.roundRect(-HALF, -DEPTH, 86, 25, 2).fill(0xe4ddca).stroke(trim);
  g.rect(-39, -21, 78, 13).fill(0xb9c7c7);
  // Slatted bench and arm rests, visible under the glass.
  g.roundRect(-29, -17, 58, 9, 1).fill(0xe39652).stroke(trim);
  g.rect(-28, -16, 56, 2).fill(0xffcf82);
  g.rect(-28, -13, 56, 1).fill(0x9e593e);
  for (const x of [-29, 0, 29]) g.roundRect(x - 1, -17, 2, 10, 1).fill(INK);
  for (const x of [-39, 39]) {
    g.rect(x - 1.5, -20, 3, 15).fill(0x93e2e0).stroke(trim);
    g.roundRect(x - 2, -8, 4, 4, 1).fill(INK);
  }
  // Teal roof with three skylights and a deep fascia along the back.
  g.roundRect(-42, -25, 84, 9, 2).fill(0x18858f).stroke(trim);
  for (const x of [-40, -13, 14]) {
    g.rect(x, -24, 26, 5).fill(0x80e4e6);
    g.poly([x + 4, -19, x + 8, -24, x + 12, -24, x + 8, -19]).fill(0xe6ffff);
  }
  return g;
}

const seats = [-7, 17, -20, 6, 33, -34];
const coats = [0xf46557, 0x4e83db, 0xf6c84c, 0x9062bb, 0x2aae88, 0xe58941];
function passengers(g: Graphics, count: number) {
  g.clear();
  for (let i = 0; i < count; i++) {
    const x = seats[i], y = i < 4 ? -12 : -9;
    g.ellipse(x + 1, y + 3, 5.5, 5).fill({ color: INK, alpha: 0.25 });
    for (const dx of [-2, 2]) g.roundRect(x + dx - 1.3, y + 3, 2.6, 5, 1).fill(INK);
    g.roundRect(x - 5, y - 2, 10, 7.5, 3).fill(coats[i]).stroke({ color: INK, width: 1 });
    g.circle(x, y - 0.6, 3).fill(i % 3 === 1 ? 0xb57555 : 0xffc48f).stroke({ color: INK, width: 1 });
    g.ellipse(x, y - 1.7, 3.2, 2.3).fill([0x633f32, INK, 0xc36a31][i % 3]);
  }
}

// Keep the outline and bounds in map metres. A pan moves all three together.
function footprint(site: Site, scale: number, pad: number) {
  const [kx, ky] = site.kerb, [u, v] = site.along;
  const corner = (a: number, b: number) => [kx + a * u - b * v, ky + a * v + b * u];
  const w = HALF * scale + pad, h = DEPTH * scale + pad;
  const corners = [corner(-w, -h), corner(w, -h), corner(w, pad), corner(-w, pad)];
  const xs = corners.map(p => p[0]), ys = corners.map(p => p[1]);
  return {
    outline: corners.flat(), left: Math.min(...xs), right: Math.max(...xs),
    top: Math.min(...ys), bottom: Math.max(...ys),
  };
}

function place(site: Site, model: Graphics) {
  const body = new Container();
  body.addChild(model.clone());
  body.position.set(...site.kerb);
  body.rotation = Math.atan2(site.along[1], site.along[0]);
  const people = body.addChild(new Graphics());
  return { ...site, body, people, count: 0, bounds: footprint(site, 0.1, 0) };
}

export class BusShelters {
  readonly layer = new Container();
  private model = shelter();
  private sites: ReturnType<typeof place>[] = [];
  private roads = -1;
  private edit = -1;
  private buildings = -1;
  private time = -1;
  private zoom = 0;
  private layout = '';

  refresh(sim: Sim, zoom: number, frames: number) {
    this.layer.visible = zoom >= 0.55;
    if (!this.layer.visible) return;
    if (this.roads !== sim.road_changes() || this.edit !== sim.edit_revision() || this.buildings !== sim.building_changes()) {
      this.buildings = sim.building_changes();
      this.roads = sim.road_changes();
      this.edit = sim.edit_revision();
      const layout = sim.bus_shelters();
      if (this.layout !== layout) {
        this.layout = layout;
        for (const site of this.sites) site.body.destroy({ children: true });
        this.sites = (JSON.parse(layout) as Site[]).map(site => place(site, this.model));
        for (const site of this.sites) this.layer.addChild(site.body);
        this.zoom = 0;
      }
      this.time = -1;
    }
    if (!this.sites.length) return;
    if (this.zoom !== zoom) {
      this.zoom = zoom;
      // Keep the bench readable at neighbourhood scale without covering traffic.
      const scale = Math.max(0.1, 18 / (2 * HALF * zoom));
      for (const site of this.sites) {
        site.body.scale.set(scale);
        site.bounds = footprint(site, scale, 3 / zoom);
      }
    }
    if (this.time < 0 || (frames % 10 === 0 && this.time !== sim.time())) {
      this.time = sim.time();
      const queues = sim.bus_queues();
      for (const site of this.sites) {
        const count = Math.min(queues[site.index], seats.length);
        if (count === site.count) continue;
        site.count = count;
        passengers(site.people, count);
      }
    }
  }

  /** Lift a pin that would cover a whole bench at street or neighbourhood zoom. */
  pinPosition(x: number, y: number, pin: { half: number; up: number }) {
    if (this.layer.visible) {
      for (const { bounds } of this.sites) {
        if (x + pin.half / this.zoom < bounds.left || x - pin.half / this.zoom > bounds.right) continue;
        const above = bounds.top - 4 / this.zoom;
        if (y > above && y - above <= pin.up / this.zoom) y = above;
      }
    }
    return { x, y };
  }

  screenBounds(id: number) {
    if (this.layer.visible) return this.sites.find(site => site.id === id)?.body.getBounds();
  }

  at(x: number, y: number) {
    if (!this.layer.visible) return;
    for (const site of this.sites) {
      const [kx, ky] = site.kerb, [u, v] = site.along;
      const dx = x - kx, dy = y - ky, scale = site.body.scale.x;
      const along = dx * u + dy * v, across = dy * u - dx * v;
      const pad = 3 / this.zoom;
      if (Math.abs(along) > HALF * scale + pad || across > Math.min(1, pad) || across < -DEPTH * scale - pad) continue;
      return { id: site.id, pos: site.pos, ...site.bounds };
    }
  }
}
