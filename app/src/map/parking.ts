import type { Sim } from '../pkg/sim_wasm.js';
import type { Bounds } from './camera';

type Point = [number, number];
export interface LotLayout {
  heading: number;
  bays: Point[];
  loading?: Point;
  loadingHeading?: number;
}

export interface ParkedVehicle {
  x: number;
  y: number;
  heading: number;
  paint: number;
  cls: number;
}
interface Arrival extends ParkedVehicle { start: number }
interface Lot extends LotLayout {
  people: Set<number>;
  slots: (number | undefined)[];
  entering: Map<number, Arrival>;
  delivery?: Arrival;
}

// Positions on the road and in Cars.draw are front bumpers. Turn the whole
// vehicle around its centre, ending nose first against the wheel stop.
function pullIn(paint: number, [x, y]: Point, heading: number, now: number, from?: Arrival): ParkedVehicle {
  const cls = from?.cls ?? 0;
  const half = [2.25, 3.25, 5.25][cls];
  if (from && now < from.start + 5) {
    const dx = Math.cos(from.heading), dy = Math.sin(from.heading);
    const sx = from.x - half * dx, sy = from.y - half * dy;
    const distance = Math.hypot(x - sx, y - sy);
    const t = Math.min(1, Math.max(0, now - from.start) / Math.min(5, 1 + distance / 5));
    const u = 1 - t, reach = distance * 0.4;
    const axis = (a: number, b: number, d: number, end: number) => {
      const c = a + reach * d, e = b - reach * end;
      return [u * u * u * a + 3 * u * u * t * c + 3 * u * t * t * e + t * t * t * b,
        u * u * (c - a) + 2 * u * t * (e - c) + t * t * (b - e)];
    };
    const [px, vx] = axis(sx, x, dx, Math.cos(heading));
    const [py, vy] = axis(sy, y, dy, Math.sin(heading));
    x = px;
    y = py;
    heading = Math.atan2(vy, vx);
  }
  return { paint, cls, heading, x: x + half * Math.cos(heading), y: y + half * Math.sin(heading) };
}

export class Parking {
  private lots = new Map<number, Lot>();
  private time = -1;
  private revision = -1;

  layout(ids: ArrayLike<number>, layouts: LotLayout[]) {
    const previous = this.lots;
    this.lots = new Map();
    layouts.forEach((layout, i) => {
      const slots = previous.get(ids[i])?.slots ?? [];
      slots.length = layout.bays.length;
      this.lots.set(ids[i], { ...layout, slots, people: new Set(), entering: new Map() });
    });
    this.time = -1;
  }

  refresh(sim: Sim) {
    if (this.time === sim.time() && this.revision === sim.edit_revision()) return;
    this.time = sim.time();
    this.revision = sim.edit_revision();
    this.update(sim.parked_people(), sim.parking_arrivals());
  }

  update(people: ArrayLike<number>, arrivals: ArrayLike<number>) {
    for (const lot of this.lots.values()) {
      lot.people.clear();
      lot.entering.clear();
      lot.delivery = undefined;
    }
    for (let i = 0; i < people.length; i += 2) this.lots.get(people[i])?.people.add(people[i + 1]);
    for (let i = 0; i < arrivals.length; i += 7) {
      const lot = this.lots.get(arrivals[i]);
      if (!lot) continue;
      const car = { paint: arrivals[i + 1], cls: arrivals[i + 2], x: arrivals[i + 3], y: arrivals[i + 4],
        heading: arrivals[i + 5], start: arrivals[i + 6] };
      if (car.cls) lot.delivery = car;
      else lot.entering.set(car.paint, car);
    }
    for (const { slots, people, entering } of this.lots.values()) {
      for (let i = 0; i < slots.length; i++) {
        const id = slots[i];
        if (id !== undefined && !people.delete(id)) slots[i] = undefined;
      }
      // A full lot shows a sample. Give a new arrival a visible space.
      for (const id of people) {
        let i = slots.findIndex(slot => slot === undefined);
        if (i < 0 && entering.has(id)) i = slots.findIndex(slot => slot !== undefined && !entering.has(slot));
        if (i >= 0) slots[i] = id;
      }
    }
  }

  vehicles(now: number, view?: Bounds) {
    const result: ParkedVehicle[] = [];
    for (const lot of this.lots.values()) {
      const anchor = lot.bays[0];
      if (!anchor || (view && (anchor[0] < view.left - 80 || anchor[0] > view.right + 80 ||
          anchor[1] < view.top - 80 || anchor[1] > view.bottom + 80))) continue;
      lot.slots.forEach((id, i) => {
        if (id !== undefined) result.push(pullIn(id, lot.bays[i], lot.heading, now, lot.entering.get(id)));
      });
      if (lot.delivery && lot.loading) result.push(pullIn(lot.delivery.paint, lot.loading,
        lot.loadingHeading ?? lot.heading, now, lot.delivery));
    }
    return result;
  }
}
