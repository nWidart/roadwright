import { lane_width, model_reach, pavement } from '../pkg/sim_wasm.js';
import { drawBuildingGhost, footprint } from '../map/buildings';
import { potential } from '../map/environment';
import { announce } from '../dom';
import { desktop } from '../desktop';
import { play } from '../sound';
import { BUILDABLE, INK, NOISY, POLLUTED, REFUSED, mix } from '../theme';
import type { Point, Press } from '../input/pointer';
import type { Report } from '../inspection/building-panel';
import { drawInfluences, outlook } from './influences';
import { chosen } from './choices';
import type { ToolContext } from './context';

export function setupConstruction(
  context: ToolContext,
  showDeck: () => void, showHistory: () => void, putDown: () => void,
) {
  const { sim, scene: { preview, map }, view: { toMap }, catalogue, input, showChips } = context;
  const roadWidth = 2 * lane_width();

  function canPlaceBuilding() {
    return !sim.deck_enabled() || sim.deck_counts()[chosen('model')] > 0;
  }

  function showBuilding(x: number, y: number, moving: Pick<Report, 'id' | 'model' | 'at'> | null) {
    if (!moving && desktop.matches && !canPlaceBuilding()) {
      showChips(['Choose another building from the deck']);
      return null;
    }
    const { press } = input;
    const pixel = 1 / map.scale.x;
    const model = moving?.model ?? chosen('model');
    const { name, facts } = catalogue[model];
    // A row is going up: what stands in its way is no news.
    if (press?.placing && press.dragged) {
      showChips([name, `${press.placed} put up`]);
      return null;
    }
    const site = moving ? sim.move_preview(moving.id, x, y) : sim.build_preview(x, y, model);
    const width = site[3] ?? catalogue[model].width;
    const depth = site[4] ?? catalogue[model].depth;
    const [siteX, siteY, facing] = site.length > 0 ? site : [x, y, Math.PI / 2];
    const buildable = site[5] === 1;
    const color = buildable ? BUILDABLE : REFUSED;
    const generated = sim.generated_play();
    if (generated && site.length) {
      context.scene.environment.proposal = { x: siteX, y: siteY, model, moving: moving?.at };
    } else {
      drawInfluences(preview, site, pixel);
    }
    // How far what it does reaches.
    const reaches = model_reach(model);
    if (!generated && reaches > 0 && site.length > 0) {
      preview.circle(siteX, siteY, reaches);
      preview.fill({ color, alpha: 0.08 }).stroke({ width: 2 * pixel, color: mix(color, INK, 0.3) });
    }
    const sidewalk = site.length ? pavement() : null;
    const ghost = context.view.projection.tilted && context.scene.ghost;
    const design = moving ? sim.moving_design(moving.id) : sim.next_design(model);
    let above = 0;
    if (ghost) {
      const key = [model, design, width, depth, sidewalk, color].join('/');
      const height = ghost.showPlot(key, siteX, siteY, facing, color, (ground, faces) => {
        const local = Float32Array.of(0, 0, 0, model, width, depth);
        drawBuildingGhost(ground, local, catalogue, sidewalk, buildable, faces, [design]);
      });
      above = height * context.view.projection.rise * map.scale.x;
    } else {
      const site = Float32Array.of(siteX, siteY, facing, model, width, depth);
      drawBuildingGhost(preview, site, catalogue, sidewalk, buildable, undefined, [design]);
    }
    const plot = footprint(siteX, siteY, facing, width, depth);
    preview.poly(plot).fill({ color, alpha: buildable ? 0.12 : 0.24 })
      .stroke({ width: 4 * pixel, color: INK, alpha: 0.8, join: 'round' });
    preview.poly(plot).stroke({ width: 2 * pixel, color, join: 'round' });
    if (sidewalk !== null) {
      // Its drive, from its front to the road.
      const [frontX, frontY] = [Math.cos(facing), Math.sin(facing)];
      const [from, to] = [depth / 2, depth / 2 + sidewalk + roadWidth / 4];
      preview.moveTo(siteX + frontX * from, siteY + frontY * from);
      preview.lineTo(siteX + frontX * to, siteY + frontY * to);
      preview.stroke({ width: 4 * pixel, color: mix(color, INK, 0.45), cap: 'round' });
    }
    // Keep the pointer text and nearby road labels off the snapped plot.
    const centre = map.toGlobal({ x: siteX, y: siteY });
    // Opposite corners are equally far from the centre.
    const a = map.toGlobal({ x: plot[0], y: plot[1] });
    const b = map.toGlobal({ x: plot[2], y: plot[3] });
    const halfWidth = Math.max(Math.abs(a.x - centre.x), Math.abs(b.x - centre.x));
    const halfHeight = Math.max(Math.abs(a.y - centre.y), Math.abs(b.y - centre.y));
    const bounds = new DOMRect(centre.x - halfWidth, centre.y - halfHeight - above, 2 * halfWidth, 2 * halfHeight + above);
    // In free build the toolbar already lists the facts about this model.
    const details = moving ? ['Free'] : sim.deck_enabled() ? facts : [];
    const chips = buildable
      ? [moving ? `Move ${name}` : name, ...outlook(site, generated), ...details]
      : [sim.build_note()];
    if (buildable && reaches > 0) {
      if (generated) {
        const spec = potential(model);
        for (const tone of ['noise', 'air'] as const) {
          const radius = spec?.[tone][1];
          if (!radius) continue;
          chips.splice(1, 0, { text: `Potential ${tone} · ${radius} m`, tone });
          const layer = context.scene.overlay;
          if ((layer === 'noise' || layer === 'air') && layer !== tone) continue;
          // Keep the limit visible even when the ghost covers most of the gradient.
          preview.circle(siteX, siteY, radius).stroke({
            width: 1.5 * pixel, color: tone === 'air' ? POLLUTED : NOISY, alpha: 0.9,
          });
        }
      }
      const homes = sim.homes_in_reach(siteX, siteY, model);
      if (homes) chips.splice(1, 0, { text: homes === 1 ? '1 home in range' : `${homes} homes in range`, tone: 'noise' });
    }
    showChips(chips, !buildable, 0, bounds);
    return bounds;
  }

  /** Puts up the model chosen beside the road nearest a place in the window,
   *  if it can stand there. */
  function placeBuilding(press: Press, place: Point) {
    if (!canPlaceBuilding()) return;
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
    if (!canPlaceBuilding() && (!desktop.matches || !sim.deck_counts().some(count => count > 0))) putDown();
  }

  return { canPlaceBuilding, showBuilding, placeBuilding, endBuildStroke };
}
