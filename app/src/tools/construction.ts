import { lane_width, model_reach, pavement } from '../pkg/sim_wasm.js';
import { announce } from '../dom';
import { play } from '../sound';
import { BUILDABLE, INK, REFUSED, mix } from '../theme';
import type { Point, Press } from '../input/pointer';
import type { Report } from '../inspection/building-panel';
import { chosen } from './choices';
import type { Drawing, ToolContext } from './context';

export function setupConstruction(
  context: ToolContext, drawFootprint: Drawing['drawFootprint'],
  showDeck: () => void, showHistory: () => void, putDown: () => void,
) {
  const { sim, scene: { preview, map }, view: { toMap }, catalogue, input, showChips } = context;
  const roadWidth = 2 * lane_width();

  function showBuilding(x: number, y: number, moving: Pick<Report, 'id' | 'model'> | null) {
    const { press } = input;
    const pixel = 1 / map.scale.x;
    const model = moving?.model ?? chosen('model');
    const { name, facts } = catalogue[model];
    // A row is going up: what stands in its way is no news.
    if (press?.placing && press.dragged) return showChips([name, `${press.placed} put up`]);
    const site = moving ? sim.move_preview(moving.id, x, y) : sim.build_preview(x, y, model);
    const width = site[3] ?? catalogue[model].width;
    const depth = site[4] ?? catalogue[model].depth;
    const [siteX, siteY, facing] = site.length > 0 ? site : [x, y, Math.PI / 2];
    const buildable = site[5] === 1;
    const color = buildable ? BUILDABLE : REFUSED;
    // How far what it does reaches.
    const reaches = model_reach(model);
    if (reaches > 0 && site.length > 0) {
      preview.circle(siteX, siteY, reaches);
      preview.fill({ color, alpha: 0.08 }).stroke({ width: 2 * pixel, color: mix(color, INK, 0.3) });
    }
    drawFootprint(siteX, siteY, facing, width, depth, color, pixel);
    if (site.length > 0) {
      // Its drive, from its front to the road.
      const [frontX, frontY] = [Math.cos(facing), Math.sin(facing)];
      const [from, to] = [depth / 2, depth / 2 + pavement() + roadWidth / 4];
      preview.moveTo(siteX + frontX * from, siteY + frontY * from);
      preview.lineTo(siteX + frontX * to, siteY + frontY * to);
      preview.stroke({ width: 4 * pixel, color: mix(color, INK, 0.45), cap: 'round' });
    }
    if (moving && buildable) return showChips([`Move ${name}`, 'Free']);
    return buildable ? showChips([name, ...facts]) : showChips([sim.build_note()], true);
  }

  /** Puts up the model chosen beside the road nearest a place in the window,
   *  if it can stand there. */
  function placeBuilding(press: Press, place: Point) {
    const [x, y] = toMap(place);
    const model = chosen('model');
    if (sim.build_place(x, y, model)) {
      press.placed += 1;
      // The bigger the building, the deeper its knock.
      const { width, depth } = catalogue[model];
      play('place', { x: place.x, rate: Math.min(1.2, Math.max(0.75, 14 / Math.sqrt(width * depth))) });
      if (sim.deck_enabled()) showDeck();
    } else if (!press.dragged) {
      // A row skips the places with no room without a word.
      play('refused', { x: place.x });
    }
  }

  /** Ends the stroke of building: what went up can be undone as one. */
  function endBuildStroke(placed: number) {
    if (sim.build_end()) {
      const { name } = catalogue[chosen('model')];
      announce(placed === 1 ? `${name} built` : `${placed} buildings built`);
    }
    showHistory();
    // With the model's stack used up, the tool is put down: the player picks
    // the next building from the deck.
    if (sim.deck_enabled() && (sim.deck_counts()[chosen('model')] ?? 0) === 0) putDown();
  }

  return { showBuilding, placeBuilding, endBuildStroke };
}
