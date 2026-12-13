import { play } from '../sound';
import { BUILDABLE } from '../theme';
import type { Point, Press } from '../input/pointer';
import { choices, chosen, roadMode } from './choices';
import { Grid } from './grid';
import type { ToolContext, Drawing, Toolbar } from './context';

export function setupRoads(
  context: ToolContext, drawing: Drawing, roadSpeed: Toolbar['roadSpeed'],
  assisted: () => boolean,
) {
  const { sim, view: { toMap }, scene: { preview }, input, showPreview, showChips, reach, report } = context;
  const { drawGhost, drawMark, showRoad, showLayout, showAddLane, showGrid } = drawing;
  let reshapeFrom: [number, number, number] | null = null;
  const grid = new Grid();

  /** Where on the map the lane being added starts, once clicked. */
  let laneFrom: [number, number] | null = null;

  function reset() {
    reshapeFrom = null;
    grid.reset();
    laneFrom = null;
  }

  /** Undo just the last part of the road being drawn, if there is one. */
  function back(): boolean {
    if (reshapeFrom) reshapeFrom = null;
    else if (sim.road_drawing()) {
      sim.road_stop();
      return true;
    } else if (!grid.back()) {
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
    const { press, held } = input;
    const mode = roadMode();
    if (mode === 'reshape') {
      if (!reshapeFrom) {
        const road = sim.road_at(x, y, reach());
        if (road < 0) return showChips(['Point at a road or junction']);
        drawGhost(sim.road_line(road), sim.road_width(road), BUILDABLE);
        return showChips(['Click to pick a road or junction']);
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
      return showLayout('Point beside a road');
    }
    if (mode === 'grid') return showGrid(grid, x, y, reach(), assisted(), roadSpeed());

    if (roundaboutSlips(x, y)) return drawing.showRoundaboutSlips();
    sim.road_preview(x, y, reach(), assisted(), held.shift, roadSpeed());
    return showRoad(flipped, screenX, !!input.target);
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

  /** The first click starts the lane beside the road at the pointer; the
   *  second adds it from there to the pointer. */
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
    const done = sim.add_lane_build(laneFrom[0], laneFrom[1], x, y, reach(), bus);
    report(done ?? sim.preview_note(), done ? 'upgrade' : 'refused');
    if (done) laneFrom = null;
  }

  /** One click of the road tool at the pointer. Returns whether it built. */
  function roadClick(pointer: Point): boolean {
    const [x, y] = toMap(pointer);
    const wasDrawing = sim.road_drawing();
    const built = sim.road_click(x, y, reach(), assisted(), input.held.shift, roadSpeed());
    // A road started on a raised end carries on at its level.
    const level = choices('road-level')[sim.road_level()];
    if (level) level.checked = true;
    if (built) report('Road built', 'roadBuilt');
    // Read the reason out only when the click was an attempt to build.
    else if (wasDrawing) report(sim.preview_note(), 'refused');
    else if (sim.road_drawing()) play('roadStart', { x: pointer.x });
    return built;
  }

  /** Builds the road beside the one the pointer is near. */
  function parallelBuild(pointer: Point) {
    const [x, y] = toMap(pointer);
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
    const [x, y] = toMap(pointer);
    if (!reshapeFrom) {
      if (sim.road_at(x, y, reach()) >= 0) reshapeFrom = [x, y, reach()];
      else report('Choose a ground road or junction.', 'refused');
    } else {
      const [a, b, radius] = reshapeFrom;
      if (sim.reshape_build(a, b, x, y, radius)) {
        reshapeFrom = null;
        report('Road reshaped', 'upgrade');
      } else report(sim.preview_note(), 'refused');
    }
  }

  function release({ dragged, path, startedRoad, roundabout }: Press) {
    const pointer = input.point;
    if (!pointer) return;
    const mode = roadMode();
    if (mode === 'grid') {
      if (!dragged) gridClick(pointer);
    } else if (path && mode === 'buslane') {
      const built = sim.bus_lane_build(new Float32Array(path), reach());
      report(built ? 'Bus lane changed' : sim.preview_note(), built ? 'upgrade' : 'refused');
    } else if (path) {
      upgradeBuild(path);
    } else if (mode === 'reshape') {
      if (!dragged) reshapeClick(pointer);
    } else if (mode === 'addlane') {
      if (!dragged) addLaneClick(pointer);
    } else if (mode === 'parallel') {
      if (!dragged) parallelBuild(pointer);
    } else if (roundabout) {
      const [x, y] = toMap(pointer);
      if (dragged || !assisted() || input.held.shift) return;
      const built = sim.roundabout_slips_build(x, y, roadSpeed());
      report(built ? 'Roundabout slip roads built' : sim.preview_note(), built ? 'roadBuilt' : 'refused');
    } else if (!startedRoad) {
      roadClick(pointer);
    } else if (dragged && roadClick(pointer)) {
      // Pressed, dragged and let go: one stroke, one road.
      sim.road_stop();
    }
  }

  return { reset, back, previewRoad, roadClick, roundaboutSlips, release };
}
