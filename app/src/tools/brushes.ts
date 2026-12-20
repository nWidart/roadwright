import { KERB, drawRoad, eachLine, lengthOf, polyline } from '../map/draw';
import { priced } from '../progress/pay';
import { INK, REFUSED, mix } from '../theme';
import type { setupEditPreview } from './edit-preview';
import type { Press } from '../input/pointer';
import { bulldozeMode } from './toolbar';
import type { Drawing, ToolContext } from './context';

/** The colours of road that the bulldozer would take away: its kerb and
 *  its surface. */
const DOOMED = [mix(REFUSED, INK, 0.45), mix(REFUSED, 0xffffff, 0.3)] as const;

export function removalChips(sim: ToolContext['sim'], label: string, refund: number, lost: number) {
  const chips = refund ? priced(sim, [label], -refund) : [label, 'No refund'];
  if (lost) chips.push(`${lost} ${lost === 1 ? 'building' : 'buildings'} will lose road access`);
  return chips;
}

export function setupBrushes(context: ToolContext, drawFootprint: Drawing['drawFootprint'],
  edits: ReturnType<typeof setupEditPreview>) {
  const { sim, scene: { map, preview }, input, catalogue, showChips, reach, report } = context;
  // Commit only the target shown in the preview.
  let revision = -1;
  let brushReady = false;
  let piece: { preview(): string[]; remove(): boolean } | null = null;

  function reset() {
    brushReady = false;
    piece = null;
  }

  /** Shows the brush of `radius` m at x, y, and the roads that a stroke of
   *  it along `stroke`, x, y pairs, would take away. */
  function showBrush(stroke: number[], radius: number, x: number, y: number) {
    const shown = sim.brush_preview(new Float32Array(stroke), radius);
    const stretches = shown.subarray(2);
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
    brushReady = true;
    return showChips(removalChips(sim, `Remove ${Math.max(1, Math.round(length))} m of road`, shown[0], shown[1]), true);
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
  function showClearBrush(x: number, y: number, radius: number) {
    const pixel = 1 / map.scale.x;
    // While a stroke is down, what is under the tip has just gone.
    const under = input.press ? [] : sim.clear_brush_preview(new Float32Array([x, y]), radius);
    for (let at = 0; at < under.length; at += 2) {
      preview.circle(under[at], under[at + 1], Math.max(3, 6 * pixel)).stroke({ width: 2.5 * pixel, color: REFUSED });
    }
    drawBrushTip(x, y, radius);
    const count = under.length / 2;
    return showChips(count === 0 ? [] : [`Clear ${count} ${count === 1 ? 'vehicle' : 'vehicles'}`], count > 0);
  }

  /** Takes the cars and trucks under the Clear brush along `stroke`, x, y
   *  pairs, off the road, and counts them in the press. */
  function clearUnder(stroke: number[]) {
    const cleared = sim.clear_brush(new Float32Array(stroke), bulldozeMode().radius);
    if (input.press) input.press.cleared += cleared;
  }

  function highlightBuilding([x, y, facing, width, depth]: Float32Array) {
    drawFootprint(x, y, facing, width, depth, REFUSED, 1 / map.scale.x);
  }

  function showBulldozer(x: number, y: number) {
    const { traffic, radius } = bulldozeMode();
    revision = sim.edit_revision();
    if (traffic) return showClearBrush(x, y, radius);
    const { press } = input;
    if (radius > 0 && press?.dragged) return showBrush(press.path!, radius, x, y);
    const plot = context.scene.pickPlot([x, y], context.view.projection);
    const building = plot ? sim.building_at(...plot) : sim.building_at(x, y);
    if (building.length > 0) {
      if (radius > 0) return showChips(['Choose Piece to remove a building']);
      const [bx, by] = building;
      const key = sim.building_key_at(bx, by);
      const name = catalogue[building[5]].name;
      piece = {
        preview() {
          highlightBuilding(building);
          return [`Remove ${name}`, 'Free'];
        },
        remove() {
          if (!key || sim.building_key_at(bx, by) !== key || !sim.demolish_building(bx, by)) return false;
          report(`${name} removed`, 'demolish');
          return true;
        },
      };
    } else {
      if (radius > 0) return showBrush(press?.path ?? [x, y], radius, x, y);
      const road = sim.road_at(x, y, reach());
      if (road < 0) return showChips([]);
      const line = sim.road_line(road);
      piece = {
        preview() {
          drawRoad(preview, line, sim.road_width(road), ...DOOMED);
          return removalChips(sim, sim.removes_auxiliary_lane(road) ? 'Remove ramp and auxiliary lane' : `Remove ${Math.round(lengthOf(line))} m of road`,
            sim.demolish_gives(road), sim.demolish_access_loss(road));
        },
        remove() {
          sim.demolish(road);
          report('Road removed', 'demolish');
          return true;
        },
      };
    }
    showChips(piece.preview(), true);
  }

  function demolish({ dragged, path, cleared, touch }: Press) {
    const { traffic, radius } = bulldozeMode();
    if (traffic) {
      if (cleared > 0) report(`${cleared} ${cleared === 1 ? 'vehicle' : 'vehicles'} cleared`, 'demolish');
      return;
    }
    if (revision !== sim.edit_revision()) return report('The map changed. Select again.', 'refused');
    if (!dragged && piece) {
      // A direct tap has no hover. Keep the exact plot or road under review.
      const target = piece;
      if (touch) edits.confirm('Bulldoze?', () => [target.preview(), false], target.remove);
      else if (!target.remove()) report('Building changed. Select it again.', 'refused');
    } else if (brushReady && path && sim.brush(new Float32Array(path), radius)) {
      report('Road removed', 'demolish');
    }
  }

  return { reset, highlightBuilding, showBulldozer, clearUnder, demolish };
}
