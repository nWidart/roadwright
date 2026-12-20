import { element, find, setText } from '../dom';
import { eachLine, lengthOf, polyline, walk } from '../map/draw';
import { drawArrows } from '../map/roads';
import { lane_width } from '../pkg/sim_wasm.js';
import { priced } from '../progress/pay';
import { BUILDABLE, INK, REFUSED } from '../theme';
import { choices, chosen } from './choices';
import type { Drawing, ToolContext } from './context';
import { blockedRoads, overview } from './interchanges';
import type { LayoutTool } from './layouts';
import { correction } from './preview';

type XY = [number, number];
type Site = { start: XY; end: XY; level: number; road: number };
type Ramp = { entering: boolean; site?: Site; reach: number };
type Crossing = [number, number, number];

/** Pick on the outer edge, in traffic order. Keep the proposal in map
 * coordinates so moving the camera cannot change a confirmed placement. */
function nearest(edges: Float32Array, [x, y]: XY, reach: number, entering: boolean, road?: number) {
  let nearest: Site | undefined;
  let best = Math.max(8, reach);
  eachLine(edges, 2, (from, to, at) => {
    if (road !== undefined && edges[at + 1] !== road) return;
    for (let i = from; i + 3 < to; i += 2) {
      const a = edges[i], b = edges[i + 1];
      const dx = edges[i + 2] - a, dy = edges[i + 3] - b;
      const length = Math.hypot(dx, dy);
      if (!length) continue;
      const u = dx / length, v = dy / length;
      const along = Math.max(0, Math.min(length, (x - a) * u + (y - b) * v));
      const px = a + u * along, py = b + v * along;
      const gap = Math.hypot(px - x, py - y);
      if (gap > best) continue;
      best = gap;
      const run = entering ? -120 : 120;
      nearest = { road: edges[at + 1], level: edges[at + 2], start: [px, py], end: [px + run * u - 48 * v, py + run * v + 48 * u] };
    }
  });
  return nearest;
}

export function setupHighways(context: ToolContext, drawing: Drawing, layouts: LayoutTool, slipIndex: number, changed: () => void) {
  const { sim, input, view, scene, reach, showPreview, report, showChips } = context;
  const { preview, map } = scene;
  const bar = find('#placement');
  const inset = element('canvas', { width: 112, height: 112, ariaHidden: 'true' });
  const status = find('#placement-status');
  const build = find<HTMLButtonElement>('#confirm-placement');
  const rotate = find<HTMLSelectElement>('#rotate-interchange');
  const exit = find<HTMLButtonElement>('#exit-ramp');
  const entrance = find<HTMLButtonElement>('#entrance-ramp');
  const slip = choices('road-type')[slipIndex];
  let ramp: Ramp | undefined;
  let crossing: Crossing | undefined;
  let radius = 0;

  function reset() {
    ramp = crossing = undefined;
    bar.hidden = true;
    inset.remove();
    exit.ariaPressed = entrance.ariaPressed = 'false';
  }

  function cancel() {
    if (!ramp && !crossing) return false;
    reset();
    showPreview();
    return true;
  }
  find('#cancel-placement').onclick = cancel;
  rotate.onchange = () => {
    if (crossing) crossing[2] += Number(rotate.value) * Math.PI / 180;
    rotate.value = '0';
    showPreview();
  };

  function offer(text: string, allowed: boolean, turn = false) {
    bar.hidden = false;
    setText(status, text);
    build.disabled = !allowed;
    rotate.hidden = !turn;
  }

  function begin(entering: boolean, road?: number, point?: XY) {
    reset();
    if (slip.disabled) return;
    sim.road_stop();
    ramp = { entering, reach: reach() };
    (entering ? entrance : exit).ariaPressed = 'true';
    if (point) pick(point, road);
    showPreview();
  }

  function pick(point: XY, road?: number) {
    if (!ramp) return;
    if (ramp.site) ramp.site.end = point;
    else {
      const site = nearest(sim.ramp_edges(), point, reach(), ramp.entering, road);
      if (!site) return report('Choose a highlighted edge away from slopes and junctions', 'refused');
      ramp.site = site;
    }
    ramp.reach = reach();
  }

  function drawEdges(edges: Float32Array, dx: number, dy: number) {
    const pixel = 1 / map.scale.x;
    eachLine(edges, 2, (from, to, at) => {
      const level = edges[at + 2];
      const line = edges.slice(from, to).map((n, i) => n + level * (i % 2 ? dy : dx));
      polyline(preview, line);
      preview.stroke({ color: 0x14bd91, width: 4 * pixel });
      drawArrows(preview, [line.length / 2, ...line], INK, 1);
    });
  }

  function showRamp() {
    if (!ramp) return;
    const { entering, site } = ramp;
    const edges = sim.ramp_edges();
    const [dx, dy] = view.projection.ground(0, -scene.elevation * view.projection.rise);
    drawEdges(edges, dx, dy);
    const point = input.point && !input.press?.pans ? view.toMap(input.point) : null;
    const proposal = site ?? (point && nearest(edges, scene.pickRoad(point, view.projection), reach(), entering));
    const name = entering ? 'Entrance' : 'Exit';
    if (!proposal) {
      offer(name + (edges.length ? ' · Choose a highlighted edge away from junctions' : ' · Build a level motorway or expressway first'), false);
      return;
    }
    const { start: pin, level, road } = proposal;
    const tip = site && input.press && point ? scene.pickRoad(point, view.projection) : proposal.end;
    const radius = site && !input.press ? ramp.reach : reach();
    sim.guided_ramp(road, new Float32Array([...pin, ...tip]), radius, entering, false);
    const allowed = sim.preview_buildable();
    const color = allowed ? BUILDABLE : REFUSED;
    const lanes = sim.preview_slips();
    const heights = sim.preview_heights();
    eachLine(lanes, 3, (from, to, at) => {
      const stripLevel = heights[lanes[at + 1] ? heights.length - 1 : 0] ?? level;
      const strip = lanes.subarray(from, to).map((n, i) => n + stripLevel * (i % 2 ? dy : dx));
      drawing.drawGhost(strip, lane_width(), color);
    });
    drawing.drawMark(preview, pin[0] + level * dx, pin[1] + level * dy, 5, color, false);
    const line = sim.preview_line().map((n, i) => n + heights[i >> 1] * (i % 2 ? dy : dx));
    if (line.length >= 4) {
      drawing.drawGhost(line, lane_width(), color);
      // At town scale the lane arrows shrink to a few pixels. Keep one
      // chevron legible midway along the ramp, always in traffic order.
      const pixel = 1 / map.scale.x;
      if (pixel < 0.5) drawArrows(preview, [line.length / 2, ...line], INK, 1);
      else if (lengthOf(line) > 20 * pixel) {
        walk(line, lengthOf(line) / 2, Infinity, (x, y, dx, dy) => {
          for (const [width, color] of [[5, INK], [2.5, 0xffffff]]) {
            preview.moveTo(x - (3 * dx + 5 * dy) * pixel, y - (3 * dy - 5 * dx) * pixel);
            preview.lineTo(x + 3 * dx * pixel, y + 3 * dy * pixel);
            preview.lineTo(x - (3 * dx - 5 * dy) * pixel, y - (3 * dy + 5 * dx) * pixel);
            preview.stroke({ color, width: width * pixel, join: 'round', cap: 'round' });
          }
        });
      }
      const i = entering ? 0 : line.length - 2;
      drawing.drawMark(preview, line[i], line[i + 1], 5, color, true);
    }
    drawing.drawRoom();
    const connected = sim.preview_marks()[entering ? 2 : 5];
    const label = entering ? 'Acceleration lane' : 'Deceleration lane';
    const deck = heights[entering ? 0 : heights.length - 1];
    const target = deck ? `Level ${deck}` : 'Ground';
    const parts = [label, connected ? `Connected · ${target}` : 'Open end · Pick a road to connect'];
    const effects = sim.preview_note().split(' · ').filter(part => /noisy|moved back/.test(part));
    parts.push(...effects);
    if (!site) parts.unshift('Select this edge');
    offer(allowed ? priced(sim, parts, sim.preview_cost()).join(' · ') : correction(sim.preview_note()), allowed && !!site && !input.press);
  }

  function stage(site: Crossing) {
    crossing = site;
    radius = reach();
    showPreview();
  }

  function showCrossing(site?: Crossing) {
    const location = crossing && (!input.press || input.press.pans) ? crossing : site;
    if (!location) return;
    const [chips, refused] = layouts.preview(preview, chosen('layout'), ...location, location === crossing ? radius : reach(), 1 / map.scale.x);
    drawing.showSolidLayout(false, blockedRoads(sim.interchange_conflicts()));
    if (crossing) {
      if (!inset.isConnected) bar.prepend(inset);
      overview(inset, sim);
      offer(chips.join(' · '), !refused && !input.press, !sim.interchange_aligned());
    } else showChips(chips, refused, 0, preview.getLocalBounds().width * map.scale.x / 2 + 12);
  }

  build.onclick = () => {
    if (input.press || build.disabled) return;
    if (ramp?.site) {
      const { road, start, end } = ramp.site;
      const built = sim.guided_ramp(road, new Float32Array([...start, ...end]), ramp.reach, ramp.entering, true);
      if (!built) return showPreview();
      report(ramp.entering ? 'Entrance built' : 'Exit built', 'roadBuilt');
    } else if (!crossing || !layouts.click(chosen('layout'), ...crossing, radius)) return showPreview();
    reset();
    input.clearPoint();
    changed();
  };

  return {
    reset, cancel, begin, pick, showRamp, showCrossing, stage,
    get ramp() { return !!ramp; },
    get angle() { return crossing?.[2] ?? 0; },
    get staged() { return !!crossing; },
    refresh() {
      exit.hidden = entrance.hidden = slip.disabled;
    },
  };
}
