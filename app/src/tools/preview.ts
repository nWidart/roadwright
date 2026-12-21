import type { TownMap } from '../map/scene';
import { plannedRoad } from '../map/streets';
import { Faces } from '../map/solids';
import { lane_width, pavement } from '../pkg/sim_wasm.js';
import { drawBuildingGhost, footprint } from '../map/buildings';
import { PLAN, drawRoadPlans, roadStyle, spanHeights, surfaceLine, type RoadPlan } from '../map/road-plans';
import { backwards, dashes, eachLine, lengthOf, polyline, walk, type Points } from '../map/draw';
import { drawTurns } from '../map/lanes';
import { priced } from '../progress/pay';
import { play } from '../sound';
import { BUILDABLE, BUS_SIGN, INK, MEETS, NOISY, REFUSED, mix, roadColour } from '../theme';
import { drawArrows, drawBridges } from '../map/roads';
import { LEVEL_ITEMS } from './toolbar';
import { chosen } from './choices';
import type { Grid } from './grid';

/** Marks on a road being drawn, by the kind the simulation gives them. */
const MARKS = [
  { color: 0xffffff, radius: 5, filled: false }, // An end in open ground.
  { color: MEETS, radius: 9, filled: false }, // An end on a junction.
  { color: MEETS, radius: 6, filled: true }, // An end on a road.
  { color: 0xffffff, radius: 5, filled: true }, // A crossing: a new junction.
  { color: REFUSED, radius: 12, filled: false }, // Where the problem is.
];
/** What a road started at the pointer would start on, by the same kinds. */
const STARTS = ['Start a road here', 'Start at this junction', 'Start on this road'];

/** How far apart the marks along the edge of a road being drawn are, m, and
 *  how many of them to each longer one. */
const RULER = 10;
const RULER_LONG = 5;

/** Guide lines run on past the end of the road being drawn this far, px. */
const GUIDE_RUN_ON = 60;

export function roadPreview(
  town: TownMap,
  showChips: (chips: string[], refused?: boolean, level?: number, clearance?: number | DOMRect) => void,
  useRoadCursor: (free: boolean) => boolean,
) {
  const { sim, view, scene: { map, preview, guides } } = town;
  const ghostLayer = () => town.scene.elevation ? town.scene.ghost : null;

  function paintPlans(roads: RoadPlan[], paste = false) {
    const { roadPlans } = town.scene;
    const ghost = paste && view.projection.tilted ? town.scene.ghost : ghostLayer();
    const pixel = 1 / map.scale.x;
    if (!ghost) return drawRoadPlans(roadPlans, roads, lane_width(), pixel);
    const elevation = sim.level_height();
    const faces = new Faces();
    const setback = pavement();
    if (paste) drawBuildingGhost(preview, sim.paste_buildings(), town.catalogue, setback, sim.preview_buildable(), faces, sim.paste_designs());
    for (const road of roads) {
      plannedRoad(faces, surfaceLine(road), road.heights, elevation, road.width,
        road.sidewalk ?? (!road.strip && sim.road_tool_sidewalk(road.speed)), setback,
        road.color === REFUSED ? REFUSED : roadColour(road.speed));
    }
    const lift = view.projection.ground(0, -elevation * view.projection.rise);
    drawRoadPlans(roadPlans.map(() => preview), roads, lane_width(), pixel, lift, paste ? undefined : town.scene.planPaint);
    ghost.show(faces, roads[0]?.color ?? (sim.preview_buildable() ? PLAN : REFUSED), paste ? 0.48 : 0.13);
  }

  function paintLayout({ paste = false, blocked, lines = sim.preview_lines() }: {
    paste?: boolean; blocked?: Set<number>; lines?: Float32Array;
  } = {}) {
    const kinds = sim.preview_line_kinds(), levels = sim.preview_heights();
    const styles = sim.preview_road_styles(), sidewalks = sim.preview_sidewalks();
    const color = sim.preview_buildable() ? PLAN : blocked?.size ? 0x9fc8df : REFUSED;
    const roads: RoadPlan[] = [];
    const lane = lane_width();
    eachLine(lines, 0, (from, to) => {
      const i = roads.length;
      const line = lines.subarray(from, to);
      const width = kinds[2 * i];
      roads.push({ line, width, ...roadStyle(styles, i), strip: width === lane,
        heights: spanHeights(line, levels[2 * i] ?? 0, levels[2 * i + 1] ?? 0),
        sidewalk: sidewalks.length ? !!sidewalks[i] : undefined,
        color: blocked?.has(i) ? REFUSED : color });
    });
    paintPlans(roads, paste);
    return levels;
  }

  function planBounds() {
    const boxes = [preview, ...town.scene.roadPlans].map(layer => layer.getBounds()).filter(b => b.width);
    if (!boxes.length) return new DOMRect();
    const left = Math.min(...boxes.map(b => b.minX)), right = Math.max(...boxes.map(b => b.maxX));
    const top = Math.min(...boxes.map(b => b.minY)), bottom = Math.max(...boxes.map(b => b.maxY));
    return new DOMRect(left, top, right - left, bottom - top);
  }

  function clearance() {
    return planBounds().width / 2 + 12;
  }

  /** Move the price above or below a shallow deck, close to the pointer. */
  function roadClearance(level: number, fallback?: number) {
    if (!level) return fallback;
    const bounds = planBounds();
    return bounds.height < window.innerHeight / 3 ? bounds : fallback;
  }

  /** Keep existing paint visible when selecting a road for reshape or removal. */
  function highlightRoad(line: Points, width: number, color: number) {
    if (line.length < 4) return;
    polyline(preview, line);
    // A lane only a few pixels wide needs more colour to show on grass.
    const alpha = Math.max(0.34, Math.min(0.65, 3 / (width * map.scale.x)));
    preview.stroke({ width, color, alpha, cap: 'butt', join: 'round' });
  }

  // Keep the map's translation, but draw handles in screen pixels above the ghost.
  function screen(x: number, y: number) {
    const { projection } = view;
    const zoom = map.scale.x;
    guides.rotation = -projection.angle;
    guides.scale.set(1 / zoom, 1 / (zoom * projection.squash));
    return projection.project(x * zoom, y * zoom);
  }

  function screenTick(x: number, y: number, pixels: number) {
    const [u, v] = view.projection.project(-y, x);
    const scale = pixels / Math.hypot(u, v);
    return [u * scale, v * scale];
  }

  function drawMark(x: number, y: number, radius: number, color: number, filled: boolean) {
    const [u, v] = screen(x, y);
    guides.circle(u, v, radius);
    if (filled) guides.fill({ color }).stroke({ width: 2.5, color: INK });
    else guides.stroke({ width: 6, color: INK }).circle(u, v, radius).stroke({ width: 3, color });
  }

  /** The mark of the ruler that the road being drawn last reached. */
  let rulerMark = 0;

  /** Ticks as the road being drawn passes each mark of its ruler: higher as
   *  it grows, and louder on the long marks. */
  function hearRuler(length: number, pointerX: number) {
    const mark = Math.floor(length / RULER);
    if (mark > 0 && mark !== rulerMark) {
      const long = mark % RULER_LONG === 0;
      play('tick', { x: pointerX, rate: 1 + Math.min(mark, 30) * 0.02, gain: long ? 1.6 : 1 });
    }
    rulerMark = mark;
  }

  /** Draws each mark of a preview, as the simulation lays them out. */
  function drawMarks(marks: Float32Array, selected: boolean[] = []) {
    for (let at = 0; at < marks.length; at += 3) {
      // A deck already shows a pass. Reserve dots for actual connections.
      if (selected[at / 3] || marks[at + 2] === 5) continue;
      const { color: ring, radius, filled } = MARKS[marks[at + 2]];
      drawMark(marks[at], marks[at + 1], radius, ring, filled);
    }
  }

  function showRoundaboutSlips() {
    useRoadCursor(false);
    showLayout(sim.preview_note(), sim.preview_slips());
  }

  function heightChips(from: number, to: number) {
    if (from !== to) return [`${LEVEL_ITEMS[from].name} → ${LEVEL_ITEMS[to].name.toLowerCase()}`];
    return to ? [LEVEL_ITEMS[to].name] : [];
  }

  function showLayout(nothing: string, slips?: Float32Array, lines = sim.preview_lines()) {
    if (!lines.length) return showChips(nothing ? [nothing] : [], !!slips);
    const buildable = sim.preview_buildable();
    const color = buildable ? PLAN : REFUSED;
    drawBridges(town.scene.roadPlans[0], sim.preview_bridges());
    if (slips) drawSlips(slips, [], color);
    const heights = paintLayout({ lines });
    const busClearance = paintBusLanes();
    drawRoom();
    const marks = sim.preview_marks();
    drawMarks(marks, slips && drawSlipEnds(marks, slips, color));
    const said = sim.preview_note();
    const level = Math.max(0, ...heights);
    const chips = heightChips(heights[0] ?? 0, heights[1] ?? 0);
    const space = slips ? clearance() : roadClearance(level, busClearance);
    if (!buildable) return showChips([...chips, correction(said)], true, level, space);
    const pass = sim.preview_pass_label();
    if (pass) chips.push(...pass.split(' · '));
    showChips(priced(sim, [...chips, ...said.split(' · ')], sim.preview_cost()), false, level, space);
  }

  /** Draws where a building would stand, or stands, on the preview. */
  function drawFootprint(x: number, y: number, facing: number, width: number, depth: number, color: number, pixel: number) {
    preview.poly(footprint(x, y, facing, width, depth));
    preview.fill({ color, alpha: 0.5 }).stroke({ width: 3 * pixel, color: mix(color, INK, 0.45), join: 'round' });
  }

  /** Draws the buildings in the way of the roads previewed, over them: where
   *  they are pushed back to, in red where they come down, and in violet the
   *  homes the roads would be loud for. */
  function drawRoom(tint?: number) {
    const pixel = 1 / map.scale.x;
    const buildings = sim.preview_buildings();
    for (let at = 0; at < buildings.length; at += 6) {
      const [x, y, facing, width, depth, what] = buildings.subarray(at, at + 6);
      drawFootprint(x, y, facing, width, depth, tint ?? [BUILDABLE, REFUSED, NOISY][what], pixel);
    }
  }

  /** A bar with a tick at each kerb, as wide as the lane or road. */
  function drawSelector(anchorX: number, anchorY: number, outX: number, outY: number, width: number, color: number) {
    const [a, b] = screen(anchorX, anchorY);
    const [c, d] = screen(anchorX + outX * width, anchorY + outY * width);
    const [dx, dy] = screenTick(outX, outY, 5);
    const bar = () => guides.moveTo(a, b).lineTo(c, d)
      .moveTo(a - dx, b - dy).lineTo(a + dx, b + dy)
      .moveTo(c - dx, d - dy).lineTo(c + dx, d + dy);
    bar().stroke({ width: 5, color: INK, cap: 'round' });
    bar().stroke({ width: 2.5, color, cap: 'round' });
  }

  function drawSlipEnds(marks: Float32Array, slips: Float32Array, color: number) {
    const selected: boolean[] = [];
    eachLine(slips, 3, (_from, _to, at) => {
      const end = slips[at + 1];
      drawSelector(marks[end * 3], marks[end * 3 + 1], slips[at + 2], slips[at + 3], lane_width(), color);
      selected[end] = true;
    });
    return selected;
  }

  function drawEnd(line: Float32Array | number[], at: number, step: number, width: number, color: number) {
    const dx = line[at + step] - line[at];
    const dy = line[at + step + 1] - line[at + 1];
    const length = Math.hypot(dx, dy);
    if (!length) return false;
    const [x, y] = [-dy / length, dx / length];
    drawSelector(line[at] - x * width / 2, line[at + 1] - y * width / 2, x, y, width, color);
    return true;
  }

  /** At a slip road, show the lane the traffic leaves or joins. On open
   *  ground, show the width at the moving end, square to the road. */
  function drawRoadEnds(
    line: Float32Array,
    marks: Float32Array,
    slips: Float32Array,
    flipped: boolean,
    width: number,
    color: number,
  ) {
    const selected = drawSlipEnds(marks, slips, color);
    const end = flipped ? 0 : 1;
    if (line.length >= 4 && marks[3 * end + 2] === 0) {
      const at = flipped ? 0 : line.length - 2;
      selected[end] = drawEnd(line, at, flipped ? 2 : -2, width, color);
    }
    drawMarks(marks, selected);
  }

  /** Shows the lane that would be added beside the road at the pointer: a
   *  mark across where it would start, before the first click, and after it
   *  the lane from there to the pointer. */
  function showAddLane(x: number, y: number, laneFrom: [number, number] | null, reach: number) {
    const [fromX, fromY] = laneFrom ?? [x, y];
    const bus = chosen('extra-lane') === 1;
    const data = sim.add_lane_preview(fromX, fromY, x, y, reach, bus);
    if (data.length < 7) return showChips(sim.preview_note().split(' · '));
    const buildable = data[0] > 0.5;
    if (ghostLayer()) {
      const [dx, dy] = view.projection.ground(0, -sim.level_height() * view.projection.rise);
      sim.preview_heights().forEach((level, i) => {
        const at = i === 0 ? 2 : 7 + (i - 1) * 2;
        data[at] += dx * level;
        data[at + 1] += dy * level;
      });
    }
    const [cost, anchorX, anchorY, outX, outY, count] = data.subarray(1, 7);
    const strip = data.subarray(7, 7 + count * 2);
    const color = laneFrom && !buildable ? REFUSED : PLAN;
    if (bus && count > 1) {
      drawBusStrip(strip, buildable ? BUS_SIGN : REFUSED);
    } else {
      drawLane(strip, color, roadColour(sim.preview_road_styles()[0]));
      drawSelector(anchorX, anchorY, outX, outY, lane_width(), color);
    }
    if (!laneFrom) return showChips([bus ? 'Choose where the bus lane starts' : 'Choose where the lane starts']);
    drawRoom();
    const said = sim.preview_note() || 'Add lane';
    if (!buildable) return showChips([said], true);
    showChips(priced(sim, said.split(' · '), cost));
  }

  function showGrid(grid: Grid, x: number, y: number, reach: number, assist: boolean, speed: number) {
    const { origin: gridOrigin, axis: gridAxisEnd } = grid;
    const pixel = 1 / map.scale.x;
    if (!gridOrigin) {
      drawMark(x, y, 5, BUILDABLE, true);
      return showChips(['Start the grid here']);
    }
    if (!gridAxisEnd) {
      const [p1x, p1y] = grid.endpoint(x, y, assist);
      const dx = p1x - gridOrigin[0];
      const dy = p1y - gridOrigin[1];
      const len = Math.hypot(dx, dy);
      const ux = len > 0.1 ? dx / len : 1;
      const uy = len > 0.1 ? dy / len : 0;
      const px = -uy;
      const py = ux;
      const guideLen = 140;
      const density = chosen('grid-density');
      const blocks = Math.max(1, Math.min(16, Math.round(len / density)));
      const shownLen = blocks * density;
      const ex = gridOrigin[0] + ux * shownLen;
      const ey = gridOrigin[1] + uy * shownLen;
      const sdx = ex - gridOrigin[0];
      const sdy = ey - gridOrigin[1];
      // Dashed alignment guides extending past both ends.
      dashes(preview, [gridOrigin[0] - ux * guideLen, gridOrigin[1] - uy * guideLen, ex + ux * guideLen, ey + uy * guideLen], 10 * pixel, 8 * pixel);
      preview.stroke({ width: 1.5 * pixel, color: INK, alpha: 0.35 });
      dashes(preview, [gridOrigin[0] - px * guideLen, gridOrigin[1] - py * guideLen, gridOrigin[0] + px * guideLen, gridOrigin[1] + py * guideLen], 10 * pixel, 8 * pixel);
      preview.stroke({ width: 1.5 * pixel, color: INK, alpha: 0.35 });
      dashes(preview, [ex - px * guideLen, ey - py * guideLen, ex + px * guideLen, ey + py * guideLen], 10 * pixel, 8 * pixel);
      preview.stroke({ width: 1.5 * pixel, color: INK, alpha: 0.35 });
      // Bright sky-blue baseline bar + perpendicular cross-street tick stubs.
      const barW = Math.max(8, 12 * pixel);
      const tickLen = Math.max(24, 34 * pixel);
      preview.moveTo(gridOrigin[0], gridOrigin[1]).lineTo(ex, ey);
      preview.stroke({ width: barW, color: 0x5fd2ff, alpha: 0.9 });
      for (let i = 0; i <= blocks; i++) {
        const t = i / blocks;
        const bx = gridOrigin[0] + sdx * t;
        const by = gridOrigin[1] + sdy * t;
        const isEnd = i === 0 || i === blocks;
        const w = isEnd ? barW : barW * 0.55;
        preview.moveTo(bx - px * tickLen, by - py * tickLen).lineTo(bx + px * tickLen, by + py * tickLen);
        preview.stroke({ width: w, color: 0x5fd2ff, alpha: isEnd ? 0.9 : 0.7 });
      }
      const deg = ((Math.atan2(dy, dx) * 180) / Math.PI + 360) % 90;
      const shownDeg = deg > 45 ? 90 - deg : deg;
      return showChips([`→ ${shownDeg.toFixed(1)}°`, `${Math.round(shownLen)} m`, `${blocks} × ${density} m`]);
    }
    sim.grid_axis_preview(
      gridOrigin[0],
      gridOrigin[1],
      gridAxisEnd[0],
      gridAxisEnd[1],
      x,
      y,
      chosen('grid-density'),
      reach,
      assist,
      speed,
    );
    return showLayout('');
  }

  function drawBusStrip(line: number[] | Float32Array, color: number) {
    const width = lane_width();
    drawLane(line, color === REFUSED ? REFUSED : PLAN, color);
    drawArrows(preview, [line.length / 2, ...line], 0xffffff, 1);
    drawEnd(line, 0, 2, width, INK);
    drawEnd(line, line.length - 2, -2, width, INK);
  }

  // The cut bars and arrows sit on the lane the simulation will change.
  function paintBusLanes(reserve?: boolean) {
    const data = sim.preview_bus_lanes();
    if (!data.length) return;
    const raised = ghostLayer();
    const [dx, dy] = raised ? view.projection.ground(0, -sim.level_height() * view.projection.rise) : [0, 0];
    const colour = !sim.preview_buildable() ? REFUSED
      : reserve === undefined ? BUS_SIGN : reserve ? BUILDABLE : mix(INK, BUILDABLE, 0.25);
    for (let at = 0; at < data.length;) {
      const count = data[at++];
      const line: number[] = [];
      for (let i = 0; i < count; i++, at += 3) {
        line.push(data[at] + dx * data[at + 2], data[at + 1] + dy * data[at + 2]);
      }
      drawBusStrip(line, colour);
    }
    return sim.road_tool_width() * map.scale.x / 2 + 12;
  }

  function showBusLane(reserve?: boolean) {
    paintBusLanes(reserve);
    const note = sim.preview_note();
    if (!sim.preview_buildable()) return showChips(note.split(' · '), true);
    const cost = sim.preview_cost();
    const chips = priced(sim, note.split(' · '), cost);
    if (!cost) chips.push('Free');
    showChips(chips);
  }

  function drawSlips(slips: Float32Array, heights: Points, color: number) {
    const [dx, dy] = view.projection.ground(0, -town.scene.elevation * view.projection.rise);
    if (!slips.length) return;
    const speeds = sim.preview_slip_speeds();
    let index = 0;
    eachLine(slips, 3, (from, to, at) => {
      const height = heights[slips[at + 1] ? heights.length - 1 : 0] ?? 0;
      const strip = slips.subarray(from, to).map((v, i) => v + height * (i % 2 ? dy : dx));
      drawLane(strip, color, roadColour(speeds[index++]));
    });
  }

  function drawLane(line: Points, color: number, surface: number) {
    if (line.length < 4) return;
    const width = lane_width();
    polyline(preview, line);
    preview.stroke({ width: width + 3 / map.scale.x, color, join: 'round' });
    polyline(preview, line);
    preview.stroke({ width, color: color === REFUSED ? REFUSED : surface, join: 'round' });
  }

  function paintSingle(line: Float32Array, heights: Float32Array, width: number, slips: Float32Array,
    color: number, strip = false) {
    drawBridges(town.scene.roadPlans[0], sim.preview_bridges());
    drawSlips(slips, heights, color);
    paintPlans([{ line, heights, width, color, strip, ...roadStyle(sim.preview_road_styles(), 0) }]);
    if (!ghostLayer() || heights.length !== line.length / 2) return line;
    const [dx, dy] = view.projection.ground(0, -town.scene.elevation * view.projection.rise);
    return line.map((value, i) => value + heights[i >> 1] * (i % 2 ? dy : dx));
  }

  // Measure on the ground, then lift each tick to the ramp and give it
  // a fixed screen length along the projected road normal.
  function drawRuler(line: Float32Array, heights: Float32Array, width: number, flipped: boolean) {
    const rise = town.scene.elevation * view.projection.rise * map.scale.x;
    const levels = flipped ? heights.slice().reverse() : heights;
    walk(flipped ? backwards(line) : line, RULER, RULER, (x, y, dx, dy, distance, i, t) => {
      const long = Math.round(distance / RULER) % RULER_LONG === 0;
      const [u, v] = screen(x - dy * width / 2, y + dx * width / 2);
      const top = v - rise * ((levels[i] ?? 0) * (1 - t) + (levels[i + 1] ?? 0) * t);
      const [nx, ny] = screenTick(dx, dy, long ? 10 : 5);
      guides.moveTo(u, top).lineTo(u + nx, top + ny);
    });
    guides.stroke({ width: 1.5, color: INK, alpha: 0.85, cap: 'round' });
  }

  function showRoad(flipped: boolean, pointerX: number, aiming: boolean, bending = false) {
    const pixel = 1 / map.scale.x;
    const lines = sim.preview_lines();
    if (lines.length > 0) {
      useRoadCursor(false);
      return showLayout('', undefined, lines);
    }
    const buildable = sim.preview_buildable();
    const color = buildable ? PLAN : REFUSED;
    const slipPath = sim.preview_slip_path();
    const slips = sim.preview_slips();
    const line = slipPath.length ? slipPath : sim.preview_line();
    const width = slipPath.length ? lane_width() : sim.road_tool_width();
    const heights = sim.preview_heights();
    const marks = sim.preview_marks();
    // The levels of the ends, in the order they were put down.
    const ends = [heights[0] ?? 0, heights.at(-1) ?? 0];
    const [fromLevel, toLevel] = flipped ? ends.reverse() : ends;
    let endsLine = line;
    let busClearance;
    if (line.length > 0) {
      endsLine = paintSingle(line, heights, width, slips, color, !!slipPath.length);
      busClearance = paintBusLanes();
      drawRuler(line, heights, width, flipped);
      drawRoom();
    }
    // A single lane already follows its turns. At wider forks show each
    // lane link separately, with those to the new road lit up.
    if (!slipPath.length) {
      const links = sim.preview_links();
      drawTurns(preview, links, 1, pixel, 0xffffff, (at) => links[at + 1] === 0);
      drawTurns(preview, links, 1, pixel, color, (at) => links[at + 1] === 1);
    }
    // A dashed white line on ink, so that it shows on any ground. Sizes are
    // in pixels.
    const dashedLine = (line: Points, dash: number, gap: number, width: number) => {
      dashes(preview, line, dash * pixel, gap * pixel);
      preview.stroke({ width: (width + 2) * pixel, color: INK, alpha: 0.5 });
      dashes(preview, line, dash * pixel, gap * pixel);
      preview.stroke({ width: width * pixel, color: 0xffffff });
    };
    const guide = sim.preview_guide();
    if (guide.length > 0) dashedLine(guide, 7, 7, 2);
    // Faint lines carrying on from the roads that the end lines up with,
    // a little way past it.
    const alignments = sim.preview_guides();
    for (let at = 0; at < alignments.length; at += 4) {
      const [fromX, fromY, toX, toY] = alignments.slice(at, at + 4);
      const run = GUIDE_RUN_ON * pixel;
      const length = Math.hypot(toX - fromX, toY - fromY);
      const line = [fromX, fromY, toX + ((toX - fromX) / length) * run, toY + ((toY - fromY) / length) * run];
      dashes(preview, line, 10 * pixel, 6 * pixel);
      preview.stroke({ width: 1.5 * pixel, color: 0xffffff, alpha: 0.7 });
    }
    // Let the system move the ring between frames. Snapped marks stay on the map.
    const starting = !sim.road_drawing();
    const [startX, startY] = marks;
    const startLevel = starting ? sim.preview_start_level() : 0;
    // Marks follow the deck in drawing order, including flipped roads.
    const rise = town.scene.elevation * view.projection.rise;
    if (rise && (startLevel || heights.length)) {
      const [dx, dy] = view.projection.ground(0, -rise);
      const levels = starting ? [startLevel, startLevel] : [heights[0], heights.at(-1) ?? 0];
      for (let i = 0; i < 2 && 3 * i < marks.length; i++) {
        marks[3 * i] += dx * levels[i];
        marks[3 * i + 1] += dy * levels[i];
      }
    }
    const free = starting && marks[2] === 0 && alignments.length === 0;
    if (!useRoadCursor(free)) drawRoadEnds(endsLine, marks, slips, flipped, width, color);
    if (starting) {
      const wet = marks[2] === 0 && sim.ground_at(startX, startY) !== 0;
      // Where the road would start: the level of the next point, if raised.
      const raised = startLevel > 0 ? [LEVEL_ITEMS[startLevel].name] : [];
      // Use the same anchor as the click. A guide can move an open point
      // without connecting it to the road that supplied the guide.
      const aligned = alignments.length > 0 && marks[2] === 0;
      if (aiming && (marks.length === 3 || marks.length === 6)) {
        showChips([]);
        const point = map.toGlobal(marks.length === 6
          ? { x: (marks[0] + marks[3]) / 2, y: (marks[1] + marks[4]) / 2 }
          : { x: marks[0], y: marks[1] });
        const empty = sim.generated_play() && town.scene.bounds().left === Infinity;
        const connection = aligned ? 'Aligned · No connection' : sim.preview_note() || [empty ? STARTS[0] : 'No connection', 'Snaps to junction', 'Snaps to road'][marks[2]];
        const text = wet ? 'Choose dry land' : [...raised, connection].join(' · ');
        return { point, text, wet, connected: marks[2] !== 0 };
      }
      const target = aligned ? 'Aligned' : sim.preview_note() || STARTS[marks[2]];
      return showChips([...raised, wet ? 'A road starts on dry land' : target], wet, startLevel);
    }
    hearRuler(lengthOf(line), pointerX);
    const said = sim.preview_note();
    // The levels it runs between, when it leaves the ground, in a chip of
    // the colour of the higher.
    const level = Math.max(fromLevel, toLevel);
    const levels = heightChips(fromLevel, toLevel);
    // What is wrong, in one piece, or each thing there is to say about the
    // road on a chip of its own.
    const space = roadClearance(level, busClearance);
    if (!buildable) return showChips([...levels, correction(said)], true, level, space);
    const kinds = marks.filter((_, i) => i % 3 === 2);
    if (bending) levels.push('Bend');
    const pass = sim.preview_pass_label();
    if (pass) levels.push(...pass.split(' · '));
    if (kinds.includes(3) || kinds.includes(2)) levels.push('Junction');
    else if (kinds[flipped ? 0 : 1] === 1) levels.push('Connected');
    else {
      const gap = sim.parallel_gap();
      if (gap) levels.push(`Parallel · ${gap} m apart`);
      else if (alignments.length || guide.length) levels.push('Aligned');
    }
    showChips(priced(sim, [...levels, ...said.split(' · ')], sim.preview_cost()), false, level, space);
  }

  return { showBusLane, paintLayout, paintPlans, paintSingle, clearance, drawRoom, drawFootprint, highlightRoad, drawMark, showRoad, showLayout, showRoundaboutSlips, showAddLane, showGrid };
}

export function correction(note: string) {
  const fix = [
    ['Too steep', 'Extend the ramp or lower the height change'],
    ['Too tight', 'Make a wider bend'],
    ['Too sharp', 'Meet the road closer to 90°'],
    ['Too short', 'Move the end farther away'],
  ].find(([prefix]) => note.startsWith(prefix));
  return fix ? `${note} · ${fix[1]}` : note;
}
