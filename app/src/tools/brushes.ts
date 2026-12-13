import { KERB, drawRoad, eachLine, lengthOf, polyline } from '../map/draw';
import { priced } from '../progress/pay';
import { INK, REFUSED, mix } from '../theme';
import type { Press } from '../input/pointer';
import { BULLDOZE_MODES } from './toolbar';
import { chosen } from './choices';
import type { Drawing, ToolContext } from './context';

/** The radius of the Clear brush, m: a crossroads at a time. */
const CLEAR_RADIUS = 18;

/** The radius of the bulldozer's brush, m, or 0 if it takes whole pieces. */
export function brushRadius(): number {
  return BULLDOZE_MODES[chosen('bulldoze-mode')].radius;
}

/** The colours of road that the bulldozer would take away: its kerb and
 *  its surface. */
const DOOMED = [mix(REFUSED, INK, 0.45), mix(REFUSED, 0xffffff, 0.3)] as const;

export function setupBrushes(context: ToolContext, drawFootprint: Drawing['drawFootprint']) {
  const { sim, scene: { map, preview }, view: { toMap }, input, catalogue, showChips, reach, report } = context;
  /** The piece of road the bulldozer is over, or -1, and whether it is over
   *  a building instead. */
  let doomedRoad = -1;
  let doomedBuilding = false;

  function reset() {
    doomedRoad = -1;
    doomedBuilding = false;
  }

  /** Shows the brush of `radius` m at x, y, and the roads that a stroke of
   *  it along `stroke`, x, y pairs, would take away. */
  function showBrush(stroke: number[], radius: number, x: number, y: number) {
    const shown = sim.brush_preview(new Float32Array(stroke), radius);
    const stretches = shown.subarray(1);
    let length = 0;
    eachLine(stretches, 1, (from, to) => (length += lengthOf(stretches.subarray(from, to))));
    // Square at the ends, as the cuts will be, and every kerb under every
    // surface, as where roads meet.
    for (const [extra, color] of [[2 * KERB, DOOMED[0]], [0, DOOMED[1]]]) {
      eachLine(stretches, 1, (from, to) => {
        polyline(preview, stretches, from, to);
        preview.stroke({ width: stretches[from - 1] + extra, color });
      });
    }
    drawBrushTip(x, y, radius);
    if (length === 0) return showChips([]);
    return showChips(priced(sim, [`Remove ${Math.max(1, Math.round(length))} m of road`], -shown[0]), true);
  }

  /** The tip of a brush of `radius` m at x, y, never smaller on screen than
   *  a fingertip's dot. */
  function drawBrushTip(x: number, y: number, radius: number) {
    const pixel = 1 / map.scale.x;
    const tip = Math.max(radius, 3 * pixel);
    preview.circle(x, y, tip).stroke({ width: 4 * pixel, color: INK, alpha: 0.5 });
    preview.circle(x, y, tip).stroke({ width: 2 * pixel, color: 0xffffff });
  }

  /** Shows the Clear brush at x, y, and rings the cars and trucks under it.
   *  A stroke takes them as it goes. */
  function showClearBrush(x: number, y: number) {
    const pixel = 1 / map.scale.x;
    // While a stroke is down, what is under the tip has just gone.
    const under = input.press ? [] : sim.clear_brush_preview(new Float32Array([x, y]), CLEAR_RADIUS);
    for (let at = 0; at < under.length; at += 2) {
      preview.circle(under[at], under[at + 1], Math.max(3, 6 * pixel)).stroke({ width: 2.5 * pixel, color: REFUSED });
    }
    drawBrushTip(x, y, CLEAR_RADIUS);
    const count = under.length / 2;
    return showChips(count === 0 ? [] : [`Clear ${count} ${count === 1 ? 'vehicle' : 'vehicles'}`], count > 0);
  }

  /** Takes the cars and trucks under the Clear brush along `stroke`, x, y
   *  pairs, off the road, and counts them in the press. */
  function clearUnder(stroke: number[]) {
    const cleared = sim.clear_brush(new Float32Array(stroke), CLEAR_RADIUS);
    if (input.press) input.press.cleared += cleared;
  }

  function showBulldozer(x: number, y: number) {
    const { press } = input;
    const pixel = 1 / map.scale.x;
    // A click takes a building, but a stroke of the brush that starts on
    // one takes only roads.
    const plot = !press?.dragged && context.scene.pickPlot([x, y], context.view.projection);
    const building = press?.dragged ? [] : plot ? sim.building_at(...plot) : sim.building_at(x, y);
    if (building.length > 0) {
      doomedBuilding = true;
      const [siteX, siteY, facing, width, depth, model] = building;
      drawFootprint(siteX, siteY, facing, width, depth, REFUSED, pixel);
      return showChips([`Remove ${catalogue[model].name}`], true);
    }
    const radius = brushRadius();
    if (radius > 0) return showBrush(press?.path ?? [x, y], radius, x, y);
    doomedRoad = sim.road_at(x, y, reach());
    if (doomedRoad < 0) return showChips([]);
    const line = sim.road_line(doomedRoad);
    drawRoad(preview, line, sim.road_width(doomedRoad), ...DOOMED);
    return showChips(priced(sim, [`Remove ${Math.round(lengthOf(line))} m of road`], -sim.demolish_gives(doomedRoad)), true);
  }

  function demolish({ dragged, path }: Press) {
    const pointer = input.point;
    if (!dragged && doomedBuilding && pointer) {
      const ground = toMap(pointer);
      const [x, y] = context.scene.pickPlot(ground, context.view.projection) ?? ground;
      const name = catalogue[sim.building_at(x, y)[5]]?.name;
      if (sim.demolish_building(x, y)) report(`${name} removed`, 'demolish');
    } else if (!dragged && doomedRoad >= 0) {
      sim.demolish(doomedRoad);
      report('Road removed', 'demolish');
    } else if (path && sim.brush(new Float32Array(path), brushRadius())) {
      report('Road removed', 'demolish');
    }
  }

  function finishClear({ cleared }: Press) {
    if (cleared > 0) report(`${cleared} ${cleared === 1 ? 'vehicle' : 'vehicles'} cleared`, 'demolish');
  }

  return { reset, showBulldozer, showClearBrush, clearUnder, demolish, finishClear };
}
