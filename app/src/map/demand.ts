import { Graphics } from 'pixi.js';
import { desktop } from '../desktop';
import { find, setText } from '../dom';
import { INK } from '../theme';
import { layers, liveModes } from './overlay-bands';
import type { Bounds } from './camera';
import type { OverlayKey } from './overlay-key';
import { survey, type Corridor } from './demand-survey';

function inside([x, y]: [number, number], bounds?: Bounds, pad = 0) {
  return !bounds || (x >= bounds.left - pad && x <= bounds.right + pad && y >= bounds.top - pad && y <= bounds.bottom + pad);
}

/** Draw the busiest flows first in the key, last on the map. Find next
 *  can isolate any corridor, even when it has no visible arrow. */
export class BusDemand {
  readonly layer = new Graphics();
  private detail = find('#demand-detail');
  private buildings: Float32Array = new Float32Array();
  private workers: Int32Array = new Int32Array();
  private data = survey(this.buildings, this.workers, false);
  private size = 100;
  private bounds?: Bounds;
  private selected?: Corridor;
  private filter = -1;
  private live = false;
  private zoom = 0;
  focus?: (points: [number, number][]) => void;

  constructor() {
    this.layer.visible = false;
  }

  update(buildings: Float32Array, workers: Int32Array, key: OverlayKey, zoom: number) {
    // A town-wide view needs larger neighbourhoods. Keep their boundaries
    // fixed while stepping through the results, even as the camera moves.
    const size = this.selected && this.filter === key.filter ? this.size : districtSize(zoom);
    // A worker changing mode affects building details, but only the live map needs repainting.
    const same = buildings === this.buildings && size === this.size && key.live === this.live &&
      workers.length === this.workers.length;
    const unchanged = same && workers.every((value, i) => value === this.workers[i] || (!key.live && i % 4 === 3));
    this.buildings = buildings;
    this.workers = workers;
    this.size = size;
    this.data = survey(buildings, workers, key.live, size, key.filter);
    const { counts, groups, corridors } = this.data;
    const previous = this.selected;
    this.selected = previous && this.filter === key.filter && this.live === key.live
      ? corridors.find(c => c.key === previous.key) : undefined;
    const repaint = !unchanged || this.filter !== key.filter || this.zoom !== zoom;
    this.live = key.live;
    this.filter = key.filter;
    key.update('demand', groups, counts);
    if (repaint) this.draw(zoom);
  }

  locate(index: number) {
    const corridor = this.data.corridors[index];
    if (!corridor) return;
    this.selected = corridor;
    this.draw(this.zoom);
    if (!desktop.matches && !find('#overlay-menu').hidden) find('#overlay-button').click();
    this.focus?.([...corridor.members.keys()].map(site => site.at));
  }

  at(x: number, y: number) {
    if (!this.layer.visible) return;
    for (const site of this.data.sites.values()) {
      if (Math.abs(site.at[0] - x) < 0.1 && Math.abs(site.at[1] - y) < 0.1) return site;
    }
  }

  refresh(zoom: number, key: OverlayKey, bounds: Bounds) {
    // When panning, refresh the local shortlist after moving a short distance.
    const moved = !this.bounds || Math.max(
      Math.abs(bounds.left - this.bounds.left), Math.abs(bounds.right - this.bounds.right),
      Math.abs(bounds.top - this.bounds.top), Math.abs(bounds.bottom - this.bounds.bottom),
    ) * zoom > 40;
    if (!moved && this.zoom === zoom) return;
    if (moved) this.bounds = bounds;
    if (!this.selected && districtSize(zoom) !== this.size) {
      this.update(this.buildings, this.workers, key, zoom);
    } else if (Math.abs(zoom / this.zoom - 1) > 0.1 || (moved && !this.selected)) this.draw(zoom);
  }

  private draw(zoom: number) {
    this.zoom = zoom;
    const g = this.layer.clear();
    const bands = this.live ? liveModes : layers.demand.bands;
    const matching = this.data.corridors.filter(c => this.filter < 0 || c.band === this.filter);
    const selected = this.selected;
    if (selected) {
      for (const site of selected.members.keys()) {
        g.moveTo(...site.at).lineTo(...(site.home ? selected.home : selected.work));
      }
      g.stroke({ width: 2 / zoom, color: INK, alpha: 0.8 });
      drawArc(g, selected, bands[selected.band].color, 1 / zoom);
      for (const [site, count] of selected.members) drawMarker(g, site, count, zoom);
    } else {
      const limit = this.size >= 250 ? 5 : this.size ? 8 : 12;
      const arcs = [];
      for (const c of matching) {
        const home = c.from.at, work = c.to.at;
        if (!inside(home, this.bounds) && !inside(work, this.bounds)) continue;
        if (Math.hypot(home[0] - work[0], home[1] - work[1]) * zoom < (this.size >= 250 ? 60 : 38)) continue;
        arcs.push({ home, work, band: c.band, count: c.count });
        if (arcs.length === limit) break;
      }
      for (const c of arcs.reverse()) drawArc(g, c, bands[c.band].color, 1 / zoom);
      for (const marker of this.data.markers) {
        if (inside(marker.at, this.bounds, 54 / zoom)) drawMarker(g, marker, marker.count, zoom);
      }
    }

    const level = this.size ? 'Neighbourhoods' : 'Buildings';
    const note = this.live ? 'Trips in either direction' : 'Active stops within 100 m';
    let text = `${level} · ${note}`;
    if (!matching.length) {
      text = this.filter >= 0 ? 'No matching commutes.' :
        this.live ? 'No workers walking, driving or on board now.' : 'Build homes and jobs to see commutes.';
    } else if (selected) {
      const n = selected.count;
      text = `Corridor ${matching.indexOf(selected) + 1} of ${matching.length} · ${n} worker${n === 1 ? '' : 's'}`;
    } else if (this.filter >= 0) {
      text = this.live ? 'Find the busiest commutes first.' : [
        'Connect these homes and jobs with bus stops.',
        'Try a direct line to save a change.',
        'These workers could take one bus.',
      ][this.filter];
    }
    setText(this.detail, text);
  }
}

function districtSize(zoom: number) {
  return zoom < 0.2 ? 600 : zoom < 0.5 ? 250 : zoom < 1 ? 100 : zoom < 1.8 ? 50 : 0;
}

function drawMarker(g: Graphics, { at: [x, y], home }: { at: [number, number]; home: boolean }, n: number, zoom: number) {
  const r = (zoom < 0.5 ? Math.min(7, 3 + 0.6 * Math.log2(n + 1)) : Math.min(10, 4 + Math.log2(n + 1))) / zoom;
  if (home) g.circle(x, y, r).fill(0x60caff);
  else g.rect(x - r, y - r, 2 * r, 2 * r).fill(0xffe486);
  g.stroke({ width: 1.8 / zoom, color: INK });
}

function drawArc(g: Graphics, { home: [x, y], work: [u, v], count }: Pick<Corridor, 'home' | 'work' | 'count'>,
  color: number, pixel: number) {
  const dx = u - x, dy = v - y;
  const length = Math.hypot(dx, dy);
  if (length < pixel) return;
  const bend = Math.min(0.18, 60 * pixel / length);
  const cx = (x + u) / 2 - dy * bend, cy = (y + v) / 2 + dx * bend;
  const width = Math.min(10, 1.5 + 1.4 * Math.log2(count + 1)) * pixel;
  g.moveTo(x, y).quadraticCurveTo(cx, cy, u, v)
    .stroke({ color: INK, width: width + 2.8 * pixel, alpha: 0.8, cap: 'round' })
    .moveTo(x, y).quadraticCurveTo(cx, cy, u, v)
    .stroke({ color, width, cap: 'round' });
  if (length < 36 * pixel) return;
  const mx = (x + 2 * cx + u) / 4, my = (y + 2 * cy + v) / 4;
  const scale = (5 * pixel + width / 3) / length;
  const a = dx * scale, b = dy * scale;
  g.poly([mx + a, my + b, mx - a - b, my - b + a, mx - a + b, my - b - a])
    .fill(color).stroke({ width: 1.6 * pixel, color: INK, join: 'round' });
}
