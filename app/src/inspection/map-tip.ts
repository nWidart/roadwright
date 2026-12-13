import { Graphics } from 'pixi.js';
import { mapTips } from '../desktop';
import { find, setText } from '../dom';
import type { Point, PointerInput, Press } from '../input/pointer';
import type { TownMap } from '../map/scene';
import { stationIndex } from '../transit/stops';
import { INK } from '../theme';
import type { Letters } from './letters';
import './map-tip.css';

interface Reading {
  kind: 'building' | 'road' | 'junction' | 'stop';
  title: string;
  detail: string;
  status: string;
  tone: 'neutral' | 'good' | 'warn' | 'bad';
  line: number[];
  levels?: number[];
  width: number;
  top?: number;
  bottom?: number;
}

/** The outline has its own layer so a glance never changes the selection. */
function highlight(mark: Graphics, { kind, line, width }: Reading, pixel: number) {
  mark.clear();
  if (kind === 'road') {
    mark.poly(line, false).stroke({ color: 0x429aff, width: width + 3 * pixel, alpha: 0.32, cap: 'round', join: 'round' });
    return;
  }
  if (kind === 'building' || kind === 'stop') mark.poly(line);
  else mark.circle(line[0], line[1], Math.max(9 * pixel, width / 2));
  mark.stroke({ color: INK, width: 4 * pixel }).stroke({ color: 0xffffff, width: 2 * pixel });
}

function position(tip: HTMLElement, { x, y }: Point, touch: boolean, target: Reading) {
  const gap = touch ? 44 : 20;
  const w = tip.offsetWidth, h = tip.offsetHeight;
  // Point towards the centre, away from the cards on either side.
  const left = x < innerWidth / 2 ? x + 20 : x - w - 20;
  const above = Math.min(y - gap, (target.top ?? y) - 10) - h;
  const top = above >= 8 ? above : Math.max(y + gap, (target.bottom ?? y) + 10);
  const l = Math.max(8, Math.min(left, innerWidth - w - 8));
  const t = Math.max(8, Math.min(top, innerHeight - h - 10));
  tip.style.left = l + 'px';
  tip.style.top = t + 'px';
  // Keep the label of a new road clear of both the tip and its target.
  const x0 = Math.min(l, x - 12), y0 = Math.min(t, y - 12);
  return new DOMRect(x0, y0, Math.max(l + w, x + 12) - x0, Math.max(t + h, y + 12) - y0);
}

export function setupMapTip(
  canvas: HTMLCanvasElement, { sim, scene, view }: TownMap, input: PointerInput,
  looking: () => boolean, letters: Letters,
) {
  const { map } = scene;
  const mark = map.addChild(new Graphics());
  const tip = find('#map-tip');
  const title = find('#map-tip strong'), detail = find('#map-tip span'), status = find('#map-tip div');
  const note = find('#note');
  const toolbar = find('#tip');
  let bounds: DOMRect | null = null;
  let anchor: Point | null = null;
  let touch: Press | null = null;
  // Only swallow the tap if the finger actually brought up a reading.
  let preview: Press | null = null;
  let due = 0, warmUntil = 0;
  let left = 0, top = 0, scale = 0;
  let projection = view.projection;
  let revision = -1;
  let layer = '';

  function hide() {
    bounds = null;
    anchor = null;
    touch = null;
    if (tip.hidden) return;
    tip.hidden = true;
    mark.clear();
  }

  function rest(point: Point, finger: Press | null) {
    hide();
    anchor = point;
    touch = finger;
    projection = view.projection;
    left = map.x;
    top = map.y;
    scale = map.scale.x;
    const now = performance.now();
    due = now + (finger ? 450 : now < warmUntil ? 100 : 350);
  }

  canvas.addEventListener('pointermove', event => {
    if (event.pointerType === 'touch' || input.press || !input.point || !looking()) return;
    const point = input.point;
    if (anchor && Math.hypot(anchor.x - point.x, anchor.y - point.y) < 3) return;
    if (!tip.hidden) warmUntil = performance.now() + 350;
    rest(point, null);
  });
  canvas.addEventListener('pointerdown', event => {
    hide();
    preview = null;
    if (event.pointerType === 'touch' && input.press && looking()) rest(input.press, input.press);
  });
  canvas.addEventListener('pointerleave', hide);
  canvas.addEventListener('pointercancel', hide);
  canvas.addEventListener('pointerup', hide);
  window.addEventListener('blur', hide);
  document.addEventListener('keydown', event => { if (event.key === 'Escape') hide(); });

  function read(ground: [number, number]): Reading | undefined {
    const { bus, plot, shelter } = scene.lookAt(ground, view.projection);
    if (bus) return;
    if (shelter) {
      const stops = stationIndex(JSON.parse(sim.bus_stops()), JSON.parse(sim.bus_lines()));
      const stop = stops.get(shelter.pos.toString());
      if (stop) return {
        kind: 'stop', title: stop.name,
        detail: stop.lines.map(l => l.name).join(' · ') || 'Unassigned bus stop',
        status: `${stop.waiting} waiting · ${stop.transfers} ${stop.transfers === 1 ? 'transfer' : 'transfers'}`,
        tone: 'neutral', line: shelter.outline, width: 0,
        top: shelter.top, bottom: shelter.bottom,
      };
    }
    const [x, y] = plot ?? scene.pickRoad(ground, view.projection);
    const raw = sim.building_hover(x, y, layer) || sim.street_hover(x, y, Math.min(12, 6 / scale), layer);
    return raw ? JSON.parse(raw) : undefined;
  }

  function refresh(blocked: boolean) {
    if (!anchor) return;
    if (blocked || !looking() || !mapTips.checked || document.body.hasAttribute('data-watch') ||
        input.press !== touch || touch?.dragged || !note.hidden || toolbar.matches(':popover-open')) return hide();
    if (projection !== view.projection || left !== map.x || top !== map.y || scale !== map.scale.x) return hide();
    const now = performance.now();
    // A layer change or an edit can change the reading even while paused.
    if (now < due && (tip.hidden || (layer === scene.overlay && revision === sim.edit_revision()))) return;
    if (letters.at(anchor.x, anchor.y)) return hide();
    const ground = view.toMap(anchor);
    layer = scene.overlay;
    revision = sim.edit_revision();
    const reading = read(ground);
    if (!reading) return hide();
    if (layer === 'demand' && reading.kind === 'building') {
      // The midpoint of opposite corners is the building centre.
      const [x, y, , , u, v] = reading.line;
      const site = scene.demand.at((x + u) / 2, (y + v) / 2);
      if (site) {
        const [none, change, direct] = site.access;
        const [walk, drive, bus] = site.live;
        reading.detail = `Now · Walk ${walk} · Drive ${drive} · Bus ${bus}`;
        reading.status = `Bus reach · ${direct + change} of ${none + change + direct} workers`;
        reading.tone = none ? 'bad' : change ? 'warn' : 'good';
      } else {
        reading.status = 'No assigned commutes';
        reading.tone = 'neutral';
      }
    }
    if (touch) preview = touch;
    setText(title, reading.title);
    setText(detail, reading.detail);
    setText(status, reading.status);
    tip.dataset.kind = reading.kind;
    tip.dataset.tone = reading.tone;
    tip.hidden = false;
    bounds = position(tip, anchor, !!touch, reading);
    if (reading.levels && scene.elevation) {
      const [dx, dy] = projection.ground(0, -projection.rise * scene.elevation);
      reading.levels.forEach((height, i) => {
        reading.line[2 * i] += dx * height;
        reading.line[2 * i + 1] += dy * height;
      });
    }
    highlight(mark, reading, 1 / scale);
    due = now + 1000;
  }

  return {
    refresh,
    previewed: (press: Press) => press === preview,
    get bounds() { return bounds; },
  };
}
