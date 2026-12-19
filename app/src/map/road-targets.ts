import { Graphics, type Container } from 'pixi.js';
import type { Sim } from '../pkg/sim_wasm.js';
import { INK, LEVELS, PAPER } from '../theme';
import type { RoadMode } from '../tools/choices';
import type { Projection } from './projection';

const GOLD = 0xffd84d;

/** Draw in screen pixels so the rings stay round even in the tilted view. */
export class RoadTargets extends Graphics {
  mode?: RoadMode;
  private revision = -1;
  private rows: Float32Array = new Float32Array();
  private projection?: Projection;
  private zoom = 0;
  private rise = 0;
  private ends = false;

  get highlightEdges() {
    return this.mode === 'upgrade' || this.mode === 'addlane' || this.mode === 'buslane';
  }

  place(sim: Sim, map: Container, view: Projection, elevation: number) {
    this.visible = !!this.mode;
    if (!this.visible) return;
    this.position.set(map.x, map.y * view.squash);
    const zoom = map.scale.x;
    const rise = view.rise * elevation;
    const ends = this.mode === 'road' || this.mode === 'reshape';
    const revision = sim.road_changes();
    if (revision !== this.revision) {
      this.rows = sim.road_targets();
      this.revision = revision;
    } else if (this.projection === view && this.zoom === zoom && this.rise === rise && this.ends === ends) return;
    this.projection = view;
    this.zoom = zoom;
    this.rise = rise;
    this.ends = ends;
    this.clear();
    const rows = this.rows;
    for (let i = 0; i < rows.length; i += 6) {
      const length = rows[i + 5];
      // At street scale the individual lane arrows already show the way.
      if (length && (zoom >= 1.8 || length * zoom < 30)) continue;
      if (!length && !ends) continue;
      const level = rows[i + 2];
      const [u, v] = view.project(rows[i], rows[i + 1]);
      const x = u * zoom, y = (v - level * rise) * zoom;
      if (!length) {
        this.circle(x, y, 6).stroke({ width: 5, color: INK })
          .circle(x, y, 6).stroke({ width: 2.5, color: level ? LEVELS[level] : GOLD });
      } else {
        const [a, b] = view.project(rows[i + 3], rows[i + 4]);
        const size = Math.hypot(a, b);
        const dx = a / size, dy = b / size;
        for (const [width, color] of [[5, INK], [2, PAPER]]) {
          this.moveTo(x - 3 * dx - 4 * dy, y - 3 * dy + 4 * dx)
            .lineTo(x + 3 * dx, y + 3 * dy)
            .lineTo(x - 3 * dx + 4 * dy, y - 3 * dy - 4 * dx)
            .stroke({ width, color, join: 'round', cap: 'round' });
        }
      }
    }
  }
}
