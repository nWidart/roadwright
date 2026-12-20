import type { setupEditPreview } from './edit-preview';
import type { RoadPick } from './road-actions';
import { play } from '../sound';
import { BUILDABLE } from '../theme';
import type { Point, Press } from '../input/pointer';
import { checked, choices, chosen, roadMode } from './choices';
import { find } from '../dom';
import { correction } from './preview';
import { RoadStroke } from './road-stroke';
import { Grid } from './grid';
import type { ToolContext, Drawing, Toolbar } from './context';

export function setupRoads(
  context: ToolContext, drawing: Drawing, roadSpeed: Toolbar['roadSpeed'],
  assisted: () => boolean, edits: ReturnType<typeof setupEditPreview>,
) {
  const { sim, view: { toMap }, scene: { preview }, input, showPreview, showChips, reach, report } = context;
  const { drawGhost, drawMark, showRoad, showLayout, showAddLane, showGrid } = drawing;
  let reshapeFrom: [number, number, number] | null = null;
  const grid = new Grid();
  const smooth = find('#smooth-taps');
  smooth.onclick = () => {
    smooth.ariaPressed = String(smooth.ariaPressed !== 'true');
    showPreview();
  };
  let stroke: RoadStroke | undefined;
  let bending = false;

  function beginStroke(press: Press) {
    stroke = new RoadStroke(toMap(press), context.scene.map.scale.x);
  }

  function endStroke() {
    stroke = undefined;
    bending = false;
    sim.clear_street_corner();
  }

  function trace(press: Press, point: Point) {
    if (!stroke) return;
    stroke.move(toMap(point));
    if (!sim.road_drawing() && stroke.direct) {
      roadClick(press);
      press.startedRoad = true;
    }
  }

  function straight(x: number, y: number, press?: Press | null) {
    sim.clear_street_corner();
    bending = false;
    if (input.held.shift) return true;
    if (sim.road_hold() || chosen('road-group') === 2) return false;
    if (stroke && press?.dragged) {
      const pin = sim.street_pin();
      if (!pin.length) return false;
      const corner = stroke.corner([pin[0], pin[1]], press.startedRoad);
      if (corner) {
        sim.street_corner(...corner);
        bending = true;
        return true;
      }
    }
    if (press?.dragged || !(press?.touch || input.target)) return false;
    if (checked('road-type').parentElement!.dataset.name === 'Slip road') return false;
    return smooth.ariaPressed !== 'true' || sim.straight_tap(x, y, reach(), assisted(), roadSpeed());
  }

  /** Where on the map the lane being added starts, once clicked. */
  let laneFrom: [number, number] | null = null;

  function nextStep() {
    if (reshapeFrom) return 'Choose the new position';
    if (laneFrom) return 'Choose where the lane ends, then review and apply';
    return '';
  }

  function reset() {
    endStroke();
    reshapeFrom = null;
    grid.reset();
    laneFrom = null;
  }

  /** Cancel the current pick, grid step or road. */
  function back(): boolean {
    if (reshapeFrom) reshapeFrom = null;
    else if (sim.road_drawing()) sim.road_stop();
    else if (!grid.back()) {
      if (!laneFrom) return false;
      laneFrom = null;
    }
    showPreview();
    return true;
  }

  // Keep the ring and its approaches available for ordinary drawing.
  function roundaboutSlips(x: number, y: number) {
    return assisted() && !input.held.shift && sim.roundabout_slips_preview(x, y, roadSpeed());
  }

  function previewRoad(x: number, y: number, flipped: boolean, screenX: number) {
    const { press } = input;
    const mode = roadMode();
    if (mode === 'parallel' || (mode === 'reshape' && !reshapeFrom)) {
      [x, y] = context.scene.pickRoad([x, y], context.view.projection);
    }
    if (mode === 'reshape') {
      if (!reshapeFrom) {
        const pick = sim.reshape_pick(x, y, reach());
        if (!pick.length) return showChips([sim.preview_note()], !sim.preview_prompt());
        for (const road of pick.subarray(3)) drawGhost(sim.road_line(road), sim.road_width(road), BUILDABLE);
        drawMark(preview, pick[0], pick[1], 5, BUILDABLE, true);
        return showChips([pick[2] ? 'Move junction' : 'Bend road', 'Click or drag']);
      }
      const [a, b, radius] = reshapeFrom;
      sim.reshape_preview(a, b, x, y, radius);
      drawMark(preview, a, b, 5, BUILDABLE, true);
      return showLayout(sim.preview_note(), true);
    }
    if (mode === 'buslane') {
      const path = press?.path ?? context.scene.pickRoad([x, y], context.view.projection);
      return drawing.showBusLane(sim.bus_lane_preview(new Float32Array(path), reach()));
    }
    if (mode === 'upgrade') return showUpgrade(press?.path ?? [x, y]);
    if (mode === 'addlane') return showAddLane(...context.scene.pickRoad([x, y], context.view.projection), laneFrom, reach());
    if (mode === 'parallel') {
      sim.parallel_preview(x, y, chosen('spacing'), roadSpeed());
      if (!sim.preview_lines().length) return showChips([sim.preview_note()], !sim.preview_prompt());
      return showLayout('');
    }
    if (mode === 'grid') return showGrid(grid, x, y, reach(), assisted(), roadSpeed());

    [x, y] = roadPoint([x, y]);
    if (roundaboutSlips(x, y)) return drawing.showRoundaboutSlips();
    sim.road_preview(x, y, reach(), assisted(), straight(x, y, press), roadSpeed());
    return showRoad(flipped, screenX, !!input.target, bending);
  }

  /** Shows the roads that the pointer went over through `path` as the kind
   *  chosen, how their lanes change or what is wrong, and the buildings in
   *  their way. */
  function showUpgrade(path: number[]) {
    sim.upgrade_preview(new Float32Array(path), reach(), roadSpeed());
    showLayout(sim.preview_note() || 'Click or drag along roads to change them', true);
  }

  /** Changes the roads that the pointer went over through `path`. */
  function upgradeBuild(path: number[]) {
    const built = sim.upgrade_build(new Float32Array(path), reach(), roadSpeed());
    report(built ? 'Roads changed' : sim.preview_note(), built ? 'upgrade' : 'refused');
  }

  /** The first click starts the lane. The second asks to confirm the stretch. */
  function addLaneClick(pointer: Point) {
    const [x, y] = context.scene.pickRoad(toMap(pointer), context.view.projection);
    const bus = chosen('extra-lane') === 1;
    if (!laneFrom) {
      if (sim.add_lane_preview(x, y, x, y, reach(), bus).length < 7) {
        report(sim.preview_note(), 'refused');
        return;
      }
      laneFrom = [x, y];
      play('roadStart', { x: pointer.x });
      return;
    }
    const from = laneFrom;
    const radius = reach();
    edits.confirm(bus ? 'Add bus lane' : 'Add lane', () => {
      drawing.showAddLane(x, y, from, radius);
      const plan = edits.current();
      // The bus lane note already lists the buildings affected.
      if (!bus && !plan[1]) {
        const effects = sim.preview_buildings().filter((_, i) => i % 6 === 5);
        for (const [kind, label] of [[0, 'moved back'], [2, 'made noisy']] as const) {
          const count = effects.filter(effect => effect === kind).length;
          if (count) plan[0].push(`${count} building${count === 1 ? '' : 's'} ${label}`);
        }
      }
      return plan;
    }, () => {
      const done = sim.add_lane_build(...from, x, y, radius, bus);
      if (done) {
        laneFrom = null;
        report(done, 'upgrade');
      }
      return !!done;
    });
  }

  function fromInspector(mode: 'addlane' | 'reshape', point: RoadPick) {
    if (mode === 'reshape') reshapeFrom = point;
    else laneFrom = [point[0], point[1]];
    report(nextStep(), 'roadStart');
    showPreview();
  }

  /** Pick a visible deck at the start. Ground roads can still pass under it. */
  function roadPoint(point: [number, number]): [number, number] {
    return sim.road_drawing() && sim.road_level() === 0 ? point : context.scene.pickRoad(point, context.view.projection);
  }

  function roadClick(pointer: Point, press?: Press): boolean {
    const [x, y] = roadPoint(toMap(pointer));
    const wasDrawing = sim.road_drawing();
    const built = sim.road_click(x, y, reach(), assisted(), straight(x, y, press), roadSpeed());
    // A road started on a raised end carries on at its level.
    const level = choices('road-level')[sim.road_level()];
    if (level) level.checked = true;
    if (built) report('Road built', 'roadBuilt');
    // Read the reason out only when the click was an attempt to build.
    else if (wasDrawing) report(correction(sim.preview_note()), 'refused');
    else if (sim.road_drawing()) play('roadStart', { x: pointer.x });
    return built;
  }

  /** Builds the road beside the one the pointer is near. */
  function parallelBuild(pointer: Point) {
    const [x, y] = context.scene.pickRoad(toMap(pointer), context.view.projection);
    const built = sim.parallel_build(x, y, chosen('spacing'), roadSpeed());
    report(built ? 'Road built' : sim.preview_note(), built ? 'roadBuilt' : 'refused');
  }

  function gridClick(pointer: Point) {
    const [mx, my] = toMap(pointer);
    if (!grid.origin || !grid.axis) {
      if (grid.start(mx, my, assisted())) play('roadStart', { x: pointer.x });
    } else {
      const built = sim.grid_axis_build(
        grid.origin[0],
        grid.origin[1],
        grid.axis[0],
        grid.axis[1],
        mx,
        my,
        chosen('grid-density'),
        reach(),
        assisted(),
        roadSpeed(),
      );
      report(built ? 'Grid built' : sim.preview_note(), built ? 'roadBuilt' : 'refused');
      if (built) grid.reset();
    }
  }

  function reshapeClick(pointer: Point) {
    const point = toMap(pointer);
    const [x, y] = reshapeFrom ? point : context.scene.pickRoad(point, context.view.projection);
    if (!reshapeFrom) {
      if (sim.reshape_pick(x, y, reach()).length) reshapeFrom = [x, y, reach()];
      else report(sim.preview_note(), 'refused');
    } else {
      const [a, b, radius] = reshapeFrom;
      if (sim.reshape_build(a, b, x, y, radius)) {
        reshapeFrom = null;
        report('Road reshaped', 'upgrade');
      } else report(sim.preview_note(), 'refused');
    }
  }

  function beginDrag(press: Press) {
    if (roadMode() === 'reshape' && !reshapeFrom) {
      reshapeClick(press);
      press.picked = !!reshapeFrom;
    } else if (roadMode() === 'addlane' && !laneFrom) {
      addLaneClick(press);
      press.picked = !!laneFrom;
    }
  }

  function release(press: Press) {
    const { dragged, path, startedRoad, roundabout } = press;
    const pointer = input.point;
    if (!pointer) return;
    const mode = roadMode();
    if (mode === 'grid') {
      gridClick(pointer);
    } else if (path && mode === 'buslane') {
      const built = sim.bus_lane_build(new Float32Array(path), reach());
      report(built ? 'Bus lane changed' : sim.preview_note(), built ? 'upgrade' : 'refused');
    } else if (path) {
      upgradeBuild(path);
    } else if (mode === 'reshape') {
      if (!dragged || reshapeFrom) reshapeClick(pointer);
    } else if (mode === 'addlane') {
      if (!dragged || laneFrom) addLaneClick(pointer);
    } else if (mode === 'parallel') {
      parallelBuild(pointer);
    } else if (roundabout) {
      if (dragged) return;
      const [x, y] = toMap(pointer);
      if (!assisted() || input.held.shift) return;
      const built = sim.roundabout_slips_build(x, y, roadSpeed());
      report(built ? 'Roundabout slip roads built' : sim.preview_note(), built ? 'roadBuilt' : 'refused');
    } else {
      const [x, y] = toMap(pointer);
      const [a, b] = toMap(press);
      if (startedRoad && Math.hypot(x - a, y - b) * context.scene.map.scale.x < 14) {
        sim.road_stop();
      } else {
        const first = !sim.road_drawing();
        if (roadClick(pointer, press) && startedRoad) sim.road_stop();
        if (first) input.clearPoint();
      }
      endStroke();
    }
  }

  function needsConfirmation() {
    return roadMode() === 'parallel' || (roadMode() === 'grid' && grid.axis !== null);
  }

  return { nextStep, fromInspector, reset, beginDrag, back, previewRoad, beginStroke, endStroke, trace, roundaboutSlips, needsConfirmation, release };
}
