import { Application, Container, Graphics } from 'pixi.js';
import init, {
  Sim,
  floats_per_vehicle,
  lane_width,
  noise_reach,
  park_reach,
  pavement,
  step_seconds,
  vehicle_length,
} from './pkg/sim_wasm.js';
import { drawBuildings, footprint, readCatalogue } from './buildings';
import { Cars } from './cars';
import { dashes, lengthOf, polyline, walk, type Points } from './draw';
import { Trees, drawGround, drawTerrain } from './scenery';
import { CONGESTION_KEY, TRAFFIC_KEY, TrafficOverlay, showKey } from './traffic';
import {
  AVENUE,
  AVENUE_SPEED,
  BRIDGE,
  BUILDABLE,
  GRASS,
  HEDGE,
  INK,
  MOODS,
  PLACE_RINGS,
  SLOWNESS,
  REFUSED,
  ROUTE,
  STREET,
  mix,
} from './theme';

type Tool = 'look' | 'road' | 'build' | 'bulldoze';
/** How the road tool draws: one road, a block of streets, or a road beside
 *  one that is there. */
type RoadMode = 'road' | 'grid' | 'parallel';

/** Width of the outline along each side of a road, m. */
const KERB = 0.55;
/** Dashes of the line down the middle of a road: drawn and not drawn, m. */
const DASH = [2.4, 3.2];
/** Dashes of the lines between lanes that go the same way, m. */
const LANE_DASH = [1.6, 3.4];
/** How far the deck of a bridge reaches beyond each side of its road, m. */
const DECK = 1.8;
/** Marks on a road being drawn, by the kind the simulation gives them. */
const MARKS = [
  { color: 0xffffff, radius: 5, filled: false }, // An end in open ground.
  { color: 0x7dffb0, radius: 9, filled: false }, // An end on a junction.
  { color: 0x7dffb0, radius: 6, filled: true }, // An end on a road.
  { color: 0xffffff, radius: 5, filled: true }, // A crossing: a new junction.
  { color: REFUSED, radius: 12, filled: false }, // Where the problem is.
];
/** What a road started at the pointer would start on, by the same kinds. */
const STARTS = ['Click to start a road', 'Start at this junction', 'Start on this road'];
/** Models that reach beyond their own ground, by name. */
const PARK = 'Park';
const FACTORY = 'Factory';
/** How far apart the marks along the edge of a road being drawn are, m, and
 *  how many of them to each longer one. */
const RULER = 10;
const RULER_LONG = 5;
/** How close the pointer has to come to a junction or road to attach, px. */
const REACH = 14;
/** The same limit in metres however far the map is zoomed out. */
const LONGEST_REACH = 30;
/** How far the pointer moves with a button down before it is a drag, px. */
const DRAG_START = 6;
/** Country shown round the roads when the map is fitted to the window, m. */
const MARGIN = 100;
/** Height of the strips at the top and the bottom of the window that the
 *  controls cover, px. */
const TOP_ROOM = 70;
const BOTTOM_ROOM = 150;
/** Zoom limits, in pixels per metre. */
const MIN_ZOOM = 0.2;
const MAX_ZOOM = 40;
/** Longest real time one frame may add to the simulation, s. Keeps a tab
 *  that was in the background from fast-forwarding when it returns. */
const LONGEST_FRAME = 0.1;

const HELP: Record<Tool, string> = {
  look: 'Click a car or a building to see who it is. Drag to move the map. Scroll to zoom.',
  road: 'Click to start a road, or drag to draw one in a single stroke. Right-drag moves the map.',
  build: 'Click beside a road to put up a building, or drag along the road for a row. B again: next kind.',
  bulldoze: 'Click a building or a piece of road to remove it. Undo brings it back.',
};
const HELP_MODES: Record<Exclude<RoadMode, 'road'>, string> = {
  grid: 'Drag out a rectangle to lay out a block of streets. Alt: no snapping. Right-drag moves the map.',
  parallel: 'Point beside a road and click to build another alongside it, on that side.',
};
/** Guide lines run on past the end of the road being drawn this far, px. */
const GUIDE_RUN_ON = 60;
const HELP_DRAWING =
  'Click to build this piece and carry on. Shift: straight. Alt: no snapping. Esc or right-click: stop.';

const wasm = await init();
const sim = new Sim();
const stepSeconds = step_seconds();
const floats = floats_per_vehicle();
const roadWidth = 2 * lane_width();
const catalogue = readCatalogue();

const app = new Application();
await app.init({
  resizeTo: window,
  background: GRASS,
  antialias: true,
  autoDensity: true,
  resolution: window.devicePixelRatio,
});
const canvas = app.canvas;
canvas.setAttribute('role', 'img');
canvas.setAttribute(
  'aria-label',
  'Map of a small town between mountains, a river and a lake: its buildings, and cars on its streets',
);
document.body.prepend(canvas);

// Everything in `map` is positioned in metres; the camera moves and scales it.
const map = new Container();
app.stage.addChild(map);
const ground = new Graphics();
const water = new Graphics();
const mountains = new Graphics();
const bridgeLayer = new Graphics();
const driveLayer = new Graphics();
const kerbs = new Graphics();
const streets = new Graphics();
const avenues = new Graphics();
const centreLines = new Graphics();
const stopLines = new Graphics();
const trafficLayer = new Graphics();
const cars = new Cars(app.renderer, vehicle_length());
const buildingLayer = new Graphics();
const moodLayer = new Graphics();
const treeLayer = new Graphics();
const selection = new Graphics();
const preview = new Graphics();
map.addChild(
  ground,
  water,
  mountains,
  bridgeLayer,
  driveLayer,
  kerbs,
  streets,
  avenues,
  centreLines,
  stopLines,
  trafficLayer,
  cars.layer,
  buildingLayer,
  moodLayer,
  treeLayer,
  selection,
  preview,
);

// The country never changes: drawn once.
drawGround(ground);
drawTerrain(water, mountains, sim.terrain());
const trees = new Trees(treeLayer, sim.trees());
const traffic = new TrafficOverlay(trafficLayer, 0.8 * lane_width());
// Arrows along one-way streets, over the road, and the congestion overlay,
// beside the traffic overlay.
const arrowLayer = new Graphics();
map.addChildAt(arrowLayer, map.getChildIndex(stopLines) + 1);
const congestionLayer = new Graphics();
map.addChildAt(congestionLayer, map.getChildIndex(trafficLayer) + 1);
const congestion = new TrafficOverlay(congestionLayer, roadWidth, SLOWNESS, 1);

/** Calls `visit` with where each line starts and ends in a list of lines
 *  that gives, for each, the number of points, `extra` more values, then
 *  the points. */
function eachLine(lines: Points, extra: number, visit: (from: number, to: number, at: number) => void) {
  for (let at = 0; at < lines.length; ) {
    const from = at + 1 + extra;
    const to = from + 2 * lines[at];
    visit(from, to, at);
    at = to;
  }
}

/** The decks of bridges, to go under their roads. */
function drawBridges(layer: Graphics, bridges: Float32Array) {
  if (bridges.length === 0) return;
  for (const [extra, color] of [
    [DECK + KERB, INK],
    [DECK, BRIDGE],
  ]) {
    eachLine(bridges, 1, (from, to, at) => {
      polyline(layer, bridges, from, to);
      layer.stroke({ width: bridges[at + 1] + 2 * extra, color, join: 'round' });
    });
  }
  // Posts along both rails.
  eachLine(bridges, 1, (from, to, at) => {
    const rail = bridges[at + 1] / 2 + KERB + (DECK - KERB) / 2;
    walk(
      bridges,
      1.5,
      4,
      (x, y, alongX, alongY) => {
        layer.circle(x - alongY * rail, y + alongX * rail, 0.38);
        layer.circle(x + alongY * rail, y - alongX * rail, 0.38);
      },
      from,
      to,
    );
  });
  layer.fill({ color: INK });
}

/** A road `width` metres wide: its outline, then its surface. With
 *  `several`, `line` is a list of roads, each led by its number of points,
 *  and all the outlines go under all the surfaces. */
function drawRoad(layer: Graphics, line: Points, width: number, kerb: number, surface: number, several = false) {
  const trace = () =>
    several ? eachLine(line, 0, (from, to) => polyline(layer, line, from, to)) : polyline(layer, line);
  trace();
  layer.stroke({ width: width + 2 * KERB, color: kerb, cap: 'round', join: 'round' });
  trace();
  layer.stroke({ width, color: surface, cap: 'round', join: 'round' });
}

// Roads. Redrawn only when the simulation says they changed.
let drawnRoads = -1;
let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];

function drawRoads() {
  if (drawnRoads === sim.road_changes()) return;
  drawnRoads = sim.road_changes();
  const roads = sim.roads();
  [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const layer of [bridgeLayer, kerbs, streets, avenues, centreLines, stopLines]) layer.clear();
  trees.clearRoads(roads);
  trees.draw();
  traffic.setLanes(sim.lanes());
  congestion.setLanes(roads);
  drawOneWays();
  if (roads.length === 0) return;

  eachLine(roads, 1, (from, to) => {
    for (let point = from; point < to; point += 2) {
      left = Math.min(left, roads[point]);
      right = Math.max(right, roads[point]);
      top = Math.min(top, roads[point + 1]);
      bottom = Math.max(bottom, roads[point + 1]);
    }
  });
  // The surfaces between junctions, by how wide they are, to draw each
  // width in one go.
  const surfaces = sim.road_surfaces();
  const byWidth = new Map<number, { from: number; to: number; fast: boolean }[]>();
  eachLine(surfaces, 2, (from, to, at) => {
    const width = surfaces[at + 2];
    const lines = byWidth.get(width) ?? [];
    lines.push({ from, to, fast: surfaces[at + 1] >= AVENUE_SPEED });
    byWidth.set(width, lines);
  });
  // All the outlines go under all the surfaces, so that roads run into each
  // other at a junction with no line between them.
  const surface = (fast: boolean) => (fast ? ([avenues, AVENUE] as const) : ([streets, STREET] as const));
  for (const [width, lines] of byWidth) {
    for (const { from, to } of lines) polyline(kerbs, surfaces, from, to);
    kerbs.stroke({ width: width + 2 * KERB, color: INK, join: 'round' });
    for (const fast of [false, true]) {
      const [layer, color] = surface(fast);
      const these = lines.filter((line) => line.fast === fast);
      if (these.length === 0) continue;
      for (const { from, to } of these) polyline(layer, surfaces, from, to);
      layer.stroke({ width, color, join: 'round' });
    }
  }
  // Where roads meet: the patch between the ends of their surfaces, and a
  // round one no wider than the narrowest road, which rounds off a dead end.
  const junctions = sim.junctions();
  eachLine(junctions, 4, (from, to, at) => {
    const [radius, x, y] = [junctions[at + 1], junctions[at + 3], junctions[at + 4]];
    const [layer, color] = surface(junctions[at + 2] >= AVENUE_SPEED);
    const corners = Array.from(junctions.subarray(from, to));
    kerbs.poly(corners).fill(INK).stroke({ width: 2 * KERB, color: INK, join: 'round' });
    kerbs.circle(x, y, radius + KERB).fill(INK);
    layer.poly(corners).fill(color);
    layer.circle(x, y, radius).fill(color);
  });

  const markings = sim.markings();
  eachLine(markings, 1, (from, to, at) => {
    const kind = markings[at + 1];
    if (kind === 1) polyline(stopLines, markings, from, to);
    else if (kind === 2) dashes(centreLines, markings, LANE_DASH[0], LANE_DASH[1], from, to);
    else dashes(centreLines, markings, DASH[0], DASH[1], from, to);
  });
  centreLines.stroke({ width: 0.3, color: INK, alpha: 0.32 });
  stopLines.stroke({ width: 0.45, color: INK, alpha: 0.6 });
  drawBridges(bridgeLayer, sim.bridges());
}

/** How far apart the arrows along a one-way street are, m, and how far the
 *  first is from its start. */
const ARROW_EVERY = 24;
const ARROW_FIRST = 8;

/** Arrows along each lane in `lanes`, laid out as the simulation lays out
 *  lanes, pointing the way traffic drives it. */
function drawArrows(layer: Graphics, lanes: Points, color: number, alpha: number) {
  eachLine(lanes, 0, (from, to) => {
    walk(
      lanes,
      ARROW_FIRST,
      ARROW_EVERY,
      (x, y, alongX, alongY) => {
        // A shaft and a head, 4.5 m long, pointing along the lane.
        const point = (along: number, across: number) => [
          x + alongX * along - alongY * across,
          y + alongY * along + alongX * across,
        ];
        layer.poly([
          ...point(-2.2, -0.3),
          ...point(0.6, -0.3),
          ...point(0.6, -0.9),
          ...point(2.3, 0),
          ...point(0.6, 0.9),
          ...point(0.6, 0.3),
          ...point(-2.2, 0.3),
        ]);
      },
      from,
      to,
    );
  });
  layer.fill({ color, alpha });
}

function drawOneWays() {
  arrowLayer.clear();
  drawArrows(arrowLayer, sim.one_way_lanes(), INK, 0.55);
}

// The buildings: redrawn only when the simulation says they changed, as
// the town builds by itself.
let drawnBuildings = -1;
let buildings: Float32Array = new Float32Array();

function drawTown() {
  if (drawnBuildings === sim.building_changes()) return;
  drawnBuildings = sim.building_changes();
  buildings = sim.buildings();
  drawBuildings(driveLayer, buildingLayer, buildings, catalogue, pavement());
  trees.clearBuildings(plots().map(({ plot }) => plot));
  trees.draw();
  if (moodLayer.visible) drawMoods();
}

/** The ground that each building stands on, and its model. */
function plots(): { plot: number[]; x: number; y: number; model: number }[] {
  const all = [];
  for (let at = 0; at < buildings.length; at += 4) {
    const [x, y, facing, model] = [buildings[at], buildings[at + 1], buildings[at + 2], buildings[at + 3]];
    const { width, depth } = catalogue[model];
    all.push({ plot: footprint(x, y, facing, width, depth), x, y, model });
  }
  return all;
}

/** The happiness overlay: every home in the colour of how happy those who
 *  live there are, and a ring round each park as far as it keeps homes
 *  happy. */
function drawMoods() {
  const moods = sim.building_moods();
  const all = plots();
  moodLayer.clear();
  const parks = all.filter(({ model }) => catalogue[model].name === PARK);
  for (const { x, y } of parks) moodLayer.circle(x, y, park_reach());
  if (parks.length > 0) {
    moodLayer.fill({ color: HEDGE, alpha: 0.12 }).stroke({ width: 1.2, color: HEDGE, alpha: 0.8 });
  }
  MOODS.forEach(({ upTo, color }, step) => {
    const from = step === 0 ? 0 : MOODS[step - 1].upTo;
    const homes = all.filter((_, home) => moods[home] >= from && moods[home] < upTo);
    for (const { plot } of homes) moodLayer.poly(plot);
    if (homes.length > 0) moodLayer.fill({ color }).stroke({ width: 0.8, color: INK, join: 'round' });
  });
}

// Camera. The map stays fitted to the window until the user moves it.
let cameraMoved = false;

function fitMap() {
  if (left > right) return;
  const height = Math.max(120, app.screen.height - TOP_ROOM - BOTTOM_ROOM);
  const zoom = Math.min(
    app.screen.width / (right - left + 2 * MARGIN),
    height / (bottom - top + 2 * MARGIN),
  );
  map.scale.set(zoom);
  map.position.set(
    app.screen.width / 2 - (zoom * (left + right)) / 2,
    TOP_ROOM + height / 2 - (zoom * (top + bottom)) / 2,
  );
}

drawRoads();
fitMap();
app.renderer.on('resize', () => {
  if (!cameraMoved) fitMap();
});

// Controls.
const find = <Wanted extends HTMLElement>(selector: string) =>
  document.querySelector<Wanted>(selector)!;
const toolButtons = [...document.querySelectorAll<HTMLButtonElement>('#tools [data-tool]')];
const overlays = find('#overlays');
const overlayKey = find('#overlay-key');
const snapButton = find<HTMLButtonElement>('#snap');
const undoButton = find<HTMLButtonElement>('#undo');
const redoButton = find<HTMLButtonElement>('#redo');
const options = find('#options');
const roadOptions = find('#road-options');
const roadModes = find('#road-modes');
const spacings = find('#spacings');
const buildKinds = find('#build-kinds');
const buildModels = find('#build-models');
const buildFacts = find('#build-facts');
const townChips = find('#town');
const clockDay = find('#clock-day');
const clockTime = find('#clock-time');
const inspector = find('#inspector');
const inspectorName = find('#inspector-name');
const inspectorText = find('#inspector-text');
const inspectorKey = find('#inspector-key');
const inspectorClose = find<HTMLButtonElement>('#inspector-close');
const pauseButton = find<HTMLButtonElement>('#pause');
const help = find('#help');
const note = find('#note');
const announcer = find('#announce');

let tool: Tool = 'look';
let snapping = true;
/** Whether the inspector is looking at someone or something. */
let inspecting = false;
/** Where the pointer is over the map, px. Unknown until it first moves. */
let pointer: { x: number; y: number } | null = null;
/** Modifier keys as of the latest event that reported them. */
const held = { shift: false, alt: false };
/** A button that is down on the map. */
let press: {
  x: number;
  y: number;
  pans: boolean;
  dragged: boolean;
  startedRoad: boolean;
  /** Where on the map a grid being dragged out started. */
  gridFrom: [number, number] | null;
  /** Whether it is putting up buildings, and how many it has put up. */
  placing: boolean;
  placed: number;
} | null = null;
/** The fingers that are down on the map and where each one is, px. Two of
 *  them move the map whatever tool is in hand. */
const fingers = new Map<number, { x: number; y: number }>();
/** The piece of road the bulldozer is over, or -1, and whether it is over
 *  a building instead. */
let doomedRoad = -1;
let doomedBuilding = false;

/** The choices of a group of radio buttons. */
function choices(name: string): HTMLInputElement[] {
  return [...document.querySelectorAll<HTMLInputElement>(`input[name="${name}"]`)];
}

/** The value of the choice made in a group of radio buttons. */
function chosen(name: string): number {
  return Number(checked(name).value);
}

/** The choice made in a group of radio buttons. */
function checked(name: string): HTMLInputElement {
  return choices(name).find((choice) => choice.checked)!;
}

/** How many lanes each way the kind of road chosen has: its `data-lanes`,
 *  or one each way. */
function roadLanes(): [number, number] {
  const [forward, backward] = (checked('road-type').dataset.lanes ?? '1,1').split(',').map(Number);
  return [forward, backward];
}

/** Tells the road tool the lanes of the kind of road chosen. */
function chooseLanes() {
  sim.set_road_lanes(...roadLanes());
}

function roadMode(): RoadMode {
  return choices('road-mode').find((choice) => choice.checked)!.value as RoadMode;
}

/** Makes the choice `steps` after the one made, or the one at `index`. */
function choose(name: string, pick: { steps: number } | { index: number }) {
  const all = choices(name);
  const index =
    'index' in pick ? pick.index : all.findIndex((choice) => choice.checked) + pick.steps;
  const choice = all[index];
  if (!choice || choice.checked || choice.disabled) return;
  choice.checked = true;
  choice.dispatchEvent(new Event('change', { bubbles: true }));
}

function toMap(point: { x: number; y: number }): [number, number] {
  return [(point.x - map.x) / map.scale.x, (point.y - map.y) / map.scale.y];
}

function reach(): number {
  return Math.min(REACH / map.scale.x, LONGEST_REACH);
}

/** Alt turns snapping off for as long as it is held, or on if it is off. */
function assisted(): boolean {
  return snapping !== held.alt;
}

function announce(message: string) {
  announcer.textContent = message;
}

/** Shows a chip for each of `chips` beside the pointer: what the tool in
 *  hand would do there, or, with `refused`, why it cannot. */
let shownChips = '';

function showChips(chips: string[], refused = false) {
  note.hidden = chips.length === 0 || pointer === null;
  if (note.hidden) return;
  const text = chips.join('\n');
  if (text !== shownChips) {
    shownChips = text;
    note.replaceChildren(
      ...chips.map((chip) => Object.assign(document.createElement('li'), { textContent: chip })),
    );
  }
  note.toggleAttribute('data-refused', refused);
  // Below and to the right of the pointer, or on the other side of it where
  // that would run off the window or under the tools.
  const { x, y } = pointer!;
  const [width, height] = [note.offsetWidth, note.offsetHeight];
  const fitsRight = x + 20 + width < window.innerWidth;
  const fitsBelow = y + 22 + height < window.innerHeight - BOTTOM_ROOM;
  note.style.translate = `${fitsRight ? x + 20 : x - 20 - width}px ${fitsBelow ? y + 22 : y - 22 - height}px`;
}

/** A ring or a dot at a place on the map, outlined so that it shows on any
 *  ground. Sizes are in pixels. */
function drawMark(layer: Graphics, x: number, y: number, radius: number, color: number, filled: boolean) {
  const pixel = 1 / map.scale.x;
  layer.circle(x, y, radius * pixel);
  if (filled) {
    layer.fill({ color }).stroke({ width: 2.5 * pixel, color: INK });
  } else {
    layer.stroke({ width: 6 * pixel, color: INK });
    layer.circle(x, y, radius * pixel);
    layer.stroke({ width: 3 * pixel, color });
  }
}

/** Redraws what the tool in hand would do where the pointer is. */
function showPreview() {
  preview.clear();
  doomedRoad = -1;
  doomedBuilding = false;
  const mode = roadMode();
  help.textContent =
    tool !== 'road' ? HELP[tool] : mode !== 'road' ? HELP_MODES[mode] : sim.road_drawing() ? HELP_DRAWING : HELP.road;
  if (pointer === null || tool === 'look' || press?.pans) return showChips([]);
  const [x, y] = toMap(pointer);
  const pixel = 1 / map.scale.x;

  if (tool === 'build') {
    const model = chosen('model');
    const { name, width, depth, facts } = catalogue[model];
    // A row is going up: what stands in its way is no news.
    if (press?.placing && press.dragged) return showChips([name, `${press.placed} put up`]);
    const site = sim.build_preview(x, y, model);
    const [siteX, siteY, facing] = site.length > 0 ? site : [x, y, Math.PI / 2];
    const buildable = site[5] === 1;
    const color = buildable ? BUILDABLE : REFUSED;
    // How far what it does reaches.
    const reaches = name === PARK ? park_reach() : name === FACTORY ? noise_reach() : 0;
    if (reaches > 0 && site.length > 0) {
      preview.circle(siteX, siteY, reaches);
      preview.fill({ color, alpha: 0.08 }).stroke({ width: 2 * pixel, color: mix(color, INK, 0.3) });
    }
    preview.poly(footprint(siteX, siteY, facing, width, depth));
    preview.fill({ color, alpha: 0.5 }).stroke({ width: 3 * pixel, color: mix(color, INK, 0.45), join: 'round' });
    if (site.length > 0) {
      // Its drive, from its front to the road.
      const [frontX, frontY] = [Math.cos(facing), Math.sin(facing)];
      const [from, to] = [depth / 2, depth / 2 + pavement() + roadWidth / 4];
      preview.moveTo(siteX + frontX * from, siteY + frontY * from);
      preview.lineTo(siteX + frontX * to, siteY + frontY * to);
      preview.stroke({ width: 4 * pixel, color: mix(color, INK, 0.45), cap: 'round' });
    }
    return buildable ? showChips([name, ...facts]) : showChips([sim.build_note()], true);
  }

  if (tool === 'bulldoze') {
    const building = sim.building_at(x, y);
    if (building.length > 0) {
      doomedBuilding = true;
      const [siteX, siteY, facing, width, depth, model] = building;
      preview.poly(footprint(siteX, siteY, facing, width, depth));
      preview.fill({ color: REFUSED, alpha: 0.55 });
      preview.stroke({ width: 3 * pixel, color: mix(REFUSED, INK, 0.45), join: 'round' });
      return showChips([`Remove ${catalogue[model].name}`], true);
    }
    doomedRoad = sim.road_at(x, y, reach());
    if (doomedRoad < 0) return showChips([]);
    const line = sim.road_line(doomedRoad);
    drawRoad(preview, line, sim.road_width(doomedRoad), mix(REFUSED, INK, 0.45), mix(REFUSED, 0xffffff, 0.3));
    return showChips([`Remove ${Math.round(lengthOf(line))} m of road`], true);
  }

  if (mode === 'parallel') {
    sim.parallel_preview(x, y, chosen('spacing'));
    return showLayout('Point beside a road');
  }
  if (mode === 'grid' && press?.gridFrom && press.dragged) {
    const [fromX, fromY] = press.gridFrom;
    sim.grid_preview(fromX, fromY, x, y, chosen('spacing'), reach(), assisted());
    return showLayout('');
  }

  sim.road_preview(x, y, reach(), assisted(), held.shift);
  const buildable = sim.preview_buildable();
  const color = buildable ? BUILDABLE : REFUSED;
  const line = sim.preview_line();
  if (line.length > 0) {
    drawBridges(preview, sim.preview_bridges());
    const width = sim.road_tool_width();
    drawRoad(preview, line, width, mix(color, INK, 0.45), mix(color, 0xffffff, 0.45));
    if (oneWayChosen()) {
      drawArrows(preview, [line.length / 2, ...line], 0xffffff, 1);
    } else {
      dashes(preview, line, DASH[0], DASH[1]);
      preview.stroke({ width: 0.3, color: 0xffffff });
    }
    // A ruler along one side: a mark every ten metres, longer every fifty.
    const edge = width / 2 + KERB;
    walk(line, RULER, RULER, (markX, markY, alongX, alongY, distance) => {
      const long = Math.round(distance / RULER) % RULER_LONG === 0;
      const end = edge + Math.max(long ? 3 : 1.4, (long ? 9 : 5) * pixel);
      preview.moveTo(markX - alongY * edge, markY + alongX * edge);
      preview.lineTo(markX - alongY * end, markY + alongX * end);
    });
    preview.stroke({ width: Math.max(0.25, 1.5 * pixel), color: INK, alpha: 0.75 });
  }
  const guide = sim.preview_guide();
  if (guide.length > 0) {
    const dash = 7 * pixel;
    dashes(preview, guide, dash, dash);
    preview.stroke({ width: 4 * pixel, color: INK, alpha: 0.5 });
    dashes(preview, guide, dash, dash);
    preview.stroke({ width: 2 * pixel, color: 0xffffff });
  }
  // Faint lines carrying on from the roads that the end lines up with,
  // a little way past it.
  const guides = sim.preview_guides();
  for (let at = 0; at < guides.length; at += 4) {
    const [fromX, fromY, toX, toY] = guides.slice(at, at + 4);
    const run = GUIDE_RUN_ON * pixel;
    const length = Math.hypot(toX - fromX, toY - fromY);
    const line = [fromX, fromY, toX + ((toX - fromX) / length) * run, toY + ((toY - fromY) / length) * run];
    dashes(preview, line, 10 * pixel, 6 * pixel);
    preview.stroke({ width: 1.5 * pixel, color: 0xffffff, alpha: 0.7 });
  }
  const marks = sim.preview_marks();
  drawMarks(marks);
  if (!sim.road_drawing()) {
    const wet = marks[2] === 0 && sim.ground_at(x, y) !== 0;
    if (mode === 'grid' && !wet) return showChips(['Drag out a grid']);
    return showChips([wet ? 'A road starts on dry land' : STARTS[marks[2]]], wet);
  }
  const said = sim.preview_note();
  // What is wrong, in one piece, or each thing there is to say about the
  // road on a chip of its own.
  if (!buildable) return showChips([said], true);
  const snapped = guide.length > 0 || guides.length > 0;
  showChips([...said.split(' · '), ...(snapped ? ['snapped'] : [])]);
}

/** Draws each mark of a preview, as the simulation lays them out. */
function drawMarks(marks: Float32Array) {
  for (let at = 0; at < marks.length; at += 3) {
    const { color: ring, radius, filled } = MARKS[marks[at + 2]];
    drawMark(preview, marks[at], marks[at + 1], radius, ring, filled);
  }
}

/** Draws the roads of a grid or a parallel road previewed, and says what
 *  they are or what is wrong. With nothing to show, says `nothing`. */
function showLayout(nothing: string) {
  const lines = sim.preview_lines();
  if (lines.length === 0) return showChips(nothing ? [nothing] : []);
  const buildable = sim.preview_buildable();
  const color = buildable ? BUILDABLE : REFUSED;
  drawBridges(preview, sim.preview_bridges());
  drawRoad(preview, lines, sim.road_tool_width(), mix(color, INK, 0.45), mix(color, 0xffffff, 0.45), true);
  eachLine(lines, 0, (from, to) => dashes(preview, lines, DASH[0], DASH[1], from, to));
  preview.stroke({ width: 0.3, color: 0xffffff });
  drawMarks(sim.preview_marks());
  const said = sim.preview_note();
  if (!buildable) return showChips([said], true);
  showChips(said.split(' · '));
}

function showHistory() {
  undoButton.setAttribute('aria-disabled', String(!sim.can_undo()));
  redoButton.setAttribute('aria-disabled', String(!sim.can_redo()));
}

/** Call after anything that may have changed the roads. */
function roadsChanged() {
  drawRoads();
  showHistory();
  showPreview();
}

function setTool(next: Tool) {
  tool = next;
  sim.road_stop();
  canvas.dataset.tool = tool;
  for (const button of toolButtons) {
    button.setAttribute('aria-pressed', String(button.dataset.tool === tool));
  }
  roadOptions.hidden = roadModes.hidden = snapButton.hidden = tool !== 'road';
  showRoadModes();
  buildKinds.hidden = buildModels.hidden = buildFacts.hidden = tool !== 'build';
  options.hidden = tool !== 'road' && tool !== 'build';
  showOverlay();
  showPreview();
}

/** Shows what the overlay that is on lays over the map, and the key to it. */
function showOverlay() {
  const overlay = choices('overlay').find((choice) => choice.checked)!.value;
  trafficLayer.visible = overlay === 'traffic';
  congestionLayer.visible = overlay === 'congestion';
  moodLayer.visible = overlay === 'mood';
  overlayKey.hidden = overlay === 'none';
  if (trafficLayer.visible) {
    showKey(overlayKey, 'Time lost on each lane', TRAFFIC_KEY);
    traffic.draw(sim.lane_delays(), map.scale.x);
  }
  if (congestionLayer.visible) {
    showKey(overlayKey, 'How slow each road is', CONGESTION_KEY);
    congestion.draw(sim.road_slowness(), map.scale.x);
  }
  if (moodLayer.visible) {
    showKey(overlayKey, 'How happy each home is', MOODS.map(({ color, name }) => ({ color, words: name })));
    drawMoods();
  }
}

/** The models of the kind of building chosen, in the order of their keys. */
function modelsOfKind(): HTMLInputElement[] {
  const kind = chosen('build-kind');
  return choices('model').filter((model) => catalogue[Number(model.value)].kind === kind);
}

/** Shows the models of the kind of building chosen, and chooses the one of
 *  them that was last chosen. */
function showModels() {
  const kind = chosen('build-kind');
  for (const model of choices('model')) {
    model.parentElement!.hidden = catalogue[Number(model.value)].kind !== kind;
  }
  const models = modelsOfKind();
  const last = models.find((model) => model.value === lastModel[kind]) ?? models[0];
  last.checked = true;
  showFacts();
  showPreview();
}

/** Says under the choice of buildings what the one chosen does. */
function showFacts() {
  buildFacts.textContent = catalogue[chosen('model')].facts.join(' · ');
}

/** The model last chosen of each kind of building. */
const lastModel: string[] = [];

/** Puts up the model chosen beside the road nearest a place in the window,
 *  if it can stand there. */
function placeBuilding(place: { x: number; y: number }) {
  if (!press) return;
  const [x, y] = toMap(place);
  if (sim.build_place(x, y, chosen('model'))) press.placed += 1;
}

/** Ends the stroke of building: what went up can be undone as one. */
function endBuildStroke(placed: number) {
  if (sim.build_end()) {
    const { name } = catalogue[chosen('model')];
    announce(placed === 1 ? `${name} built` : `${placed} buildings built`);
  }
  showHistory();
}

/** Shows what the inspector is looking at, or puts it away. */
function showInspector() {
  const [name, ...rest] = inspecting ? sim.inspect().split('\n') : [''];
  inspecting = name !== '';
  inspector.hidden = !inspecting;
  if (!inspecting) return sim.deselect();
  const text = rest.join('\n');
  if (inspectorName.textContent !== name) inspectorName.textContent = name;
  if (inspectorText.textContent !== text) inspectorText.textContent = text;
  // A building has no places to ring.
  inspectorKey.hidden = rest.length === 0;
}

/** Looks at the car or building under the pointer. */
function inspect() {
  const [x, y] = toMap(pointer!);
  inspecting = sim.pick(x, y, reach());
  showInspector();
  if (inspecting) announce(sim.inspect().replaceAll('\n', ' '));
}

function stopInspecting() {
  inspecting = false;
  showInspector();
}

/** Marks the way ahead of the person being looked at, and their places. */
function drawSelection() {
  selection.clear();
  if (!inspecting) return;
  const pixel = 1 / map.scale.x;
  const route = sim.inspect_route();
  if (route.length >= 4) {
    for (const [width, color] of [
      [Math.max(2.2, 7 * pixel), INK],
      [Math.max(1.2, 4 * pixel), ROUTE],
    ]) {
      polyline(selection, route);
      selection.stroke({ width, color, cap: 'round', join: 'round' });
    }
  }
  const marks = sim.inspect_marks();
  for (let at = 0; at < marks.length; at += 3) {
    const here = marks[at + 2] === 0;
    const radius = Math.max(here ? 5 : 8.5, 9 * pixel);
    for (const [width, color] of [
      [Math.max(1.4, 6 * pixel), INK],
      [Math.max(0.7, 3 * pixel), PLACE_RINGS[marks[at + 2]]],
    ]) {
      selection.circle(marks[at], marks[at + 1], radius);
      selection.stroke({ width, color });
    }
  }
}

function setSnapping(on: boolean) {
  snapping = on;
  snapButton.setAttribute('aria-pressed', String(on));
  showPreview();
}

function undo() {
  if (!sim.undo()) return;
  announce('Undone');
  roadsChanged();
}

function redo() {
  if (!sim.redo()) return;
  announce('Redone');
  roadsChanged();
}

/** One click of the road tool at the pointer. Returns whether it built. */
function roadClick(): boolean {
  const [x, y] = toMap(pointer!);
  const wasDrawing = sim.road_drawing();
  const built = sim.road_click(x, y, reach(), assisted(), held.shift, chosen('road-type') / 3.6);
  if (built) announce('Road built');
  // Read the reason out only when the click was an attempt to build.
  else if (wasDrawing) announce(sim.preview_note());
  roadsChanged();
  return built;
}

/** Builds the grid dragged out from where the press started to the
 *  pointer. */
function gridBuild(from: [number, number]) {
  const [x, y] = toMap(pointer!);
  const built = sim.grid_build(from[0], from[1], x, y, chosen('spacing'), reach(), assisted(), chosen('road-type') / 3.6);
  announce(built ? 'Streets built' : sim.preview_note());
}

/** Builds the road beside the one the pointer is near. */
function parallelBuild() {
  const [x, y] = toMap(pointer!);
  const built = sim.parallel_build(x, y, chosen('spacing'), chosen('road-type') / 3.6);
  announce(built ? 'Road built' : sim.preview_note());
}

/** Picks how the road tool draws, with the road tool in hand. Picking the
 *  one already in use goes back to drawing single roads. */
function setRoadMode(mode: RoadMode) {
  if (tool !== 'road') setTool('road');
  const value = roadMode() === mode ? 'road' : mode;
  choose('road-mode', { index: choices('road-mode').findIndex((choice) => choice.value === value) });
}

/** The spacing matters only to a grid or a parallel road. */
function showRoadModes() {
  spacings.hidden = tool !== 'road' || roadMode() === 'road';
}

roadModes.addEventListener('change', () => {
  sim.road_stop();
  showRoadModes();
});

for (const button of toolButtons) {
  button.addEventListener('click', () => setTool(button.dataset.tool as Tool));
}
snapButton.addEventListener('click', () => setSnapping(!snapping));
undoButton.addEventListener('click', undo);
redoButton.addEventListener('click', redo);
// The choice of buildings, from what the simulation says can be built.
buildModels.append(
  ...catalogue.map(({ name, kind }, model) => {
    const label = document.createElement('label');
    label.className = 'choice';
    const input = Object.assign(document.createElement('input'), {
      type: 'radio',
      name: 'model',
      value: String(model),
    });
    const key = document.createElement('kbd');
    key.textContent = String(1 + catalogue.slice(0, model).filter((other) => other.kind === kind).length);
    label.append(input, name, key);
    return label;
  }),
);
buildKinds.addEventListener('change', showModels);
buildModels.addEventListener('change', () => {
  lastModel[chosen('build-kind')] = String(chosen('model'));
  showFacts();
});
showModels();
chooseLanes();
options.addEventListener('change', chooseLanes);
options.addEventListener('change', showPreview);
overlays.addEventListener('change', showOverlay);
inspectorClose.addEventListener('click', stopInspecting);

// Arrow keys move between the tools where the browser does not do it itself.
if (!('focusGroup' in HTMLElement.prototype)) {
  const toolbar = find('#tools');
  const items = [...toolbar.querySelectorAll('button')];
  const makeCurrent = (current: Element) => {
    for (const item of items) item.tabIndex = item === current ? 0 : -1;
  };
  makeCurrent(items[0]);
  toolbar.addEventListener('focusin', (event) => makeCurrent(event.target as Element));
  toolbar.addEventListener('keydown', (event) => {
    const at = items.indexOf(event.target as HTMLButtonElement);
    const steps: Record<string, number> = {
      ArrowRight: at + 1,
      ArrowLeft: at - 1,
      Home: 0,
      End: items.length - 1,
    };
    if (at < 0 || !(event.key in steps)) return;
    event.preventDefault();
    items[(steps[event.key] + items.length) % items.length].focus();
  });
}

setTool(tool);

/** Zooms to `zoom` pixels per metre, as near as the limits allow, and puts
 *  the place on the map that was at `from` in the window at `to`. */
function moveCamera(from: { x: number; y: number }, to: { x: number; y: number }, zoom: number) {
  const [x, y] = toMap(from);
  zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
  map.scale.set(zoom);
  map.position.set(to.x - x * zoom, to.y - y * zoom);
  cameraMoved = true;
  showPreview();
}

canvas.addEventListener(
  'wheel',
  (event) => {
    event.preventDefault();
    // Keep the point under the cursor where it is.
    const cursor = { x: event.offsetX, y: event.offsetY };
    moveCamera(cursor, cursor, map.scale.x * Math.exp(-event.deltaY * 0.0015));
  },
  { passive: false },
);

/** The point between the first two fingers on the map and how far apart
 *  they are, px. */
function pinch() {
  const [a, b] = [...fingers.values()];
  // Never 0 apart, so that one spread can be divided by another.
  const spread = Math.max(1, Math.hypot(a.x - b.x, a.y - b.y));
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, spread };
}

/** Calls off what the pointer that is down was doing, so that nothing is
 *  built when it lifts. */
function callOffPress() {
  if (!press) return;
  // A road that this press started goes. One that was being drawn before
  // it stays.
  if (press.startedRoad) sim.road_stop();
  // Buildings that went up before now stay.
  if (press.placing) endBuildStroke(press.placed);
  press = null;
  canvas.removeAttribute('data-panning');
  showPreview();
}

function track(event: PointerEvent | KeyboardEvent) {
  held.shift = event.shiftKey;
  held.alt = event.altKey;
}

canvas.addEventListener('pointerdown', (event) => {
  if (event.pointerType === 'touch') {
    fingers.set(event.pointerId, { x: event.offsetX, y: event.offsetY });
    if (fingers.size > 1) {
      // A second finger means the two are there to move the map. No tool
      // is at work under either of them.
      pointer = null;
      return callOffPress();
    }
  }
  if (press) return;
  track(event);
  canvas.setPointerCapture(event.pointerId);
  pointer = { x: event.offsetX, y: event.offsetY };
  // Any button but the main one moves the map, as does the main one with
  // no tool in hand.
  const pans = event.button !== 0 || tool === 'look';
  press = { ...pointer, pans, dragged: false, startedRoad: false, gridFrom: null, placing: false, placed: 0 };
  if (pans) return;
  if (tool === 'road' && roadMode() === 'grid') {
    // The grid is built when the pointer lifts after a drag.
    press.gridFrom = toMap(pointer);
  } else if (tool === 'build') {
    // Nothing goes up until the pointer lifts or drags: a second finger
    // may yet make this a pinch.
    press.placing = true;
  } else if (tool === 'road' && roadMode() === 'road' && !sim.road_drawing()) {
    roadClick();
    press.startedRoad = true;
  } else if (tool === 'bulldoze') {
    // A finger comes down without moving over the map first, so the piece
    // of road under it is found now.
    showPreview();
  }
});

canvas.addEventListener('pointermove', (event) => {
  track(event);
  const here = { x: event.offsetX, y: event.offsetY };
  const finger = fingers.get(event.pointerId);
  if (finger) {
    const before = fingers.size > 1 ? pinch() : null;
    Object.assign(finger, here);
    if (before) {
      // Two fingers: the map follows the point between them, and zooms as
      // they move apart or together.
      const after = pinch();
      return moveCamera(before, after, (map.scale.x * after.spread) / before.spread);
    }
    // A finger left on the map after two moved it does nothing more.
    if (!press) return;
  }
  // Safari reports no `movementX` for a finger, so a drag is measured from
  // where the pointer was.
  const from = pointer ?? here;
  pointer = here;
  if (press) {
    const dragging = press.dragged;
    press.dragged ||= Math.hypot(pointer.x - press.x, pointer.y - press.y) > DRAG_START;
    // A row of buildings: from where the pointer went down, then wherever
    // there is room as it moves along the road.
    if (press.placing && press.dragged) {
      if (!dragging) placeBuilding(press);
      placeBuilding(pointer);
    }
    if (press.pans && press.dragged) {
      map.x += pointer.x - from.x;
      map.y += pointer.y - from.y;
      cameraMoved = true;
      canvas.toggleAttribute('data-panning', true);
    }
  }
  showPreview();
});

canvas.addEventListener('pointerup', (event) => {
  fingers.delete(event.pointerId);
  if (!press) return;
  track(event);
  const { pans, dragged, startedRoad, gridFrom, placing } = press;
  if (placing && !dragged && pointer) placeBuilding(pointer);
  const placed = press.placed;
  press = null;
  canvas.removeAttribute('data-panning');
  if (pans) {
    // A right click that did not move the map stops the road being drawn.
    if (!dragged && event.button === 2) sim.road_stop();
    else if (!dragged && tool === 'look') inspect();
  } else if (placing) {
    endBuildStroke(placed);
  } else if (tool === 'bulldoze') {
    if (!dragged && doomedBuilding && pointer) {
      const [x, y] = toMap(pointer);
      const name = catalogue[sim.building_at(x, y)[5]]?.name;
      if (sim.demolish_building(x, y)) announce(`${name} removed`);
    } else if (!dragged && doomedRoad >= 0) {
      sim.demolish(doomedRoad);
      announce('Road removed');
    }
  } else if (gridFrom) {
    if (dragged) gridBuild(gridFrom);
  } else if (tool === 'road' && roadMode() === 'parallel') {
    if (!dragged) parallelBuild();
  } else if (!startedRoad) {
    roadClick();
  } else if (dragged && roadClick()) {
    // Pressed, dragged and let go: one stroke, one road.
    sim.road_stop();
  }
  roadsChanged();
});

canvas.addEventListener('pointercancel', (event) => {
  fingers.delete(event.pointerId);
  callOffPress();
});
canvas.addEventListener('pointerleave', () => {
  if (press) return;
  pointer = null;
  showPreview();
});
canvas.addEventListener('contextmenu', (event) => event.preventDefault());
canvas.addEventListener('dblclick', () => {
  sim.road_stop();
  showPreview();
});

// Someone who asked their system for less motion starts paused.
let paused = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

function setPaused(now: boolean) {
  paused = now;
  pauseButton.setAttribute('aria-pressed', String(paused));
}

setPaused(paused);
pauseButton.addEventListener('click', () => setPaused(!paused));

const TOOL_KEYS: Record<string, Tool> = { v: 'look', r: 'road', b: 'build', x: 'bulldoze' };
/** The choices that the number keys pick from, by the tool in hand. */
const NUMBERED: Partial<Record<Tool, string>> = { road: 'road-type' };

window.addEventListener('keydown', (event) => {
  track(event);
  const key = event.key.toLowerCase();
  if (event.ctrlKey || event.metaKey) {
    if (key === 'z' || key === 'y') {
      event.preventDefault();
      if (key === 'y' || event.shiftKey) redo();
      else undo();
    }
    return;
  }
  const numbered = NUMBERED[tool];
  if (event.key === 'Escape') {
    // First stop the road being drawn; with none, put the tool down; with
    // no tool in hand, stop looking at whoever was picked.
    if (sim.road_drawing()) sim.road_stop();
    else if (press?.gridFrom) callOffPress();
    else if (tool !== 'look') setTool('look');
    else stopInspecting();
  } else if (key === ' ') {
    // On a button or a choice, the space bar presses it.
    if (event.target instanceof HTMLButtonElement || event.target instanceof HTMLInputElement) return;
    event.preventDefault();
    setPaused(!paused);
  } else if (key === 'b' && tool === 'build') {
    // Pressed again: the next kind of building.
    choose('build-kind', { index: (chosen('build-kind') + 1) % choices('build-kind').length });
  } else if (key === 'g' || key === 'p') {
    setRoadMode(key === 'g' ? 'grid' : 'parallel');
  } else if (key in TOOL_KEYS) {
    setTool(TOOL_KEYS[key]);
  } else if (numbered && key >= '1' && key <= '9') {
    choose(numbered, { index: Number(key) - 1 });
  } else if (tool === 'build' && key >= '1' && key <= '9') {
    const model = modelsOfKind()[Number(key) - 1];
    if (model) choose('model', { index: choices('model').indexOf(model) });
  } else if (key === 'o') {
    const all = choices('overlay');
    choose('overlay', { index: (all.findIndex((choice) => choice.checked) + 1) % all.length });
  } else if (key === 's') {
    setSnapping(!snapping);
  }
  showPreview();
});
window.addEventListener('keyup', (event) => {
  track(event);
  showPreview();
});

/** The clock, and the town in a few chips. */
let shownTown = '';

function showStatus() {
  const [day, time] = sim.clock().split(', ');
  if (clockDay.textContent !== day) clockDay.textContent = day;
  if (clockTime.textContent !== time) clockTime.textContent = time;
  // The last thing the town says about itself is whether it is growing.
  const said = sim.town_status().split(' · ');
  const chips = [...said.slice(0, -1), `${sim.vehicle_count()} cars`, said.at(-1)!];
  const text = chips.join('\n');
  if (text === shownTown) return;
  shownTown = text;
  townChips.replaceChildren(
    ...chips.map((chip) => {
      const item = Object.assign(document.createElement('li'), { className: 'card', textContent: chip });
      item.toggleAttribute('data-warning', chip.startsWith('Not growing'));
      return item;
    }),
  );
}

/** Whether the road chosen is a one-way street. */
function oneWayChosen(): boolean {
  return roadLanes()[1] === 0;
}

// Milestones: the progress card under the town, and the choices that are
// still locked.
const milestone = find('#milestone');
const milestoneBar = find<HTMLProgressElement>('#milestone-bar');
const score = find('#score');
/** The most people the town has had, as last shown. */
let shownMost = -1;
let shownProgress = '';
/** What the next milestone unlocks. */
let unlocks = '';

/** The number of people at which a choice of road or building unlocks, or
 *  0 if it can be had from the start. */
function unlocksAt(choice: HTMLInputElement): number {
  if (choice.name === 'model') return sim.model_unlocks_at(Number(choice.value));
  if (choice.dataset.unlock === 'avenue') return sim.avenue_unlocks_at();
  if (choice.dataset.unlock === 'one-way') return sim.one_way_unlocks_at();
  return 0;
}

/** Disables the choices that the town has not yet unlocked, each saying
 *  when it will, and says which have just unlocked. */
function showLocks(most: number) {
  const unlocked: string[] = [];
  for (const choice of [...choices('road-type'), ...choices('model')]) {
    const at = unlocksAt(choice);
    const locked = most < at;
    const label = choice.parentElement!;
    let lock = label.querySelector<HTMLElement>('.lock');
    if (locked && !lock) {
      lock = Object.assign(document.createElement('small'), { className: 'lock' });
      label.insertBefore(lock, label.querySelector('kbd'));
    }
    if (lock) lock.textContent = locked ? `unlocks at ${at} people` : '';
    label.title = locked ? `Unlocks at ${at} people` : '';
    if (choice.disabled && !locked && shownMost >= 0) unlocked.push(label.textContent!.replace(/\d+$/, '').trim());
    choice.disabled = locked;
  }
  if (unlocked.length > 0) announce(`Unlocked: ${unlocked.join(', ')}`);
}

/** The people in town and how far it is to the next milestone, and how
 *  well the traffic flows. */
function showProgress() {
  const [people, most, next, share, points, drive] = sim.progress();
  if (most !== shownMost) {
    showLocks(most);
    shownMost = most;
    unlocks = sim.next_unlocks();
  }
  const text = [people, next, share, points, Math.round(drive), unlocks].join('/');
  if (text === shownProgress) return;
  shownProgress = text;
  milestone.replaceChildren(
    next > 0 ? `${people} of ${next} people` : `${people} people`,
    Object.assign(document.createElement('small'), {
      textContent: next > 0 ? `At ${next}: ${unlocks}` : 'Everything is unlocked',
    }),
  );
  milestoneBar.value = share;
  score.textContent =
    points < 0
      ? 'Traffic score: nobody has driven yet'
      : `Traffic score ${points}/100 · drives ${Math.round(drive)} s`;
}

showProgress();
showHistory();
showPreview();

// Simulated seconds that have passed but are not yet a whole step.
let owed = 0;
let frames = 0;

app.ticker.add((ticker) => {
  if (!paused) {
    owed += Math.min(ticker.deltaMS / 1000, LONGEST_FRAME) * chosen('speed');
    for (; owed >= stepSeconds; owed -= stepSeconds) sim.step();
  }
  drawTown();
  const count = sim.vehicle_count();
  // A new view every frame: WASM memory moves when it grows.
  const frame = new Float32Array(wasm.memory.buffer, sim.frame_ptr(), count * floats);
  cars.draw(frame, count, floats, owed / stepSeconds, map.scale.x);
  drawSelection();
  // Traffic builds up and clears slowly: twice a second is plenty, and at
  // once when the map is zoomed.
  if (trafficLayer.visible && (frames % 30 === 0 || traffic.zoom !== map.scale.x)) {
    traffic.draw(sim.lane_delays(), map.scale.x);
  }
  if (congestionLayer.visible && (frames % 30 === 0 || congestion.zoom !== map.scale.x)) {
    congestion.draw(sim.road_slowness(), map.scale.x);
  }
  // Moods change more slowly still.
  if (moodLayer.visible && frames % 60 === 0) drawMoods();
  // Words change slowly: a few times a second is plenty.
  if (frames++ % 10 === 0) {
    showStatus();
    showProgress();
    showInspector();
  }
});
