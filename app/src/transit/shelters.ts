import { Container, Graphics, Polygon } from 'pixi.js';
import { hull } from '../map/picking';
import type { Projection } from '../map/projection';
import { Faces, Solids } from '../map/solids';
import { canopy, coats, seats, stopModel, waitingPeople, type Kerb } from './stop-model';
import type { Sim } from '../pkg/sim_wasm.js';
import { INK } from '../theme';
import type { Stop } from './map';

interface Site extends Kerb {
  id: number;
  index: number;
  pos: Stop;
}

// Draw in decimetres with the front edge on the kerb, facing the street.
const HALF = 43, DEPTH = 25;
/** Zoom, in pixels per metre, from which shelters show. */
export const SHOWN_FROM = 0.55;
/** The least width of a flat shelter on the screen, in pixels. */
export const LEAST_WIDTH = 18;
const trim = { color: INK, width: 1.4 };

export function shelter() {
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

export function passengers(g: Graphics, count: number) {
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

// Project the platform and canopy into the same ground coordinates as the
// pointer. A single outline covers the roof and the open space below it.
function footprint(site: Site, scale: number, pad: number, view?: Projection) {
  const [kx, ky] = site.kerb, [u, v] = site.along;
  const corner = (a: number, b: number, h = 0): Stop => {
    const [dx, dy] = h && view ? view.ground(0, -h * view.rise) : [0, 0];
    return [kx + a * u - b * v + dx, ky + a * v + b * u + dy];
  };
  const w = HALF * scale + pad, h = DEPTH * scale + pad;
  const corners = [corner(-w, -h), corner(w, -h), corner(w, pad), corner(-w, pad)];
  if (view?.tilted) {
    for (const x of [-w, w]) {
      corners.push(corner(x, -h, canopy), corner(x, -0.5, canopy));
    }
  }
  const outline = hull(corners).flat();
  const projected = view ? corners.map(p => view.project(...p)) : corners;
  const xs = projected.map(p => p[0]), ys = projected.map(p => p[1]);
  return {
    outline, hit: new Polygon(outline), left: Math.min(...xs), right: Math.max(...xs),
    top: Math.min(...ys), bottom: Math.max(...ys),
  };
}

function place(site: Site, model: Graphics) {
  const body = new Container();
  body.addChild(model.clone());
  body.position.set(...site.kerb);
  body.rotation = Math.atan2(site.along[1], site.along[0]);
  const people = body.addChild(new Graphics());
  return { ...site, body, people, count: 0, start: 0, end: 0, bounds: footprint(site, 0.1, 0) };
}

export class BusShelters {
  readonly layer = new Container();
  private flat = this.layer.addChild(new Container());
  private structures?: Solids;
  private riders?: Solids;
  private view?: Projection;
  private model = shelter();
  private sites: ReturnType<typeof place>[] = [];
  private roads = -1;
  private edit = -1;
  private buildings = -1;
  private time = -1;
  private zoom = 0;
  private layout = '';

  private map: Container;

  constructor(map: Container, webgl: boolean) {
    this.map = map;
    if (webgl) {
      this.structures = this.layer.addChild(new Solids());
      this.riders = this.layer.addChild(new Solids());
    }
  }

  refresh(sim: Sim, view: Projection, frames: number) {
    const zoom = this.map.scale.x;
    this.layer.visible = zoom >= SHOWN_FROM;
    if (!this.layer.visible) return;
    let changed = false;
    if (this.roads !== sim.road_changes() || this.edit !== sim.edit_revision() || this.buildings !== sim.building_changes()) {
      this.buildings = sim.building_changes();
      this.roads = sim.road_changes();
      this.edit = sim.edit_revision();
      const layout = sim.bus_shelters();
      if (this.layout !== layout) {
        this.layout = layout;
        for (const site of this.sites) site.body.destroy({ children: true });
        this.sites = (JSON.parse(layout) as Site[]).map(site => place(site, this.model));
        const stations = new Faces();
        for (const site of this.sites) {
          this.flat.addChild(site.body);
          site.start = stations.indices.length;
          if (this.structures) stopModel(stations, site);
          site.end = stations.indices.length;
        }
        this.structures?.replace(stations);
        changed = true;
        this.zoom = 0;
      }
      this.time = -1;
    }
    if (this.zoom !== zoom || this.view !== view) {
      this.view = view;
      const solid = view.tilted && !!this.structures;
      this.flat.visible = !solid;
      if (this.structures && this.riders) this.structures.visible = this.riders.visible = solid;
      this.zoom = zoom;
      // Keep the bench readable at neighbourhood scale without covering traffic.
      const scale = solid ? 0.1 : Math.max(0.1, LEAST_WIDTH / (2 * HALF * zoom));
      for (const site of this.sites) {
        site.body.scale.set(scale);
        site.bounds = footprint(site, scale, Math.min(1, 3 / zoom), view);
      }
    }
    if (this.sites.length && (this.time < 0 || (frames % 10 === 0 && this.time !== sim.time()))) {
      this.time = sim.time();
      const queues = sim.bus_queues();
      for (const site of this.sites) {
        const count = Math.min(queues[site.index], seats.length);
        if (count === site.count) continue;
        site.count = count;
        passengers(site.people, count);
        changed = true;
      }
    }
    if (changed && this.riders) {
      const people = new Faces();
      for (const site of this.sites) waitingPeople(people, site, site.count);
      this.riders.replace(people);
    }
  }

  /** Lift a pin that would cover a whole bench at street or neighbourhood zoom. */
  pinPosition(x: number, y: number, pin: { half: number; up: number }) {
    if (!this.layer.visible || !this.view) return { x, y };
    const [u, v] = this.view.project(x, y);
    let lift = v;
    for (const { bounds } of this.sites) {
      if (u + pin.half / this.zoom < bounds.left || u - pin.half / this.zoom > bounds.right) continue;
      const above = bounds.top - 4 / this.zoom;
      if (lift > above && lift - above <= pin.up / this.zoom) lift = above;
    }
    const [dx, dy] = this.view.ground(0, lift - v);
    return { x: x + dx, y: y + dy };
  }

  private screen(bounds: ReturnType<typeof footprint>) {
    const x = this.map.x, y = this.map.y * this.view!.squash;
    return {
      minX: x + bounds.left * this.zoom, maxX: x + bounds.right * this.zoom,
      minY: y + bounds.top * this.zoom, maxY: y + bounds.bottom * this.zoom,
    };
  }

  screenBounds(id: number) {
    const site = this.layer.visible && this.sites.find(site => site.id === id);
    if (site) return this.screen(site.bounds);
  }

  at(x: number, y: number) {
    if (!this.layer.visible) return;
    for (const site of this.sites) {
      if (!site.bounds.hit.contains(x, y)) continue;
      const { minY, maxY } = this.screen(site.bounds);
      const height = this.structures?.visible && this.view
        ? this.structures.heightAt(site.start, site.end, x, y, this.view) : 0;
      return { id: site.id, pos: site.pos, outline: site.bounds.outline, top: minY, bottom: maxY, height };
    }
  }
}
