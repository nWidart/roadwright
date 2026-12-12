import { Application, Container, Graphics } from 'pixi.js';
import init, {
  Sim,
  floats_per_vehicle,
  growth_slows_at,
  growth_stops_at,
  lane_width,
  model_reach,
  park_reach,
  pay_floor,
  pay_on_time,
  pay_delivery,
  pavement,
  road_group_count,
  road_group_name,
  road_type_count,
  road_type_group,
  road_type_lanes,
  road_type_name,
  road_type_speed,
  step_seconds,
  vehicle_length,
} from './pkg/sim_wasm.js';
import { drawBuildings, footprint, readCatalogue } from './buildings';
import { find, lessMotion, setText } from './dom';
import { tuneAll } from './tuning';
import { Cars } from './cars';
import { Decks, SHADOW_PER_LEVEL, levelOf, runs, surfaceAt } from './decks';
import { DASH, KERB, LANE_DASH, SOLID_LINE, backwards, dashes, drawRoad, eachLine, lengthOf, polyline, walk, type Points } from './draw';

import { KIND_ICONS, buildingIcons, lineIcon, roadIcon } from './icons';
import { drawTurns, paintArrows, readSigns } from './lanes';
import { Letters } from './letters';
import { LostList, SHOWN, RingLayer, drawRings, listKey, readJunctions, ringReach, type Junction } from './lost-time';
import { JUNCTION_ITEMS, JunctionTool } from './junction';
import { LAYOUT_ITEMS, LayoutTool, layoutUnlocksAt } from './layouts';
import { isNew, resetHints, used } from './hints';
import { setupReference } from './help';
import { BuildingPanel, type Report } from './building-panel';
import { DevConsole } from './dev-console';
import { activeName, sandbox, forgetTown, keepNow, keepTown, keptPeople, openTown, openedWell, townKept, tryAgain, type Camera, type MapName } from './keep';
import { townLibrary } from './library';
import { sandboxDialog, setupSandbox } from './sandbox';
import { desktop, helpPinned, restoreGuide, tip } from './desktop';
import { HistoryPanel } from './history-panel';
import { scenario, scenarioPicker } from './scenarios';
import { MissionCard } from './mission';
import { Pay, dollars, priced } from './pay';
import { actionFor, shortcutKey } from './keys';
import { keys, setupSettings } from './settings';
import { setDeckCount, setLock, tile, type Item } from './strip';
import { TileLayer } from './tiles';
import { Tooltip } from './tooltip';
import { Trees, drawGround, drawTerrain } from './scenery';
import { isMuted, play, setMuted, type SoundName } from './sound';
import { CONGESTION_KEY, TRAFFIC_KEY, TrafficOverlay, showKey } from './traffic';
import {
  AVENUE,
  AVENUE_SPEED,
  BRIDGE,
  BUILDABLE,
  CLOSED,
  GRASS,
  HEDGE,
  INK,
  LEVELS,
  MEETS,
  MOODS,
  PAPER,
  PLACE_RINGS,
  SLOWNESS,
  NOISY,
  REFUSED,
  ROUTE,
  STREET,
  hex,
  mix,
} from './theme';

type Tool = 'look' | 'road' | 'build' | 'junction' | 'layout' | 'bulldoze' | 'clear';
/** How the road tool draws: one road, a block of streets, a road beside
 *  one that is there, roads that are there changed to the kind chosen, or
 *  a lane added along a road. */
type RoadMode = 'road' | 'grid' | 'parallel' | 'upgrade' | 'addlane' | 'reshape';

/** How far the deck of a bridge reaches beyond each side of its road, m. */
const DECK = 1.8;
/** Marks on a road being drawn, by the kind the simulation gives them. */
const MARKS = [
  { color: 0xffffff, radius: 5, filled: false }, // An end in open ground.
  { color: MEETS, radius: 9, filled: false }, // An end on a junction.
  { color: MEETS, radius: 6, filled: true }, // An end on a road.
  { color: 0xffffff, radius: 5, filled: true }, // A crossing: a new junction.
  { color: REFUSED, radius: 12, filled: false }, // Where the problem is.
  { color: LEVELS[1], radius: 4, filled: true }, // Where it goes over or under a road.
];
/** What a road started at the pointer would start on, by the same kinds. */
const STARTS = ['Click to start a road', 'Start at this junction', 'Start on this road'];
/** Models that reach beyond their own ground, by name. */
const PARK = 'Park';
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
 *  controls cover at least, px. */
const TOP_ROOM = 70;
const BOTTOM_ROOM = 150;
/** Zoom limits, in pixels per metre. */
const MIN_ZOOM = 0.2;
const MAX_ZOOM = 40;
/** A label on a new road fades out over the last 1 / this of its time. */
const ROAD_NOTE_FADE = 5;
/** Labels on new roads show only when the map is zoomed in at least this
 *  far, px per m. */
const ROAD_NOTE_ZOOM = 0.5;
/** How far above its road a label on a new road sits, px: room for its
 *  tail, as in the page's style. */
const ROAD_NOTE_TAIL = 9;
/** How many steps a town that was opened runs before it counts as one
 *  that opens. */
const OPENS_AFTER = 50;
/** Longest real time one frame may add to the simulation, s. Keeps a tab
 *  that was in the background from fast-forwarding when it returns. */
const LONGEST_FRAME = 0.1;
/** How many game seconds pass in a second: the speed chosen, or
 *  `roadwrightPace` on the page. The browser check sets that to play on
 *  faster than a player can, so that it waits less. */
const pace = () => (globalThis as { roadwrightPace?: number }).roadwrightPace ?? chosen('speed');

const HELP: Record<Tool, string> = {
  look: 'Click a road, car, building or letter to inspect it. Drag to move the map. Scroll to zoom.',
  get road() { return `Click to start a road, or drag to draw one in a single stroke. Right-drag moves the map. ${keys.road} again: next group.`; },
  get build() { return `Click beside a road to put up a building, or drag along the road for a row. ${keys.build} again: next kind.`; },
  // Says what the way chosen does: see `BULLDOZE_MODES`.
  bulldoze: '',
  // Says what the control chosen does: see `JunctionTool.help`.
  junction: '',
  layout: LayoutTool.HELP,
  clear: 'Paint over cars and trucks to take them off the road. Their drivers get where they were going.',
};
/** The radius of the Clear brush, m: a crossroads at a time. */
const CLEAR_RADIUS = 18;
/** What the Build button says, and the game says, with the deck used up. */
const DECK_EMPTY = 'None left in your building deck. Level up to unlock more.';
const HELP_MODES: Record<Exclude<RoadMode, 'road'>, string> = {
  grid: 'Click corner 1, click to set baseline length & angle, then click to expand grid blocks. Right-click or Esc steps back.',
  parallel: 'Point beside a road and click to build another alongside it, on that side.',
  upgrade:
    'Click a road, or drag along roads, to make them the kind chosen. One-way: they run the way you drag; click one to turn it round.',
  reshape: 'Click a road to bend it, or a junction to move it. Click again to confirm. Esc cancels.',
  addlane: 'Click beside a road where the new lane starts, then click where it ends. Point into a lane the road has already to make it longer. Esc or right-click: start again.',
};
/** The pictures of the tabs of two-way and of one-way roads. */
const TWO_WAY_ICON = 'M11 27V6M5 12l6-6 6 6M21 5v21M15 20l6 6 6-6';
const ONE_WAY_ICON = 'M16 27V6M9 13l7-7 7 7';
/** The shapes of a curve that carries on from a road, as the buttons for
 *  them show them, by the number the simulation gives each. */
const CURVE_SHAPES = [
  { name: 'Short turn', stat: 'A short rounded turn, then a straight road to the pointer', icon: 'M6 27v-6a5 5 0 0 1 5-5h10a5 5 0 0 0 5-5V5' },
  { name: 'Wide curve', stat: 'One wide smooth curve to the pointer', icon: 'M6 27C6 13 26 19 26 5' },
];
/** The sizes of the blocks of a grid, m, as the buttons for them show
 *  them. */
const GRID_DENSITIES = [
  { size: 64, name: 'Narrow', stat: 'Blocks 64 m wide: room for 2 small buildings', icon: 'M6 6h20v20H6zM16 6v20' },
  { size: 92, name: 'Medium', stat: 'Blocks 92 m wide: room for 2 medium buildings', icon: 'M4 8h24v16H4zM16 8v16' },
  { size: 128, name: 'Wide', stat: 'Blocks 128 m wide: room for 2 large buildings', icon: 'M2 10h28v12H2zM16 10v12' },
];
/** The levels a road can be at, as the buttons for them show them. */
const LEVEL_ITEMS = [
  { name: 'Ground', stat: 'Roads on the ground', icon: 'M3 21h26v5H3z' },
  { name: 'Level 1', stat: 'Bridges one level up, over the ground', icon: 'M3 12h26v5H3zM9 17v10M23 17v10' },
  { name: 'Level 2', stat: 'Bridges two levels up, over level 1', icon: 'M3 4h26v5H3zM9 9v18M23 9v18' },
];
/** Guide lines run on past the end of the road being drawn this far, px. */
const GUIDE_RUN_ON = 60;
const HELP_DRAWING =
  'Click to build this piece and carry on. Shift: straight. Alt: no snapping. Esc or right-click: stop.';

const wasm = await init();
tuneAll();
// Before the town is opened, so that a town being opened is marked as
// such for as short a time as can be: see `openTown`.
const app = new Application();
await app.init({
  resizeTo: window,
  background: GRASS,
  antialias: true,
  autoDensity: true,
  resolution: window.devicePixelRatio,
});
// The page's own rules choose the cursor over the map: Pixi would write
// one on the canvas that wins over them.
app.renderer.events.cursorStyles.default = '';
/** A map nobody has seen: the one made up from this is new. */
const newSeed = () => crypto.getRandomValues(new Uint32Array(1))[0];
/** The map that the address links to, if it does: `?map=hamlet` for the
 *  first hamlet, `?seed=N` for the one made up from N. A link starts a new
 *  town on its map. */
const params = new URLSearchParams(location.search);
// Scenarios use the hamlet country. The game bytes carry the challenge
// and its progress, so a kept game needs no special browser storage.
const linkedScenario = scenario(params.get('scenario') ?? '');
const linked: MapName | null =
  linkedScenario || params.get('map') === 'hamlet' ? 'hamlet' : params.has('seed') ? Number(params.get('seed')) >>> 0 : null;
// Only the plain address and the sandbox reopen a save. The sandbox
// keeps its own copy in this tab, even on a map from a link.
const useSave = sandbox || linked === null;
const kept = useSave ? openTown((game) => Sim.load(game)) : 'none';
const opened = typeof kept === 'object' ? kept : null;
/** Only this mode's own town is kept automatically. A regular map from
 *  a link becomes that town on the first edit if none is kept. Replacing
 *  any existing town, even one that failed to open, needs confirmation. */
let mine = opened !== null || (useSave && !townKept());
const mapName: MapName = opened?.town.map ?? linked ?? newSeed();
const sim = opened?.game ?? (linkedScenario && Sim.scenario(linkedScenario.id)) ??
  (mapName === 'hamlet' ? new Sim() : Sim.made_up(mapName));
const currentScenario = scenario(sim.scenario_name());
const scenarios = scenarioPicker(currentScenario);
if (sandbox) {
  sim.unlock_everything();
  sim.set_free_build(true);
}
const stepSeconds = step_seconds();
const floats = floats_per_vehicle();
const roadWidth = 2 * lane_width();
const catalogue = readCatalogue();
/** Every kind of road the road tool lays, by the number the simulation
 *  gives it, and the groups they are in. Speeds are in km/h. */
const roads = Array.from({ length: road_type_count() }, (_, road) => {
  const [forward, backward] = road_type_lanes(road);
  return { name: road_type_name(road), group: road_type_group(road), forward, backward, speed: road_type_speed(road) };
});
const roadGroupNames = Array.from({ length: road_group_count() }, (_, group) => road_group_name(group));
/** The kinds of building, by the number the simulation gives each. */
const KINDS = ['Residential', 'Commercial', 'Offices', 'Production'];
/** How the road tool draws, as the buttons for it show it. */
const ROAD_MODES = [
  { value: 'road', name: 'Curve', stat: 'One road at a time, straight or curved', icon: 'M5 27C9 14 21 19 27 5' },
  { value: 'grid', name: 'Grid', stat: 'Drag out a block of roads', icon: 'M4 11h24M4 21h24M11 4v24M21 4v24' },
  { value: 'parallel', name: 'Parallel', stat: 'A road beside another', icon: 'M4 21 21 4M11 28 28 11' },
  { value: 'upgrade', name: 'Upgrade', stat: 'Change roads to the kind chosen', icon: 'M16 27V7M8 15l8-8 8 8M5 27h22' },
  {
    value: 'addlane',
    name: 'Add lane',
    stat: 'A lane more on one side of a road, from one click to the next',
    icon: 'M7 4v24M16 4v24M21 16h8M25 12v8',
  },
  { value: 'reshape', name: 'Reshape', stat: 'Bend a road or move a junction', icon: 'M4 24Q16 1 28 24M16 5v14M12 9l4-4 4 4' },
] as const;

/** How the bulldozer takes things away: a whole piece at a time, or with a
 *  brush of `radius` m. */
const BULLDOZE_MODES = [
  {
    radius: 0,
    name: 'Piece',
    stat: 'A building or a whole piece of road',
    help: 'Click a building or a piece of road to remove it. Undo brings it back.',
    icon: 'M4 23 28 9M11 8l10 16',
  },
  {
    radius: 6,
    name: 'Small brush',
    stat: '12 m across: the width of a road',
    help: 'Paint over roads to cut them away, a little at a time. Click a building to remove it. Undo brings it back.',
    icon: 'M13 16a3 3 0 1 0 6 0a3 3 0 1 0-6 0',
  },
  {
    radius: 18,
    name: 'Large brush',
    stat: '36 m across: a crossroads at a time',
    help: 'Paint over roads to clear them away in wide strokes. Click a building to remove it. Undo brings it back.',
    icon: 'M5 16a11 11 0 1 0 22 0a11 11 0 1 0-22 0',
  },
];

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
const logisticsLayer = new Graphics();
logisticsLayer.visible = false;
const treeLayer = new Graphics();
const selection = new Graphics();
const preview = new Graphics();
/** Traffic lights and signs. */
const controlLayer = new Graphics();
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
  controlLayer,
  cars.layer,
  buildingLayer,
  moodLayer,
  logisticsLayer,
  treeLayer,
  selection,
  preview,
);

// The country never changes: drawn once.
const treeSpots = sim.trees();
drawGround(ground, treeSpots);
drawTerrain(water, mountains, sim.terrain());
const trees = new Trees(treeLayer, treeSpots);
// Raised roads, over everything on the ground, with the overlays of their
// lanes on them.
const decks = new Decks(sim.highest_level());
map.addChildAt(decks.layer, map.getChildIndex(treeLayer) + 1);
// flatMap, not map: `levels` has nothing at the ground, and flatMap skips it.
const raisedOverlays = decks.levels.flatMap(({ overlays }, level) => {
  const [trafficOn, congestionOn] = [new Graphics(), new Graphics()];
  overlays.addChild(trafficOn, congestionOn);
  return [
    {
      level,
      traffic: new TrafficOverlay(trafficOn, 0.8 * lane_width()),
      congestion: new TrafficOverlay(congestionOn, { at: 1 }, SLOWNESS, 2),
    },
  ];
});
const traffic = new TrafficOverlay(trafficLayer, 0.8 * lane_width());
// Rings over the junctions where drivers lose the most time: one layer on
// the ground, under the raised roads, and one over the cars of each level.
const ringLayers = [new RingLayer(), ...decks.levels.slice(1).map(({ marks }) => marks.addChild(new RingLayer()))];
map.addChildAt(ringLayers[0], map.getChildIndex(decks.layer));
// Arrows along one-way streets, over the road, and the congestion overlay,
// beside the traffic overlay.
const arrowLayer = new Graphics();
map.addChildAt(arrowLayer, map.getChildIndex(stopLines) + 1);
// The turn arrows painted on the lanes before junctions.
const turnArrowLayer = new Graphics();
map.addChildAt(turnArrowLayer, map.getChildIndex(arrowLayer) + 1);
const floatsPerLane = sim.floats_per_lane();
const congestionLayer = new Graphics();
map.addChildAt(congestionLayer, map.getChildIndex(trafficLayer) + 1);
const congestion = new TrafficOverlay(congestionLayer, { at: 1 }, SLOWNESS, 2);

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

/** Show the ground a road or lane would cover, ending at the two cuts. */
function drawGhost(line: Points, width: number, color: number) {
  if (line.length < 4) return;
  polyline(preview, line);
  // A lane only a few pixels wide needs more colour to show on grass.
  const alpha = Math.max(0.34, Math.min(0.65, 3 / (width * map.scale.x)));
  preview.stroke({ width, color, alpha, cap: 'butt', join: 'round' });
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
  const lanes = sim.lanes();
  traffic.setLanes(lanes);
  congestion.setLanes(roads);
  const [laneLevels, roadLevels] = [sim.lane_levels(), sim.road_levels()];
  for (const raised of raisedOverlays) {
    raised.traffic.setLanes(lanes, (lane) => laneLevels[lane] === raised.level);
    raised.congestion.setLanes(roads, (road) => roadLevels[road] === raised.level);
  }
  decks.draw(sim.raised_roads(), sim.raised_junctions(), (layer, lanes) => drawArrows(layer, lanes, INK, 0.55));
  drawOneWays();
  paintArrows(turnArrowLayer, readSigns(sim.turn_arrows(), floatsPerLane));
  if (roads.length === 0) return;

  eachLine(roads, 2, (from, to) => {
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
  // round one no wider than the narrowest road, which rounds off the outside
  // of a corner. A dead end has none: it stops square.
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
  const solid: [number, number][] = [];
  eachLine(markings, 1, (from, to, at) => {
    const kind = markings[at + 1];
    if (kind === 1) polyline(stopLines, markings, from, to);
    else if (kind === 2) dashes(centreLines, markings, LANE_DASH[0], LANE_DASH[1], from, to);
    else if (kind === 3) solid.push([from, to]);
    else dashes(centreLines, markings, DASH[0], DASH[1], from, to);
  });
  centreLines.stroke({ width: 0.3, color: INK, alpha: 0.32 });
  // Where lanes part or join at a fork, and between lanes that lead
  // different ways before a junction: as thin as the line between lanes,
  // and a little stronger.
  for (const [from, to] of solid) polyline(centreLines, markings, from, to);
  centreLines.stroke({ width: 0.3, color: INK, alpha: SOLID_LINE });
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
  const all = plots();
  drawClosed(all);
  trees.clearBuildings(all.map(({ plot }) => plot));
  trees.draw();
  if (moodLayer.visible) drawMoods();
  hearHomes();
}

/** How many homes the town had put up by itself when last heard, or -1. */
let heardHomes = -1;

/** A soft bell for a home that went up by itself, where it can be seen. */
function hearHomes() {
  const [count, mapX, mapY] = sim.homes_grown();
  const fresh = heardHomes >= 0 && count > heardHomes;
  heardHomes = count;
  if (!fresh) return;
  const { x, y } = map.toGlobal({ x: mapX, y: mapY });
  if (x >= 0 && y >= 0 && x <= app.screen.width && y <= app.screen.height) play('grow', { x });
}

/** Greys out the places of work that closed. */
function drawClosed(all: { plot: number[] }[]) {
  const closed = sim.closed_buildings();
  for (const at of closed) buildingLayer.poly(all[at].plot);
  if (closed.length > 0) buildingLayer.fill({ color: CLOSED, alpha: 0.7 });
}

/** The ground that each building stands on, and its model. */
function plots(): { plot: number[]; x: number; y: number; model: number }[] {
  const all = [];
  for (let at = 0; at < buildings.length; at += 6) {
    const [x, y, facing, model, width, depth] = [
      buildings[at],
      buildings[at + 1],
      buildings[at + 2],
      buildings[at + 3],
      buildings[at + 4],
      buildings[at + 5],
    ];
    all.push({ plot: footprint(x, y, facing, width, depth), x, y, model });
  }
  return all;
}

/** The happiness overlay: every home in the colour of how happy those who
 *  live there are, and a ring round each park as far as it keeps homes
 *  happy. */
function drawMoods() {
  const all = plots();
  moodLayer.clear();
  const field = ['access', 'noise', 'air'].indexOf(overlay);
  if (field >= 0) {
    const effects = sim.building_effects();
    all.forEach(({ plot }, i) => {
      const value = effects[i * 3 + field];
      const color = value < 0 ? 0xb4babb : value === 0 ? 0x51cf66 : value < 0.1 ? 0xffd43b : 0xee4a3c;
      moodLayer.poly(plot).fill({ color }).stroke({ width: 0.8, color: INK, join: 'round' });
    });
    return;
  }
  const moods = sim.building_moods();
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

/** The height of the window between the cards along the top and the bars
 *  at the bottom, px, and the middle of it. The cards that reach over the
 *  middle, or within `reach` px of it, count: in a narrow window they
 *  stack down it. */
function viewMiddle(reach = 0): { x: number; y: number; height: number } {
  const x = app.screen.width / 2;
  const top = [...document.querySelectorAll('#top .card')]
    .map((card) => card.getBoundingClientRect())
    .filter((box) => box.width > 0 && box.left <= x + reach && box.right >= x - reach)
    .reduce((top, box) => Math.max(top, box.bottom), TOP_ROOM);
  const height = Math.max(120, app.screen.height - top - BOTTOM_ROOM);
  return { x, y: top + height / 2, height };
}

function fitMap() {
  let [l, t, r, b] = [left, top, right, bottom];
  if (l > r) {
    // No roads yet on a fresh map: frame the unlocked starting tile.
    const info = sim.tile_info();
    const ox = info[1] ?? 220;
    const oy = info[2] ?? 480;
    const half = (info[3] ?? 1040) * 0.42;
    [l, t, r, b] = [ox - half, oy - half, ox + half, oy + half];
  }
  const middle = viewMiddle();
  // Keep the western district clear of the mission card.
  const inset = currentScenario && desktop.matches ? 350 : 0;
  const zoom = Math.min(
    (app.screen.width - inset) / (r - l + 2 * MARGIN),
    middle.height / (b - t + 2 * MARGIN),
  );
  map.scale.set(zoom);
  map.position.set(middle.x + inset / 2 - (zoom * (l + r)) / 2, middle.y - (zoom * (t + b)) / 2);
}

/** Where the camera is, to keep with the town: null while the map is
 *  fitted to the window. */
function camera(): Camera | null {
  if (!cameraMoved) return null;
  const [x, y] = toMap({ x: app.screen.width / 2, y: app.screen.height / 2 });
  return { x, y, zoom: map.scale.x };
}

drawRoads();
fitMap();
// A town that was kept shows the part of it that the player left, if any
// of its roads are in that part: nobody is left looking at grass.
if (opened?.town.camera) {
  const { x, y } = opened.town.camera;
  const zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, opened.town.camera.zoom));
  const [wide, high] = [app.screen.width / 2 / zoom, app.screen.height / 2 / zoom];
  if (x + wide > left && x - wide < right && y + high > top && y - high < bottom) {
    map.scale.set(zoom);
    map.position.set(app.screen.width / 2 - x * zoom, app.screen.height / 2 - y * zoom);
    cameraMoved = true;
  }
}
app.renderer.on('resize', () => {
  if (!cameraMoved) fitMap();
});

// Controls.
const toolButtons = [...document.querySelectorAll<HTMLButtonElement>('#tools [data-tool]')];
const overlays = find('#overlays');
const overlayButton = find<HTMLButtonElement>('#overlay-button');
const overlayKey = find('#overlay-key');
const snapButton = find<HTMLButtonElement>('#snap');
const flipButton = find<HTMLButtonElement>('#flip');
const slipLaneButton = find<HTMLButtonElement>('#slip-lane');
/** What the slip lane button says it does, on or off. */
const slipLaneStat = (on: boolean) =>
  on
    ? 'On: a slip road gets a lane beside it, to slow down or speed up in'
    : 'Off: a slip road leaves straight from the kerb lane, or joins straight into it';
slipLaneButton.dataset.stat = slipLaneStat(true);
const holdButton = find<HTMLButtonElement>('#hold');
const holdRadius = find('#hold-radius');
const holdLess = find<HTMLButtonElement>('#hold-less');
const holdMore = find<HTMLButtonElement>('#hold-more');
const undoButton = find<HTMLButtonElement>('#undo');
const redoButton = find<HTMLButtonElement>('#redo');
const tilesButton = find<HTMLButtonElement>('#tiles-button');
const tilesBadge = find('#tiles-badge');
const buildBadge = find('#build-badge');
const buildButton = find<HTMLButtonElement>('[data-tool="build"]');
const hintsButton = find<HTMLButtonElement>('#hints');
const options = find('#options');
const roadGroups = find('#road-groups');
const roadOptions = find('#road-options');
const roadTools = find('#road-tools');
const roadModes = find('#road-modes');
const roadLevels = find('#road-levels');
const spacings = find('#spacings');
const buildKinds = find('#build-kinds');
const buildModels = find('#build-models');
const junctionItems = find('#junction-items');
const layoutItems = find('#layout-items');
const bulldozeModes = find('#bulldoze-modes');
const caption = find('#caption');
const townChips = find('#town');
const townWarning = find('#town-warning');
const statsButton = find<HTMLButtonElement>('#stats-button');
const mapLink = find<HTMLAnchorElement>('#map-link');
mapLink.textContent = currentScenario?.name ?? (mapName === 'hamlet' ? 'The first hamlet' : `Map ${mapName}`);
mapLink.href = currentScenario?.href ?? (mapName === 'hamlet' ? '?map=hamlet' : `?seed=${mapName}`);
const newMapLink = find<HTMLAnchorElement>('#new-map');
newMapLink.href = `?seed=${newSeed()}`;
const keepNote = find('#keep-note');
const keepRetry = find<HTMLButtonElement>('#keep-retry');
const keepThis = find<HTMLButtonElement>('#keep-this');
const keepClose = find<HTMLButtonElement>('#keep-note-close');
const keepInstead = find<HTMLDialogElement>('#keep-instead');
const stats = find('#stats');
const clockDay = find('#clock-day');
const clockTime = find('#clock-time');
const inspector = find('#inspector');
const inspectorName = find('#inspector-name');
const inspectorText = find('#inspector-text');
const inspectorKey = find('#inspector-key');
const inspectorWay = find('#inspector-way');
const follow = find('#follow');
function setFollowing(on: boolean) {
  follow.ariaPressed = String(on);
  setText(follow, on ? 'Stop following' : 'Follow');
}
follow.addEventListener('click', () => {
  setFollowing(follow.ariaPressed !== 'true');
  if (follow.ariaPressed === 'true') {
    const marks = sim.inspect_marks();
    centreOn(marks.at(-3)!, marks.at(-2)!);
  }
});
const inspectorClose = find<HTMLButtonElement>('#inspector-close');
const inspectorBack = find<HTMLButtonElement>('#inspector-back');
const buildingPanel = new BuildingPanel(find('#building-panel'), (model) => modelIconUrls[model], {
  goTo: (x, y) => centreOn(x, y),
  pick: pickPerson,
  move: ({ id, model }) => {
    stopInspecting();
    moving = { id, model };
    showPreview();
    announce('Choose a new spot beside a road. Escape cancels.');
  },
  close: stopInspecting,
});
const pauseButton = find<HTMLButtonElement>('#pause');
const dock = find('#dock');
const help = find('#help');
const note = find('#note');
const roadNotes = find('#road-notes');
/** Where the labels of `roadNotes` go: x and y on the map and the share of
 *  their time left, for each, as `sim.new_roads` gives them. */
let newRoads: Float32Array = new Float32Array(0);
const announcer = find('#announce');
const tooltip = new Tooltip(find('#tip'), [options, find('#road-curve-bar'), find('#grid-bar'), find('#tools')]);
// How tall the dock is, for the CSS: the junction panel stops above it, so
// that the help line shows.
new ResizeObserver(([entry]) =>
  document.body.style.setProperty('--dock-height', `${entry.borderBoxSize[0].blockSize}px`),
).observe(dock);
// The desktop map buttons can wrap as the window or interface scale changes.
new ResizeObserver(([entry]) =>
  document.body.style.setProperty('--actions-height', `${entry.borderBoxSize[0].blockSize}px`),
).observe(find('#map-actions'));
if (/Mac|iPhone|iPad/.test(navigator.platform)) {
  undoButton.dataset.key = '⌘Z';
  redoButton.dataset.key = '⇧⌘Z';
}
const junctions = new JunctionTool(sim, report, () => roadsChanged());
const layouts = new LayoutTool(sim, report);
const letters = new Letters(
  sim,
  (x, y) => map.toGlobal({ x, y }),
  pickLetter,
  (x, y) => centreOn(x, y, PIN_REACH),
  (said, news, x, y) => {
    announce(said);
    // News from the town is a bell where it happened: the bell of a home
    // that went up, higher, for a letter, and the chime of a milestone,
    // softer, for a thank-you.
    const at = { x: map.toGlobal({ x, y }).x };
    if (news === 'letter') play('grow', { ...at, rate: 1.5, gain: 1.5 });
    else play('unlock', { ...at, gain: 0.6 });
  },
  showPreview,
);

const deckTray = find('#deck-tray');
const PLACEMENT_HINTS = ['Any dry land', 'Striped green soil', 'Near mountain', 'Near water'];
let lastDeckLayoutKey = '';
const roadCurveBar = find('#road-curve-bar');
const roadCurves = find('#road-curves');
const gridBar = find('#grid-bar');
const gridDensities = find('#grid-densities');
const levelUpModal = find<HTMLDialogElement>('#level-up-modal');
const luTitle = find('#lu-title');
const luRewards = find('#lu-rewards');
const luBuildingsWrap = find('#lu-buildings-wrap');
const luBuildings = find('#lu-buildings');
const luUnlocksWrap = find('#lu-unlocks-wrap');
const luUnlocks = find('#lu-unlocks');
const luContinue = find<HTMLButtonElement>('#lu-continue');
luContinue.addEventListener('click', () => levelUpModal.close());

let moving: Pick<Report, 'id' | 'model'> | null = null;
let reshapeFrom: [number, number, number] | null = null;
let gridOrigin: [number, number] | null = null;
let gridAxisEnd: [number, number] | null = null;
/** Where on the map the lane being added starts, once clicked. */
let laneFrom: [number, number] | null = null;

function snapGridPoint(origin: [number, number], x: number, y: number): [number, number] {
  const dx = x - origin[0];
  const dy = y - origin[1];
  const dist = Math.hypot(dx, dy);
  if (dist < 1 || !assisted()) return [x, y];
  const step = Math.PI / 12; // 15° increments (includes 0°, 45°, 90°)
  const ang = Math.round(Math.atan2(dy, dx) / step) * step;
  return [origin[0] + Math.cos(ang) * dist, origin[1] + Math.sin(ang) * dist];
}

/** Forgets the clicks of a grid or a lane that is under way. */
function forgetClicks() {
  moving = null;
  reshapeFrom = null;
  gridOrigin = null;
  gridAxisEnd = null;
  laneFrom = null;
}

/** Shows the bar of the way of drawing chosen, if it has one. */
function syncSubBars() {
  roadCurveBar.hidden = !clickByClick();
  gridBar.hidden = !(tool === 'road' && roadMode() === 'grid');
  showDeck();
}

let tool: Tool = 'look';
/** The hint of what was last in hand: see `showPreview`. */
let hintInHand = '';
let snapping = true;
/** What the flip button shows: see `showFlip`. Not offered, as the page
 *  loads. */
let shownFlip = 'false false false';
/** Whether a slip road gets a lane beside it. */
let slipLane = true;
/** The radius the hold button shows: see `showHold`. None yet, as the
 *  page loads. */
let shownHold = -1;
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
  /** Where on the map the pointer went while changing roads, x, y pairs. */
  path: number[] | null;
  /** Whether it is putting up buildings, and how many it has put up. */
  placing: boolean;
  placed: number;
  /** How many vehicles the Clear brush has taken off the road. */
  cleared: number;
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

/** The kind of road chosen. */
function chosenRoad() {
  return roads[chosen('road-type')];
}

/** Tells the road tool the lanes of the kind of road chosen. */
function chooseLanes() {
  const { forward, backward } = chosenRoad();
  sim.set_road_lanes(forward, backward);
}

/** The speed limit of the kind of road chosen, m/s. */
function roadSpeed(): number {
  return chosenRoad().speed / 3.6;
}

function roadMode(): RoadMode {
  return choices('road-mode').find((choice) => choice.checked)!.value as RoadMode;
}

/** Whether the road tool is in hand and draws one road, click by click. */
function clickByClick(): boolean {
  return tool === 'road' && roadMode() === 'road';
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

/** Lines for the reader that are raised together and not yet read out. */
let toSay: string[] = [];

/** Reads `message` out. Lines raised together, such as the day's card and
 *  a letter that came with it, are read as one: the last does not take
 *  the place of the others. A line with no full stop, such as "Road
 *  built", gets one before the line that follows it. */
function announce(message: string) {
  if (toSay.length === 0) {
    queueMicrotask(() => {
      const ended = (line: string) => (/[.!?]$/.test(line) ? line : `${line}.`);
      announcer.textContent = [...toSay.slice(0, -1).map(ended), toSay.at(-1)].join(' ');
      toSay = [];
    });
  }
  toSay.push(message);
}

/** Says what came of something the player did, and plays its sound where
 *  the pointer is. */
function report(message: string, sound?: SoundName) {
  announce(message);
  if (sound) play(sound, { x: pointer?.x });
}

let shownChips = '';

/** Whether the pointer has moved over the map since the keyboard came to
 *  a pin or a heart. */
let pointerMoved = false;
find('#letter-pins').addEventListener('focus', () => (pointerMoved = false), true);

/** Shows a chip for each of `chips` beside the pointer: what the tool in
 *  hand would do there, or, with `refused`, why it cannot. With `level`,
 *  the first chip is in the colour of that level. A pin or a heart that
 *  the keyboard is on has the note, whatever is in hand, until the
 *  pointer moves over the map: then the player must see what a press
 *  would cost or pull down. */
function showChips(chips: string[], refused = false, level = 0) {
  const found = pointer && pointerMoved ? null : letters.focused();
  if (found) showNote([found.said], false, 0, found);
  else showNote(chips, refused, level, pointer);
}

/** Shows the note with a chip for each of `chips`, beside the place `at`
 *  in the window. */
function showNote(chips: string[], refused: boolean, level: number, at: { x: number; y: number } | null) {
  note.hidden = chips.length === 0 || at === null;
  note.dataset.level = String(level);
  if (at === null || note.hidden) return;
  const text = chips.join('\n');
  if (text !== shownChips) {
    shownChips = text;
    note.replaceChildren(
      ...chips.map((chip) => Object.assign(document.createElement('li'), { textContent: chip })),
    );
  }
  note.toggleAttribute('data-refused', refused);
  // Below and to the right of the pointer, or of the place `at`, or on the
  // other side of it where that would run off the window or under the tools.
  const { x, y } = at;
  const [width, height] = [note.offsetWidth, note.offsetHeight];
  const fitsRight = x + 20 + width < window.innerWidth;
  // The road options and help can take several rows.
  const roadNote = tool === 'road' && at === pointer;
  const bottom = roadNote ? dock.getBoundingClientRect().top - 4 : window.innerHeight - BOTTOM_ROOM;
  const fitsBelow = y + 22 + height < bottom;
  const top = Math.max(4, fitsBelow ? y + 22 : y - 22 - height);
  // Never off the window: on a phone the chips can be nearly as wide as it.
  const left = Math.max(4, Math.min(fitsRight ? x + 20 : x - 20 - width, window.innerWidth - width - 4));
  note.style.translate = `${left}px ${top}px`;
}

/** The key of the thank-you that was pressed: the note holds its line
 *  until the next press, or until the keys move the map. A finger has no
 *  other way to read it. */
let heldThanks: string | null = null;

/** Lets go of the line of the thank-you last pressed. Says whether one
 *  was held. */
function letGoOfThanks(): boolean {
  if (heldThanks === null) return false;
  heldThanks = null;
  showPreview();
  return true;
}

/** With no tool at work under the pointer, the note says the line of the
 *  letter or of the thank-you that the pointer is over with Look in hand,
 *  or that the keyboard is on, or of the thank-you last pressed, and
 *  nothing more. The letter picked says its line in the inspector already. */
function showLetterNote() {
  const at = tool === 'look' && !press ? pointer : null;
  const under = at ? letters.at(at.x, at.y) : null;
  letters.hover(under);
  const found = under ?? letters.focused() ?? letters.byKey(heldThanks);
  const picked = letters.picked?.key;
  const said = found && found.key !== picked ? [found.said] : [];
  showNote(said, false, 0, under ? pointer : found);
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

/** The radius of the bulldozer's brush, m, or 0 if it takes whole pieces. */
function brushRadius(): number {
  return BULLDOZE_MODES[chosen('bulldoze-mode')].radius;
}

/** The colours of road that the bulldozer would take away: its kerb and
 *  its surface. */
const DOOMED = [mix(REFUSED, INK, 0.45), mix(REFUSED, 0xffffff, 0.3)] as const;

/** Shows the brush of `radius` m at x, y, and the roads that a stroke of
 *  it along `stroke`, x, y pairs, would take away. */
function showBrush(stroke: number[], radius: number, x: number, y: number) {
  const pixel = 1 / map.scale.x;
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
  return showChips(priced([`Remove ${Math.max(1, Math.round(length))} m of road`], -shown[0]), true);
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
  const under = press ? [] : sim.clear_brush_preview(new Float32Array([x, y]), CLEAR_RADIUS);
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
  if (press) press.cleared += cleared;
}

/** How to use what is in hand, and the key that counts how often it came
 *  to hand. */
function helpInHand(mode: RoadMode): [string, string] {
  if (tool === 'junction') {
    const control = checked('junction').value;
    return [`junction-${control}`, junctions.help(control)];
  }
  if (tool === 'bulldoze') {
    const way = chosen('bulldoze-mode');
    return [`bulldoze-${way}`, BULLDOZE_MODES[way].help];
  }
  if (tool === 'road' && mode !== 'road') return [`road-${mode}`, HELP_MODES[mode]];
  return [tool, HELP[tool]];
}

/** Redraws what the tool in hand would do where the pointer is. */
function showPreview() {
  preview.clear();
  doomedRoad = -1;
  doomedBuilding = false;
  const mode = roadMode();
  // How to use what is in hand, while it is new, counted each time it
  // comes to hand; what to do next, always.
  const [key, text] = helpInHand(mode);
  if (key !== hintInHand) {
    hintInHand = key;
    used(key);
  }
  const drawing = clickByClick() && sim.road_drawing();
  // What the next click does, while a road is drawn.
  const empty = tool === 'look' && left === Infinity && sim.deck_enabled();
  const hint = drawing ? HELP_DRAWING : empty ? `${keys.road} to draw a street · Drag to pan · Scroll to zoom` : isNew(key) || helpPinned() ? text : '';
  const flip = showFlip();
  const holding = showHold() > 0;
  const extra = [];
  if (flip.free) extra.push(`${keys.flip}: flip the way its traffic runs.`);
  if (flips()) extra.push(`${keys.slip}: slip road with a lane beside it, or with none.`);
  if (clickByClick()) {
    extra.push(holding
      ? `${keys.hold}: let go of the radius. ${keys.smaller} ${keys.larger}: smaller, larger.`
      : `${keys.hold}: hold the radius of a curve.`);
  }
  help.textContent = hint ? [hint, ...extra].join(' ') : '';
  if (moving) help.textContent = 'Click beside a road to move the building · Esc cancels';
  if (pointer === null || (tool === 'look' && !moving) || press?.pans) return showLetterNote();
  // A tool that builds takes no notice of a pin.
  letters.hover(null);
  const [x, y] = toMap(pointer);
  const pixel = 1 / map.scale.x;

  if (tool === 'junction') {
    const [chips, refused] = junctions.preview(preview, checked('junction').value, x, y, reach(), pixel);
    return showChips(chips, refused);
  }

  if (tool === 'layout') {
    const [chips, refused] = layouts.preview(preview, chosen('layout'), x, y, reach(), pixel);
    return showChips(chips, refused);
  }

  if (tool === 'clear') return showClearBrush(x, y);

  if (tool === 'build' || moving) {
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


  if (tool === 'bulldoze') {
    // A click takes a building, but a stroke of the brush that starts on
    // one takes only roads.
    const building = press?.dragged ? [] : sim.building_at(x, y);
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
    return showChips(priced([`Remove ${Math.round(lengthOf(line))} m of road`], -sim.demolish_gives(doomedRoad)), true);
  }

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
  if (mode === 'upgrade') return showUpgrade(press?.path ?? [x, y]);
  if (mode === 'addlane') return showAddLane(x, y);
  if (mode === 'parallel') {
    sim.parallel_preview(x, y, chosen('spacing'), roadSpeed());
    return showLayout('Point beside a road');
  }
  if (mode === 'grid') {
    if (!gridOrigin) {
      drawMark(preview, x, y, 5, BUILDABLE, true);
      return showChips(['Click to start grid baseline']);
    }
    if (!gridAxisEnd) {
      const [p1x, p1y] = snapGridPoint(gridOrigin, x, y);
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
      reach(),
      assisted(),
      roadSpeed(),
    );
    return showLayout('', oneWayChosen());
  }

  sim.road_preview(x, y, reach(), assisted(), held.shift, roadSpeed());
  if (sim.preview_lines().length > 0) {
    return showLayout('', oneWayChosen());
  }
  const buildable = sim.preview_buildable();
  const color = buildable ? BUILDABLE : REFUSED;
  // A running dev server can still have the previous build of the simulation.
  const slipPath = sim.preview_slip_path?.() ?? new Float32Array();
  const slips = sim.preview_slips?.() ?? new Float32Array();
  const line = slipPath.length ? slipPath : sim.preview_line();
  const width = slipPath.length ? lane_width() : sim.road_tool_width();
  const heights = sim.preview_heights();
  const marks = sim.preview_marks();
  // The levels of the ends, in the order they were put down.
  const ends = [heights[0] ?? 0, heights.at(-1) ?? 0];
  const [fromLevel, toLevel] = flip.on ? ends.reverse() : ends;
  if (line.length > 0) {
    drawBridges(preview, sim.preview_bridges());
    eachLine(slips, 3, (from, to) => drawGhost(slips.subarray(from, to), lane_width(), color));
    if (heights.some((height) => height > 0)) drawRamp(line, heights, width, color);
    else drawGhost(line, width, color);
    if (oneWayChosen()) {
      drawArrows(preview, [line.length / 2, ...line], INK, 0.65);
    } else {
      dashes(preview, line, DASH[0], DASH[1]);
      preview.stroke({ width: 0.3, color: INK, alpha: 0.45 });
    }
    // A ruler along one side: a mark every ten metres, longer every fifty.
    // It counts from where the road was started: the far end of the line
    // of a road drawn from its end.
    const edge = width / 2;
    walk(flip.on ? backwards(line) : line, RULER, RULER, (markX, markY, alongX, alongY, distance) => {
      const long = Math.round(distance / RULER) % RULER_LONG === 0;
      const end = edge + Math.max(long ? 3 : 1.4, (long ? 9 : 5) * pixel);
      preview.moveTo(markX - alongY * edge, markY + alongX * edge);
      preview.lineTo(markX - alongY * end, markY + alongX * end);
    });
    preview.stroke({ width: Math.max(0.18, 1.25 * pixel), color: INK, alpha: 0.5 });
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
  const guides = sim.preview_guides();
  for (let at = 0; at < guides.length; at += 4) {
    const [fromX, fromY, toX, toY] = guides.slice(at, at + 4);
    const run = GUIDE_RUN_ON * pixel;
    const length = Math.hypot(toX - fromX, toY - fromY);
    const line = [fromX, fromY, toX + ((toX - fromX) / length) * run, toY + ((toY - fromY) / length) * run];
    dashes(preview, line, 10 * pixel, 6 * pixel);
    preview.stroke({ width: 1.5 * pixel, color: 0xffffff, alpha: 0.7 });
  }
  drawRoadEnds(line, marks, slips, flip.on, width, color);
  if (!sim.road_drawing()) {
    const wet = marks[2] === 0 && sim.ground_at(x, y) !== 0;
    // Where the road would start: the level of the next point, if raised.
    const level = sim.road_level();
    const raised = level > 0 ? [LEVEL_ITEMS[level].name] : [];
    return showChips([...raised, wet ? 'A road starts on dry land' : STARTS[marks[2]]], wet, level);
  }
  hearRuler(lengthOf(line));
  const said = sim.preview_note();
  // The levels it runs between, when it leaves the ground, in a chip of
  // the colour of the higher.
  const level = Math.max(fromLevel, toLevel);
  const levels =
    fromLevel !== toLevel
      ? [`${LEVEL_ITEMS[fromLevel].name} → ${LEVEL_ITEMS[toLevel].name.toLowerCase()}`]
      : level > 0
        ? [LEVEL_ITEMS[level].name]
        : [];
  // What is wrong, in one piece, or each thing there is to say about the
  // road on a chip of its own.
  if (!buildable) return showChips([...levels, said], true, level);
  showChips(priced([...levels, ...said.split(' · ')], sim.preview_cost()), false, level);

}

/** A road being drawn that leaves the ground: its shadow falling further
 *  from it as it climbs, and its surface taking on the colour of each level
 *  it reaches, as raised roads are drawn. */
function drawRamp(line: Float32Array, heights: Float32Array, width: number, color: number) {
  const shadow = Array.from(line, (value, at) => value + heights[at >> 1] * SHADOW_PER_LEVEL);
  polyline(preview, shadow);
  preview.stroke({ width: width + 2 * KERB, color: INK, alpha: 0.4, join: 'round' });
  polyline(preview, line);
  preview.stroke({ width: width + 2 * KERB, color: mix(color, INK, 0.45), cap: 'round', join: 'round' });
  const base = mix(color, 0xffffff, 0.45);
  for (const run of runs(Array.from(heights, (height, at) => [line[2 * at], line[2 * at + 1], height]).flat())) {
    polyline(preview, run.points);
    preview.stroke({ width, color: surfaceAt(base, run.height), cap: 'round', join: 'round' });
  }
}

/** The mark of the ruler that the road being drawn last reached. */
let rulerMark = 0;

/** Ticks as the road being drawn passes each mark of its ruler: higher as
 *  it grows, and louder on the long marks. */
function hearRuler(length: number) {
  const mark = Math.floor(length / RULER);
  if (mark > 0 && mark !== rulerMark) {
    const long = mark % RULER_LONG === 0;
    play('tick', { x: pointer?.x, rate: 1 + Math.min(mark, 30) * 0.02, gain: long ? 1.6 : 1 });
  }
  rulerMark = mark;
}

/** Draws each mark of a preview, as the simulation lays them out. */
function drawMarks(marks: Float32Array, selected: boolean[] = []) {
  for (let at = 0; at < marks.length; at += 3) {
    if (selected[at / 3]) continue;
    const { color: ring, radius, filled } = MARKS[marks[at + 2]];
    drawMark(preview, marks[at], marks[at + 1], radius, ring, filled);
  }
}

/** Draws the roads of a grid, a parallel road or an upgrade previewed,
 *  with the buildings in their way, and says what they are or what is
 *  wrong. With nothing to show, says `nothing`. With `arrows`, one-way
 *  roads show the way they run. Each road is as wide as it will be, and
 *  one-way if it will be, which for an upgrade is not always the kind
 *  chosen: the ring of a roundabout stays one-way. */
function showLayout(nothing: string, arrows = false) {
  const lines = sim.preview_lines();
  if (lines.length === 0) return showChips(nothing ? [nothing] : []);
  const buildable = sim.preview_buildable();
  const color = buildable ? BUILDABLE : REFUSED;
  drawBridges(preview, sim.preview_bridges());
  // Each road's width and 1 if it is one-way, or none if each is of the
  // kind chosen.
  const kinds = sim.preview_line_kinds();
  const oneWay = (line: number) => (kinds.length > 0 ? kinds[2 * line + 1] === 1 : oneWayChosen());
  const width = sim.road_tool_width();
  let road = 0;
  eachLine(lines, 0, (from, to) => {
    drawGhost(lines.subarray(from, to), kinds[2 * road++] ?? width, color);
  });
  // The one-way roads with arrows, the others with a dashed middle.
  const oneWays: number[] = [];
  let line = 0;
  eachLine(lines, 0, (from, to, at) => {
    if (arrows && oneWay(line++)) oneWays.push(...lines.subarray(at, to));
    else dashes(preview, lines, DASH[0], DASH[1], from, to);
  });
  preview.stroke({ width: 0.3, color: INK, alpha: 0.45 });
  drawArrows(preview, oneWays, INK, 0.65);
  drawRoom();
  drawMarks(sim.preview_marks());
  const said = sim.preview_note();
  if (!buildable) return showChips([said], true);
  showChips(priced(said.split(' · '), sim.preview_cost()));
}

/** Draws where a building would stand, or stands, on the preview. */
function drawFootprint(x: number, y: number, facing: number, width: number, depth: number, color: number, pixel: number) {
  preview.poly(footprint(x, y, facing, width, depth));
  preview.fill({ color, alpha: 0.5 }).stroke({ width: 3 * pixel, color: mix(color, INK, 0.45), join: 'round' });
}

/** Draws the buildings in the way of the roads previewed, over them: where
 *  they are pushed back to, in red where they come down, and in violet the
 *  homes the roads would be loud for. */
function drawRoom() {
  const pixel = 1 / map.scale.x;
  const buildings = sim.preview_buildings();
  for (let at = 0; at < buildings.length; at += 6) {
    const [x, y, facing, width, depth, what] = buildings.subarray(at, at + 6);
    drawFootprint(x, y, facing, width, depth, [BUILDABLE, REFUSED, NOISY][what], pixel);
  }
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

/** A bar with a tick at each kerb, as wide as the lane or road. */
function drawSelector(anchorX: number, anchorY: number, outX: number, outY: number, width: number, color: number) {
  const pixel = 1 / map.scale.x;
  const [endX, endY] = [anchorX + outX * width, anchorY + outY * width];
  const tick = Math.max(1.2, 4 * pixel);
  const [tickX, tickY] = [-outY * tick, outX * tick];
  preview
    .moveTo(anchorX, anchorY)
    .lineTo(endX, endY)
    .moveTo(anchorX - tickX, anchorY - tickY)
    .lineTo(anchorX + tickX, anchorY + tickY)
    .moveTo(endX - tickX, endY - tickY)
    .lineTo(endX + tickX, endY + tickY)
    .stroke({ width: Math.max(0.6, 2.5 * pixel), color, cap: 'round' });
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
  const selected = [false, false];
  eachLine(slips, 3, (_from, _to, at) => {
    const end = slips[at + 1];
    drawSelector(marks[end * 3], marks[end * 3 + 1], slips[at + 2], slips[at + 3], lane_width(), color);
    selected[end] = true;
  });
  const end = flipped ? 0 : 1;
  if (line.length >= 4 && marks[3 * end + 2] === 0) {
    const at = flipped ? 0 : line.length - 2;
    const next = flipped ? 2 : at - 2;
    const dx = line[next] - line[at];
    const dy = line[next + 1] - line[at + 1];
    const length = Math.hypot(dx, dy);
    if (length > 0) {
      const [x, y] = [-dy / length, dx / length];
      drawSelector(line[at] - (x * width) / 2, line[at + 1] - (y * width) / 2, x, y, width, color);
      selected[end] = true;
    }
  }
  drawMarks(marks, selected);
}

/** Shows the lane that would be added beside the road at the pointer: a
 *  mark across where it would start, before the first click, and after it
 *  the lane from there to the pointer. */
function showAddLane(x: number, y: number) {
  const [fromX, fromY] = laneFrom ?? [x, y];
  const data = sim.add_lane_preview(fromX, fromY, x, y, reach());
  if (data.length < 7) return showChips([laneFrom ? 'Point along the road' : 'Point beside a road']);
  const buildable = data[0] > 0.5;
  const [cost, anchorX, anchorY, outX, outY, count] = data.subarray(1, 7);
  const strip = data.subarray(7, 7 + count * 2);
  const color = laneFrom && !buildable ? REFUSED : BUILDABLE;
  drawGhost(strip, lane_width(), color);
  drawSelector(anchorX, anchorY, outX, outY, lane_width(), color);
  if (!laneFrom) return showChips(['Click where the lane starts']);
  drawRoom();
  const said = sim.preview_note() || 'Add lane';
  if (!buildable) return showChips([said], true);
  showChips(priced(said.split(' · '), cost));
}

/** The first click starts the lane beside the road at the pointer; the
 *  second adds it from there to the pointer. */
function addLaneClick() {
  if (!pointer) return;
  const [x, y] = toMap(pointer);
  if (!laneFrom) {
    if (sim.add_lane_preview(x, y, x, y, reach()).length < 7) return;
    laneFrom = [x, y];
    play('roadStart', { x: pointer.x });
    return;
  }
  const done = sim.add_lane_build(laneFrom[0], laneFrom[1], x, y, reach());
  report(done ?? sim.preview_note(), done ? 'upgrade' : 'refused');
  if (done) laneFrom = null;
}

function showHistory() {
  undoButton.setAttribute('aria-disabled', String(!sim.can_undo()));
  redoButton.setAttribute('aria-disabled', String(!sim.can_redo()));
  if (sim.can_undo()) townChanged();
}

/** The player changed this game: built something. */
function townChanged() {
  // Once the line that this game is not kept shows, there is no more to do.
  if (mine || !keepThis.hidden) return;
  // The player's first change in a game that is not the kept town. With no
  // town kept, it is the town to keep from now on, whatever is taken back
  // after. A town that is kept stays: the game says that this one is not.
  if (townKept()) showNotKept();
  else makeMine();
}

/** The plain address reopens the regular town. Keep the sandbox address
 *  when replacing a sandbox that did not open. */
function makeMine() {
  mine = true;
  if (!sandbox && location.search) history.replaceState(null, '', location.pathname);
  for (const part of [keepNote, keepThis, keepRetry]) part.hidden = true;
  keepClose.hidden = false;
}

/** Labels the roads built not long ago with how drivers took to them, each
 *  thing said once. */
function showRoadNotes() {
  newRoads = sim.new_roads();
  const notes = sim.new_road_notes();
  while (roadNotes.children.length > notes.length) roadNotes.lastElementChild!.remove();
  while (roadNotes.children.length < notes.length) roadNotes.append(document.createElement('p'));
  notes.forEach((said, index) => {
    const label = roadNotes.children[index] as HTMLElement;
    if (label.textContent !== said) label.textContent = said;
    // The same words over many roads say nothing more: only the newest
    // road keeps them.
    label.hidden = notes.lastIndexOf(said) !== index;
    // Fades out over the last part of its time.
    label.style.opacity = String(Math.min(1, newRoads[index * 3 + 2] * ROAD_NOTE_FADE));
  });
  placeRoadNotes();
}

/** Keeps the labels of new roads over their roads as the map moves. Zoomed
 *  far out they would cover the town, so they hide; where two would
 *  overlap, the newer road keeps its label, and the note by the pointer
 *  wins over both. */
function placeRoadNotes() {
  roadNotes.hidden = map.scale.x < ROAD_NOTE_ZOOM;
  if (roadNotes.hidden) return;
  const labels = [...roadNotes.children] as HTMLElement[];
  if (labels.length === 0) return;
  // Every size is read before any style is written, so that the page is
  // laid out once.
  const sizes = labels.map((label) => [label.offsetWidth, label.offsetHeight]);
  const shown: DOMRect[] = note.hidden ? [] : [note.getBoundingClientRect()];
  for (let index = labels.length - 1; index >= 0; index--) {
    const label = labels[index];
    const { x, y } = map.toGlobal({ x: newRoads[index * 3], y: newRoads[index * 3 + 1] });
    label.style.translate = `${Math.round(x)}px ${Math.round(y)}px`;
    // Where the label is, as its transform puts it above the point.
    const [width, height] = sizes[index];
    const box = new DOMRect(x - width / 2, y - height - ROAD_NOTE_TAIL, width, height);
    const overlaps = shown.some(
      (other) =>
        box.left < other.right && other.left < box.right && box.top < other.bottom && other.top < box.bottom,
    );
    label.style.visibility = overlaps ? 'hidden' : '';
    if (!overlaps) shown.push(box);
  }
}

/** Call after anything that may have changed the roads. */
function roadsChanged() {
  pay.refresh();
  // A road or a home that goes can take a letter with it, or change the
  // way that its writer drives.
  letters.refresh();
  showInspector();
  showRoadNotes();
  drawRoads();
  showHistory();
  showPreview();
}

function setTool(next: Tool) {
  // With the deck used up there is nothing to build: say so, and keep the
  // tool in hand.
  if (next === 'build' && deckLeft() === 0) {
    report(DECK_EMPTY, 'refused');
    return;
  }
  if (next !== tool) {
    // Each tool clicks at its own pitch, so that the ear learns them.
    const at = toolButtons.findIndex((button) => button.dataset.tool === next);
    play('tool', { rate: 0.9 + at * 0.06 });
  }
  tool = next;
  heldThanks = null;
  forgetClicks();
  sim.road_stop();
  // Only the tool in hand has a panel open: the inspector is Look's, the
  // junction panel is the junction tool's.
  if (tool !== 'junction') junctions.open(-1);
  if (tool !== 'look') stopInspecting();
  canvas.dataset.tool = tool;
  for (const button of toolButtons) {
    button.setAttribute('aria-pressed', String(button.dataset.tool === tool));
  }
  for (const [their, picker] of Object.entries(PICKERS)) {
    for (const part of picker.parts) part.hidden = their !== tool;
  }
  showRoadModes();
  if (tool === 'build' && sim.deck_enabled()) {
    const counts = sim.deck_counts();
    if ((counts[chosen('model')] ?? 0) === 0) {
      const first = counts.findIndex((c) => c > 0);
      if (first >= 0) {
        const kind = catalogue[first]?.kind ?? 0;
        choose('build-kind', { index: kind });
        if (PICKERS.build) showGroup(PICKERS.build);
        const input = choices('model').find((c) => Number(c.value) === first);
        if (input) input.checked = true;
      }
    }
  }
  options.hidden = !PICKERS[tool] || (tool === 'build' && sim.deck_enabled());
  showCaption();
  tooltip.hide();
  showOverlay();
  showPreview();
}

let overlay = 'none';
const useBands = [
  { upTo: 1, color: 0xadb5bd, words: 'empty' },
  { upTo: 3, color: 0x4dabf7, words: '1–2' },
  { upTo: 6, color: 0x845ef7, words: '3–5' },
  { upTo: Infinity, color: 0xf06595, words: '6+ vehicles' },
];

/** Shows what the overlay that is on lays over the map, and the key to it. */
function showOverlay() {
  overlay = choices('overlay').find((choice) => choice.checked)!.value;
  trafficLayer.visible = overlay === 'traffic' || overlay === 'usage';
  congestionLayer.visible = overlay === 'congestion';
  logisticsLayer.visible = overlay === 'logistics';
  moodLayer.visible = ['mood', 'access', 'noise', 'air'].includes(overlay);
  overlayKey.hidden = overlay === 'none';
  for (const raised of raisedOverlays) {
    raised.traffic.layer.visible = trafficLayer.visible;
    raised.congestion.layer.visible = congestionLayer.visible;
  }
  if (trafficLayer.visible) {
    if (overlay === 'usage') showKey(overlayKey, 'Vehicles per lane now', useBands);
    else showKey(overlayKey, 'Seconds lost per lane', TRAFFIC_KEY);
    drawTraffic();
  }
  if (congestionLayer.visible) {
    showKey(overlayKey, 'Road speed vs limit', CONGESTION_KEY);
    drawCongestion();
  }
  if (logisticsLayer.visible) {
    showKey(overlayKey, 'Freight supply lines', [
      { color: 0x51cf66, words: 'flowing' },
      { color: 0xffd43b, words: 'delayed' },
      { color: 0xee4a3c, words: 'no deliveries' },
    ]);
    drawLogistics();
  }
  if (moodLayer.visible) {
    if (overlay === 'access') {
      showKey(overlayKey, 'Routes for needed trips', [
        { color: 0xb4babb, words: 'unknown' },
        { color: 0x51cf66, words: 'route exists' },
        { color: 0xee4a3c, words: 'blocked' },
      ]);
    } else if (overlay !== 'mood') {
      showKey(overlayKey, overlay === 'noise' ? 'Noise penalty' : 'Air pollution penalty', [
        { color: 0xb4babb, words: 'N/A' },
        { color: 0x51cf66, words: 'none' },
        { color: 0xffd43b, words: '<10%' },
        { color: 0xee4a3c, words: '≥10% lost' },
      ]);
    } else showKey(overlayKey, 'How happy each home is', MOODS.map(({ color, name }) => ({ color, words: name })));
    drawMoods();
  }
}

/** Draws glowing curved supply lines between producers and consumers. */
function drawLogistics() {
  logisticsLayer.clear();
  const links = sim.supply_links();
  const pixel = 1 / map.scale.x;
  for (let i = 0; i + 4 < links.length; i += 5) {
    const [fx, fy, tx, ty, health] = [links[i], links[i + 1], links[i + 2], links[i + 3], links[i + 4]];
    const color = health >= 0.7 ? 0x51cf66 : health >= 0.3 ? 0xffd43b : 0xee4a3c;
    const dx = tx - fx;
    const dy = ty - fy;
    const dist = Math.hypot(dx, dy);
    if (dist < 1) continue;
    const midX = (fx + tx) / 2 - (dy / dist) * Math.min(40, dist * 0.14);
    const midY = (fy + ty) / 2 + (dx / dist) * Math.min(40, dist * 0.14);
    logisticsLayer
      .moveTo(fx, fy)
      .quadraticCurveTo(midX, midY, tx, ty)
      .stroke({ width: Math.max(2.2, 4.5 * pixel), color: INK, alpha: 0.55, cap: 'round' });
    logisticsLayer
      .moveTo(fx, fy)
      .quadraticCurveTo(midX, midY, tx, ty)
      .stroke({ width: Math.max(1.3, 2.8 * pixel), color, alpha: 0.92, cap: 'round' });
    logisticsLayer.circle(tx, ty, Math.max(3, 5 * pixel)).fill({ color });
  }
}

/** Draws the traffic overlay, on the ground and on each raised level. */
function drawTraffic() {
  const usage = overlay === 'usage';
  const values = usage ? sim.lane_usage() : sim.lane_delays();
  const bands = usage ? useBands : undefined;
  traffic.draw(values, map.scale.x, bands);
  for (const raised of raisedOverlays) raised.traffic.draw(values, map.scale.x, bands);
}

/** Draws the congestion overlay, on the ground and on each raised level. */
function drawCongestion() {
  const slowness = sim.road_slowness();
  congestion.draw(slowness, map.scale.x);
  for (const raised of raisedOverlays) raised.congestion.draw(slowness, map.scale.x);
}

/** The options of a tool in two lines: tabs for its groups, and the things
 *  in the group chosen. Each is a group of radio buttons, by name. `parts`
 *  are what the strip shows while the tool is in hand. `last` holds the
 *  thing last chosen in each group. */
interface Picker {
  /** The radio buttons of its groups, or none for a picker of one group. */
  tabs?: string;
  items: string;
  /** The group of each thing, by its value; or none for a picker of one
   *  group. */
  groupOf?: (item: number) => number;
  /** The City Level each thing unlocks at, by its value; or none for a
   *  picker whose things can all be had from the start. */
  unlocksAt?: (item: number) => number;
  parts: HTMLElement[];
  last: string[];
}

/** The group of a thing of `picker`, by its value. */
const groupOf = (picker: Picker, item: number) => picker.groupOf?.(item) ?? 0;

const PICKERS: Partial<Record<Tool, Picker>> = {
  road: {
    tabs: 'road-group',
    items: 'road-type',
    groupOf: (road) => roads[road].group,
    unlocksAt: (road) => sim.road_type_unlocks_at(road),
    parts: [roadGroups, roadOptions, roadTools],
    last: [],
  },
  build: {
    tabs: 'build-kind',
    items: 'model',
    groupOf: (model) => catalogue[model].kind,
    unlocksAt: (model) => sim.model_unlocks_at(model),
    parts: [buildKinds, buildModels],
    last: [],
  },
  junction: {
    items: 'junction',
    parts: [junctionItems],
    last: [],
  },
  layout: {
    items: 'layout',
    unlocksAt: (value) => layoutUnlocksAt(sim, value),
    parts: [layoutItems],
    last: [],
  },
  bulldoze: {
    items: 'bulldoze-mode',
    parts: [bulldozeModes],
    last: [],
  },
};

/** The group chosen: the first, for a picker with no tabs. */
function groupChosen(picker: Picker): number {
  return picker.tabs ? chosen(picker.tabs) : 0;
}

/** The things in a group, in the order of their keys. */
function itemsOfGroup(picker: Picker, group = groupChosen(picker)): HTMLInputElement[] {
  return choices(picker.items).filter((item) => groupOf(picker, Number(item.value)) === group);
}

/** Shows the things in the group chosen, and chooses the one of them that
 *  was last chosen. */
function showGroup(picker: Picker) {
  const group = groupChosen(picker);
  for (const item of choices(picker.items)) {
    item.parentElement!.hidden = groupOf(picker, Number(item.value)) !== group;
  }
  const items = itemsOfGroup(picker).filter((item) => !item.disabled);
  const last = items.find((item) => item.value === picker.last[group]) ?? items[0];
  if (last) last.checked = true;
}

/** Chooses the next group that is unlocked, or the next choice of a picker
 *  with no tabs. */
function nextGroup(picker: Picker) {
  if (!picker.tabs) {
    const items = choices(picker.items);
    return choose(picker.items, { index: (items.findIndex((item) => item.checked) + 1) % items.length });
  }
  const tabs = choices(picker.tabs);
  const at = tabs.findIndex((tab) => tab.checked);
  const next = [...tabs.slice(at + 1), ...tabs.slice(0, at)].find((tab) => !tab.disabled);
  if (next) choose(picker.tabs, { index: tabs.indexOf(next) });
}

/** Names what is chosen in the tool in hand and says what it is, above the
 *  choices. */
function showCaption() {
  const picker = PICKERS[tool];
  // A road says its speed and lanes in the tooltip of its button only.
  caption.hidden = tool === 'road';
  if (!picker || caption.hidden) return;
  const { name, stat } = checked(picker.items).parentElement!.dataset;
  caption.replaceChildren(Object.assign(document.createElement('strong'), { textContent: name }), ` · ${stat}`);
}

/** Puts up the model chosen beside the road nearest a place in the window,
 *  if it can stand there. */
function placeBuilding(place: { x: number; y: number }) {
  if (!press) return;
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
  if (sim.deck_enabled() && (sim.deck_counts()[chosen('model')] ?? 0) === 0) setTool('look');
}

/** The usual way to work of the writer of the letter picked, as it was when the inspector was last shown: when it was picked, when the
 *  roads last changed, and a few times a second. */
let usualWay: Float32Array | null = null;

/** Shows what the inspector is looking at, or puts it away. */
function showInspector() {
  if (letters.pickedWent) inspecting = false;
  const building = inspecting ? sim.inspect_building() : '';
  if (building) {
    setFollowing(false);
    buildingPanel.show(JSON.parse(building) as Report);
    inspector.hidden = true;
    usualWay = null;
    return;
  }
  buildingPanel.hide();
  const [name, ...rest] = inspecting ? sim.inspect().split('\n') : [''];
  inspecting = name !== '';
  inspector.hidden = !inspecting;
  const letter = inspecting ? letters.picked : null;
  follow.hidden = !inspecting || !sim.inspect_marks().length;
  if (follow.hidden) setFollowing(false);
  const advice = letter ? sim.letter_help() : '';
  usualWay = inspecting && !advice ? sim.inspect_usual_way() : null;
  const unnamed = !usualWay || usualWay.length < 4;
  if (inspectorWay.hidden !== unnamed) inspectorWay.hidden = unnamed;
  if (!inspecting) {
    letters.unpick();
    return sim.deselect();
  }
  inspectorBack.hidden = !cameFrom;
  if (cameFrom) {
    setText(inspectorBack, `‹ ${cameFrom.name}`);
    inspectorBack.ariaLabel = `Back to ${cameFrom.name}`;
  }
  // A blocked trip already says where the writer is in the advice.
  const text = (letter ? [...letters.lines(letter, advice), ...rest.slice(0, letter.home ? 0 : 1)] : rest).join('\n');
  if (inspectorName.textContent !== name) inspectorName.textContent = name;
  if (inspectorText.textContent !== text) inspectorText.textContent = text;
  inspectorKey.hidden = follow.hidden;
}

/** Looks at the car or building under the pointer. */
function inspect() {
  const [x, y] = toMap(pointer!);
  letters.unpick();
  cameFrom = null;
  inspecting = sim.pick(x, y, reach());
  showInspector();
  if (inspecting) {
    announce(sim.inspect().replaceAll('\n', ' '));
    play('look', { x: pointer!.x });
  }
}

/** Fit both ends of a blocked drive between the open cards. */
function showBlockedTrip(home: { x: number; y: number }, work: { x: number; y: number }) {
  const left = find('#mission-card').getBoundingClientRect().right;
  const right = inspector.getBoundingClientRect().left;
  const middle = viewMiddle(PIN_REACH);
  const zoom = Math.min(
    CLOSE_UP,
    (right - left - 80) / Math.max(1, Math.abs(work.x - home.x)),
    (middle.height - 100) / Math.max(1, Math.abs(work.y - home.y)),
  );
  if (zoom < MIN_ZOOM) return centreOn(work.x, work.y, PIN_REACH);
  const centre = map.toGlobal({ x: (home.x + work.x) / 2, y: (home.y + work.y) / 2 });
  moveCamera(centre, { x: (left + right) / 2, y: middle.y }, zoom);
}

/** Looks at the writer of the letter at `place` in the list, with Look in
 *  hand: the inspector is Look's. With `go`, the camera moves to the pin;
 *  without, only if the inspector has come up over it. */
function pickLetter(place: number, go: boolean) {
  openStats(false);
  openOverlays(false);
  if (tool !== 'look') setTool('look');
  cameFrom = null;
  setFollowing(false);
  inspecting = letters.pick(place);
  showInspector();
  const letter = letters.picked;
  if (letter) {
    if (letter.home) showBlockedTrip(letter.home, letter);
    else if (go) centreOn(letter.x, letter.y, PIN_REACH);
    else letters.bring(letter);
    announce(`${inspectorName.textContent} ${inspectorText.textContent!.replaceAll('\n', ' ')}`);
    play('look', { x: map.toGlobal(letter).x });
  }
  heldThanks = null;
  showPreview();
}

/** The building whose panel the person being looked at was opened from,
 *  to go back to. */
let cameFrom: { id: string; name: string } | null = null;

/** Opens a person from the list of the building panel. */
function pickPerson(id: string) {
  const from = buildingPanel.report;
  if (!from || !sim.pick_by_id(id)) return;
  cameFrom = { id: from.id, name: from.name };
  showInspector();
  announce(sim.inspect().replaceAll('\n', ' '));
  play('look');
  inspectorBack.focus();
}

/** Goes back from a person to the building they were picked from, on its
 *  list of people. Returns whether there was one. */
function goBack(): boolean {
  const back = cameFrom && sim.pick_by_id(cameFrom.id);
  cameFrom = null;
  if (!back) return false;
  showInspector();
  play('look');
  return true;
}
inspectorBack.addEventListener('click', goBack);

function finishMove(id: string) {
  moving = null;
  inspecting = sim.pick_by_id(id);
  showInspector();
  showPreview();
  if (inspecting) find<HTMLButtonElement>('.bp-move').focus();
}

function stopInspecting() {
  cameFrom = null;
  if (inspecting) play('close');
  inspecting = false;
  showInspector();
  showPreview();
}

/** The usual way to work of the writer of the letter picked: paper dashes
 *  on ink that move towards work, over the cars and the raised roads. So
 *  it shows on any road and under any overlay, the cars show between the
 *  dashes, and it is not taken for the way ahead of a car, which is one
 *  line. The dashes stand still for a player who asked for less motion. */
function drawWay(way: Float32Array, pixel: number) {
  polyline(selection, way);
  selection.stroke({ width: Math.max(2.4, 8 * pixel), color: INK, cap: 'round', join: 'round' });
  const [dash, gap] = [Math.max(3, 10 * pixel), Math.max(2.2, 7 * pixel)];
  const moved = lessMotion.matches ? 0 : (performance.now() / WAY_PERIOD) % 1;
  walk(way, moved * (dash + gap), dash + gap, (x, y, alongX, alongY) => {
    selection.moveTo(x, y);
    selection.lineTo(x + alongX * dash, y + alongY * dash);
  });
  selection.stroke({ width: Math.max(1.2, 4 * pixel), color: PAPER });
}

/** Marks the way ahead of the person being looked at, and their places:
 *  for the writer of a letter, their usual way to work. */
function drawSelection() {
  selection.clear();
  if (!inspecting) return;
  const pixel = 1 / map.scale.x;
  if (buildingPanel.report) return drawPeopleOf(buildingPanel.report, pixel);
  const route = sim.inspect_route();
  if (usualWay && usualWay.length >= 4) drawWay(usualWay, pixel);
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
  if (follow.ariaPressed === 'true' && marks.length) {
    map.position.set(app.screen.width / 2 - marks.at(-3)! * map.scale.x,
      (app.screen.height - 80) / 2 - marks.at(-2)! * map.scale.y);
    cameraMoved = true;
  }
  for (let at = 0; at < marks.length; at += 3) drawPlace(marks[at], marks[at + 1], marks[at + 2], pixel);
}

/** A ring in the colour of a kind of place, as `Sim.inspect_marks` numbers
 *  them: 0 where someone is now, 1 home, 2 work, 3 where they are going. */
function drawPlace(x: number, y: number, kind: number, pixel: number) {
  const radius = Math.max(kind === 0 ? 5 : 8.5, 9 * pixel);
  for (const [width, color] of [
    [Math.max(1.4, 6 * pixel), INK],
    [Math.max(0.7, 3 * pixel), PLACE_RINGS[kind]],
  ]) {
    selection.circle(x, y, radius);
    selection.stroke({ width, color });
  }
}

/** Draws, for the building in the panel, a line to where each of its people
 *  goes: work for those who live there, home for those who work there.
 *  The person whose row is lit gets a bolder line and a ring where they are
 *  now. */
function drawPeopleOf(report: Report, pixel: number) {
  const [x, y] = report.at;
  // A home's people go to work, and a workplace's come from home.
  const [here, there] = report.kind === 'home' ? [1, 2] : [2, 1];
  const lit = report.people.find((person) => person.id === buildingPanel.hovered);
  // One line and one ring for each place, however many go there.
  const places = new Map<string, [number, number]>();
  for (const person of report.people) if (person.other) places.set(String(person.other), person.other);
  const line = (to: [number, number], bold: boolean) => {
    for (const [width, color] of [
      [Math.max(bold ? 2.4 : 1.4, (bold ? 7 : 4) * pixel), INK],
      [Math.max(bold ? 1.2 : 0.6, (bold ? 4 : 2) * pixel), bold ? ROUTE : PLACE_RINGS[there]],
    ]) {
      selection.moveTo(x, y);
      selection.lineTo(to[0], to[1]);
      selection.stroke({ width, color, cap: 'round', alpha: lit && !bold ? 0.45 : 1 });
    }
  };
  for (const to of places.values()) line(to, false);
  if (lit?.other) line(lit.other, true);
  drawPlace(x, y, here, pixel);
  for (const [px, py] of places.values()) drawPlace(px, py, there, pixel);
  if (lit) drawPlace(lit.now[0], lit.now[1], 0, pixel);
}

function setSnapping(on: boolean) {
  snapping = on;
  snapButton.setAttribute('aria-pressed', String(on));
  snapButton.dataset.stat = on ? 'On: ends line up with roads nearby. Alt: off while held' : 'Off';
  showPreview();
}

/** Whether the road tool is drawing a kind of road that can be flipped: a
 *  one-way road, one at a time. Only such a road can be a slip road, so
 *  the choice of a lane beside one is offered with it. */
function flips(): boolean {
  return clickByClick() && oneWayChosen();
}

/** Shows the flip and slip lane buttons for a one-way road, and on the
 *  flip button whether the road is flipped and whether that can still
 *  change. The flip goes off by itself when the road is finished, so this
 *  is called with each preview. Returns whether the road is flipped, and
 *  whether the player is free to flip it. */
function showFlip(): { on: boolean; free: boolean } {
  const offered = flips();
  const on = offered && sim.road_flipped();
  const free = offered && sim.road_can_flip();
  const key = `${offered} ${on} ${free}`;
  if (key !== shownFlip) {
    shownFlip = key;
    flipButton.hidden = !offered;
    slipLaneButton.hidden = !offered;
    flipButton.setAttribute('aria-pressed', String(on));
    flipButton.setAttribute('aria-disabled', String(!free));
    flipButton.dataset.stat = !free
      ? 'A road keeps its way once a piece of it is built'
      : on
        ? 'On: traffic runs from the pointer to where the road started'
        : 'Off: traffic runs from where the road started to the pointer';
  }
  return { on, free };
}

/** Turns the traffic of the one-way road being drawn round, if no piece
 *  of it is built yet. */
function flipRoad() {
  if (!flips() || !sim.road_can_flip()) return;
  sim.set_road_flipped(!sim.road_flipped());
  announce(sim.road_flipped() ? 'Flipped: traffic runs from the pointer' : 'Traffic runs to the pointer');
  showPreview();
}

function setSlipLane(on: boolean) {
  slipLane = on;
  sim.set_slip_lane(on);
  slipLaneButton.setAttribute('aria-pressed', String(on));
  slipLaneButton.dataset.stat = slipLaneStat(on);
  showPreview();
}

/** The radius held, as the page says it. */
function heldRadius(): string {
  return `${Math.round(sim.road_hold())} m`;
}

/** Shows the hold button while single roads are drawn. While a radius is
 *  held, the button says it, and the buttons beside it make it smaller and
 *  larger. Returns the radius held, m, or 0 with none. */
function showHold(): number {
  const radius = sim.road_hold();
  if (radius !== shownHold) {
    shownHold = radius;
    const on = radius > 0;
    holdButton.setAttribute('aria-pressed', String(on));
    holdRadius.hidden = holdLess.hidden = holdMore.hidden = !on;
    holdRadius.textContent = heldRadius();
    holdButton.dataset.stat = on
      ? `On: a curve has a radius of ${heldRadius()}. The pointer picks its side and how far round it goes`
      : 'Off: a curve goes through the pointer';
  }
  return radius;
}

/** Holds the radius of the curve in the preview, or else the radius held
 *  last, or lets go of it. */
function setHold(on: boolean) {
  if (!clickByClick()) return;
  // With the pointer off the map, no preview is in front of the player.
  sim.set_road_hold(on, pointer !== null);
  announce(on ? `Radius held at ${heldRadius()}` : 'Radius not held');
  showPreview();
}

/** Makes the radius held one step larger, or smaller. */
function stepHold(up: boolean) {
  if (!clickByClick() || sim.road_hold() === 0) return;
  sim.step_road_hold(up);
  announce(`Radius ${heldRadius()}`);
  showPreview();
}

function undo() {
  if (!sim.undo()) {
    if (sim.can_undo()) report(sim.build_note(), 'refused');
    return;
  }
  forgetClicks();
  report('Undone', 'undo');
  roadsChanged();
}

function redo() {
  if (!sim.redo()) {
    if (sim.can_redo()) report(sim.build_note(), 'refused');
    return;
  }
  forgetClicks();
  announce('Redone');
  play('undo', { rate: 1.2 });
  roadsChanged();
}

/** One click of the road tool at the pointer. Returns whether it built. */
function roadClick(): boolean {
  const [x, y] = toMap(pointer!);
  const wasDrawing = sim.road_drawing();
  const built = sim.road_click(x, y, reach(), assisted(), held.shift, roadSpeed());
  // A road started on a raised end carries on at its level.
  const level = choices('road-level')[sim.road_level()];
  if (level) level.checked = true;
  if (built) report('Road built', 'roadBuilt');
  // Read the reason out only when the click was an attempt to build.
  else if (wasDrawing) report(sim.preview_note(), 'refused');
  else if (sim.road_drawing()) play('roadStart', { x: pointer!.x });
  roadsChanged();
  return built;
}

/** Builds the grid dragged out from where the press started to the
 *  pointer. */
function gridBuild(from: [number, number]) {
  const [x, y] = toMap(pointer!);
  const built = sim.grid_build(from[0], from[1], x, y, chosen('spacing'), reach(), assisted(), roadSpeed());
  report(built ? 'Roads built' : sim.preview_note(), built ? 'roadBuilt' : 'refused');
}

/** Builds the road beside the one the pointer is near. */
function parallelBuild() {
  const [x, y] = toMap(pointer!);
  const built = sim.parallel_build(x, y, chosen('spacing'), roadSpeed());
  report(built ? 'Road built' : sim.preview_note(), built ? 'roadBuilt' : 'refused');
}

/** Picks how the road tool draws, with the road tool in hand. Picking the
 *  one already in use goes back to drawing single roads. */
function setRoadMode(mode: RoadMode) {
  if (tool !== 'road') setTool('road');
  const value = roadMode() === mode ? 'road' : mode;
  choose('road-mode', { index: choices('road-mode').findIndex((choice) => choice.value === value) });
}

/** The spacing matters only to a parallel road (grid has its own Density bar). */
function showRoadModes() {
  spacings.hidden = roadMode() !== 'parallel';
  syncSubBars();
}

roadModes.addEventListener('change', () => {
  sim.road_stop();
  forgetClicks();
  showRoadModes();
});

for (const button of toolButtons) {
  button.addEventListener('click', () => setTool(button.dataset.tool as Tool));
}
snapButton.addEventListener('click', () => setSnapping(!snapping));
flipButton.addEventListener('click', flipRoad);
slipLaneButton.addEventListener('click', () => setSlipLane(!slipLane));
holdButton.addEventListener('click', () => setHold(sim.road_hold() === 0));
holdLess.addEventListener('click', () => stepHold(false));
holdMore.addEventListener('click', () => stepHold(true));
undoButton.addEventListener('click', undo);
redoButton.addEventListener('click', redo);
hintsButton.addEventListener('click', bringBackHints);
const reference = setupReference();

/** Shows the help line of every tool again, as for a new player. */
function bringBackHints() {
  resetHints();
  restoreGuide();
  // Count the hint in hand again, as a first use.
  hintInHand = '';
  showPreview();
  announce(help.textContent || 'Hints are back');
}
/** What a road is like, in a few words. */
function roadStat({ forward, backward, speed }: (typeof roads)[number]): string {
  if (backward === 0) return `${speed} km/h · ${forward} lane${forward > 1 ? 's' : ''}`;
  return `${speed} km/h · ${forward}+${backward} lanes`;
}

/** The key of each of `things` in its group: 1 for the first of the group,
 *  and so on. */
function keysInGroups<Thing>(things: Thing[], groupOf: (thing: Thing) => number): string[] {
  return things.map((thing, at) => String(1 + things.slice(0, at).filter((other) => groupOf(other) === groupOf(thing)).length));
}

/** Fills a group of radio buttons named `name` with a button for each item,
 *  and chooses the first. */
function fill(group: HTMLElement, name: string, items: Item[]) {
  group.append(...items.map((item) => tile(name, item)));
  choices(name)[0].checked = true;
}

// The choices of roads and of buildings, from what the simulation says can
// be built.
const roadKeys = keysInGroups(roads, (road) => road.group);
fill(
  roadGroups,
  'road-group',
  roadGroupNames.map((name, group) => {
    const inGroup = roads.filter((road) => road.group === group);
    // Arrows both ways, or one way, so that the tab reads apart from the
    // roads under it.
    const oneWay = inGroup[0].backward === 0;
    const stat = inGroup.map((road) => road.name).join(', ');
    const icon = lineIcon(oneWay ? ONE_WAY_ICON : TWO_WAY_ICON);
    return { value: String(group), name, icon, stat, shortcut: 'road', steps: true, named: true };
  }),
);
fill(
  roadOptions,
  'road-type',
  roads.map((road, at) => ({
    value: String(at),
    name: road.name,
    icon: roadIcon(road.forward, road.backward, road.speed),
    stat: roadStat(road),
    key: roadKeys[at],
  })),
);
fill(
  roadModes,
  'road-mode',
  ROAD_MODES.map(({ icon, ...mode }) => ({
    ...mode, icon: lineIcon(icon), shortcut: mode.value === 'road' ? undefined : mode.value,
  })),
);
fill(
  roadCurves,
  'road-curve',
  CURVE_SHAPES.map(({ icon, ...shape }, at) => ({ ...shape, value: String(at), icon: lineIcon(icon), shortcut: 'curve', steps: true })),
);
sim.set_road_curve_mode(chosen('road-curve'));
roadCurves.addEventListener('change', () => {
  play('choose');
  sim.set_road_curve_mode(chosen('road-curve'));
  showPreview();
});
fill(
  gridDensities,
  'grid-density',
  GRID_DENSITIES.map(({ size, icon, ...density }) => ({ ...density, value: String(size), icon: lineIcon(icon), named: true })),
);
gridDensities.addEventListener('change', () => {
  play('choose');
  showPreview();
});
fill(
  roadLevels,
  'road-level',
  LEVEL_ITEMS.map(({ icon, ...level }, at) => ({
    ...level,
    value: String(at),
    icon: lineIcon(icon, hex(LEVELS[at])),
    shortcut: 'raise lower',
    steps: true,
  })),
);
const modelKeys = keysInGroups(catalogue, (model) => model.kind);
const modelIcons = buildingIcons(app.renderer, catalogue, pavement());
const modelIconUrls = modelIcons.map((c) => c.toDataURL());
fill(
  buildKinds,
  'build-kind',
  KINDS.map((name, kind) => ({
    value: String(kind),
    name,
    icon: lineIcon(KIND_ICONS[kind].path, KIND_ICONS[kind].color),
    stat: catalogue.filter((model) => model.kind === kind).map((model) => model.name).join(', '),
    shortcut: 'build',
    steps: true,
  })),
);
fill(
  buildModels,
  'model',
  catalogue.map(({ name, facts }, model) => ({
    value: String(model),
    name,
    icon: modelIcons[model],
    stat: facts.join(' · '),
    key: modelKeys[model],
  })),
);
fill(junctionItems, 'junction', JUNCTION_ITEMS);
fill(layoutItems, 'layout', LAYOUT_ITEMS);
fill(
  bulldozeModes,
  'bulldoze-mode',
  BULLDOZE_MODES.map(({ name, stat, icon }, at) => ({ value: String(at), name, stat, icon: lineIcon(icon), key: String(at + 1) })),
);
for (const picker of Object.values(PICKERS)) {
  const group = (name: string) => choices(name)[0].closest<HTMLElement>('[role="radiogroup"]')!;
  if (picker.tabs) group(picker.tabs).addEventListener('change', () => showGroup(picker));
  group(picker.items).addEventListener('change', () => {
    picker.last[groupChosen(picker)] = checked(picker.items).value;
  });
  showGroup(picker);
}
chooseLanes();
options.addEventListener('change', chooseLanes);
roadLevels.addEventListener('change', () => {
  const level = chosen('road-level');
  play(level > sim.road_level() ? 'up' : 'down');
  sim.set_road_level(level);
  showPreview();
});
// Any other choice, in the strip, the overlays or the speeds.
for (const strip of [options, overlays, find('#time')]) {
  strip.addEventListener('change', () => play('choose'));
}
options.addEventListener('change', showCaption);
options.addEventListener('change', showPreview);
// The lanes panel goes with the Lanes button.
options.addEventListener('change', () => junctions.chose(checked('junction').value));
overlays.addEventListener('change', (event) => {
  showOverlay();
  // A tap closes the choices. The arrow keys and the overlay shortcut keep them open.
  if (event.isTrusted && !(event.target as Element).matches(':focus-visible')) openOverlays(false);
});
overlayButton.addEventListener('click', () => openOverlays(!overlays.hasAttribute('data-open')));

/** Opens or closes the overlays behind their button, on a phone. Closing
 *  them gives the focus they had back to the button. */
function openOverlays(open: boolean) {
  if (!open && overlays.hasAttribute('data-open') && overlays.contains(document.activeElement)) {
    overlayButton.focus();
  }
  overlays.toggleAttribute('data-open', open);
  overlayButton.ariaExpanded = String(open);
}

/** The glance at the town, the panel it opens and the list beside it. */
const townCards = find('#left');
const townHistory = new HistoryPanel(sim, showClock);
statsButton.addEventListener('click', () => openStats(statsButton.ariaExpanded !== 'true'));

/** Opens or closes the town's numbers. Closing them gives the focus they
 *  had back to the button. */
function openStats(open: boolean) {
  if (!open && stats.contains(document.activeElement)) statsButton.focus();
  stats.hidden = !open;
  if (!open) townHistory.show(false);
  statsButton.ariaExpanded = String(open);
}

// A press anywhere else closes what is open.
document.addEventListener('pointerdown', (event) => {
  const target = event.target as Node;
  // The question leaves the screen as it is.
  if (keepInstead.contains(target) || sandboxDialog.contains(target)) return;
  letGoOfThanks();
  if (!overlayButton.contains(target) && !find('#overlay-choices').contains(target)) openOverlays(false);
  // The clock is left out, so the numbers can stay open while paused.
  if (!townCards.contains(target) && !find('#time').contains(target)) openStats(false);
});

/** Closes the overlays or the town's numbers, if open, for the Escape key.
 *  Returns whether there was one to close. */
function closePopup(): boolean {
  if (overlays.hasAttribute('data-open')) openOverlays(false);
  else if (!stats.hidden) openStats(false);
  else return false;
  return true;
}
/** Takes one step back, for Escape and a right click: first stop the road
 *  being drawn; with none, put the tool down; with no tool in hand, put
 *  away the thank-you line that is held, and then stop looking at whoever
 *  was picked. */
function stepBack() {
  if (moving) finishMove(moving.id);
  else if (reshapeFrom) {
    reshapeFrom = null;
    showPreview();
  } else if (sim.road_drawing()) sim.road_stop();
  else if (gridAxisEnd || gridOrigin) {
    if (gridAxisEnd) gridAxisEnd = null;
    else gridOrigin = null;
    showPreview();
  } else if (laneFrom) {
    laneFrom = null;
    showPreview();
  } else if (press?.gridFrom || press?.path) callOffPress();
  else if (junctions.panel.node >= 0) junctions.panel.back();
  else if (tool !== 'look') setTool('look');
  else if (!letGoOfThanks() && !goBack()) stopInspecting();
}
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

/** Slides the map `x`, `y` pixels across the window. */
function panCamera(x: number, y: number) {
  setFollowing(false);
  map.x += x;
  map.y += y;
  cameraMoved = true;
}

/** How near the camera comes, pixels per metre, to show a place it moves to. */
const CLOSE_UP = 3;
/** How far the pin of a letter reaches to each side of its place, px. */
const PIN_REACH = 20;
/** How long the dashes of a usual way take to move on by one, ms. */
const WAY_PERIOD = 900;

/** Puts the point `x`, `y` on the map in the middle of the window, between
 *  the bars, and zooms in to it if the map is far out. What is shown there
 *  reaches `reach` px to each side: a ring, unless told. */
function centreOn(x: number, y: number, reach?: number) {
  const zoom = Math.max(map.scale.x, CLOSE_UP);
  moveCamera(map.toGlobal({ x, y }), viewMiddle(reach ?? ringReach(zoom)), zoom);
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
  setFollowing(false);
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
  const upgrading = !pans && tool === 'road' && roadMode() === 'upgrade';
  const brushing = !pans && ((tool === 'bulldoze' && brushRadius() > 0) || tool === 'clear');
  const path = upgrading || brushing ? toMap(pointer) : null;
  press = {
    ...pointer,
    pans,
    dragged: false,
    startedRoad: false,
    gridFrom: null,
    path,
    placing: false,
    placed: 0,
    cleared: 0,
  };
  if (pans) return;
  if (tool === 'road' && roadMode() === 'grid') {
    // Three-click grid handled cleanly on pointerup so clicks never fight panning.
  } else if (tool === 'build') {
    // Nothing goes up until the pointer lifts or drags: a second finger
    // may yet make this a pinch.
    press.placing = true;
  } else if (clickByClick() && !sim.road_drawing()) {
    roadClick();
    press.startedRoad = true;
  } else if (tool === 'bulldoze') {
    // A finger comes down without moving over the map first, so the piece
    // of road under it is found now.
    showPreview();
  } else if (tool === 'clear') {
    clearUnder(path!);
  }
});

canvas.addEventListener('pointermove', (event) => {
  pointerMoved = true;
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
    // A point a metre or more on from the last is enough to follow roads.
    const [mapX, mapY] = toMap(pointer);
    const last = press.path?.slice(-2) ?? [];
    if (press.path && Math.hypot(mapX - last[0], mapY - last[1]) >= 1) {
      press.path.push(mapX, mapY);
      // The Clear brush takes what it passes over as it goes: cars move.
      if (tool === 'clear') clearUnder(press.path.slice(-4));
    }
    if (press.pans && press.dragged) {
      panCamera(pointer.x - from.x, pointer.y - from.y);
      canvas.toggleAttribute('data-panning', true);
    }
  }
  showPreview();
});

canvas.addEventListener('pointerup', (event) => {
  fingers.delete(event.pointerId);
  if (!press) return;
  track(event);
  const { pans, dragged, startedRoad, gridFrom, path, placing } = press;
  if (placing && !dragged && pointer) placeBuilding(pointer);
  const { placed, cleared } = press;
  press = null;
  canvas.removeAttribute('data-panning');
  if (pans) {
    // A right click that did not move the map steps back, as Escape does.
    if (!dragged && event.button === 2) {
      stepBack();
    } else if (!dragged && moving && pointer && event.button === 0) {
      const [x, y] = toMap(pointer);
      if (sim.move_building(moving.id, x, y)) {
        report('Building moved', 'place');
        finishMove(moving.id);
      } else {
        sim.move_preview(moving.id, x, y);
        report(sim.build_note(), 'refused');
      }
    } else if (!dragged && tool === 'look' && !moving) {
      // A press on a pin picks its letter. A press on a heart holds its
      // line in the note, and looks at nothing under it.
      const under = pointer ? letters.at(pointer.x, pointer.y) : null;
      if (!under) inspect();
      else if (under.pin >= 0) pickLetter(under.pin, false);
      else heldThanks = under.key;
    }
  } else if (placing) {
    endBuildStroke(placed);
  } else if (tool === 'bulldoze') {
    if (!dragged && doomedBuilding && pointer) {
      const [x, y] = toMap(pointer);
      const name = catalogue[sim.building_at(x, y)[5]]?.name;
      if (sim.demolish_building(x, y)) report(`${name} removed`, 'demolish');
    } else if (!dragged && doomedRoad >= 0) {
      sim.demolish(doomedRoad);
      report('Road removed', 'demolish');
    } else if (path && sim.brush(new Float32Array(path), brushRadius())) {
      report('Road removed', 'demolish');
    }
  } else if (tool === 'clear') {
    if (cleared > 0) report(`${cleared} ${cleared === 1 ? 'vehicle' : 'vehicles'} cleared`, 'demolish');
  } else if (tool === 'junction') {
    if (!dragged && pointer) junctions.click(checked('junction').value, ...toMap(pointer), reach());
  } else if (tool === 'layout') {
    if (!dragged && pointer) layouts.click(chosen('layout'), ...toMap(pointer), reach());
  } else if (tool === 'road' && roadMode() === 'grid') {
    if (!dragged && pointer) {
      const [mx, my] = toMap(pointer);
      if (!gridOrigin) {
        gridOrigin = [mx, my];
        play('roadStart', { x: pointer.x });
      } else if (!gridAxisEnd) {
        const snapped = snapGridPoint(gridOrigin, mx, my);
        if (Math.hypot(snapped[0] - gridOrigin[0], snapped[1] - gridOrigin[1]) >= 12) {
          gridAxisEnd = snapped;
          play('roadStart', { x: pointer.x });
        }
      } else {
        const built = sim.grid_axis_build(
          gridOrigin[0],
          gridOrigin[1],
          gridAxisEnd[0],
          gridAxisEnd[1],
          mx,
          my,
          chosen('grid-density'),
          reach(),
          assisted(),
          roadSpeed(),
        );
        report(built ? 'Grid built' : sim.preview_note(), built ? 'roadBuilt' : 'refused');
        if (built) {
          gridOrigin = null;
          gridAxisEnd = null;
        }
      }
    }
  } else if (gridFrom) {
    if (dragged) gridBuild(gridFrom);
  } else if (path) {
    upgradeBuild(path);
  } else if (tool === 'road' && roadMode() === 'reshape') {
    if (!dragged && pointer) {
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
  } else if (tool === 'road' && roadMode() === 'addlane') {
    if (!dragged) addLaneClick();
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
let paused = lessMotion.matches;

function setPaused(now: boolean) {
  // A tape that stops low and starts high.
  if (now !== paused) play('pause', { rate: now ? 0.85 : 1.15 });
  paused = now;
  pauseButton.setAttribute('aria-pressed', String(paused));
  document.body.toggleAttribute('data-paused', paused);
}

setPaused(paused);
pauseButton.addEventListener('click', () => setPaused(!paused));
// Picking a speed while paused plays at that speed, the one chosen too:
// a click on a radio comes with every way to pick it, a change does not.
find('#time .choices').addEventListener('click', (event) => {
  if (event.target instanceof HTMLInputElement) setPaused(false);
});

const muteButton = find<HTMLButtonElement>('#mute');
const settingsMute = find<HTMLInputElement>('#settings-mute');

function setMute(now: boolean) {
  setMuted(now);
  settingsMute.checked = now;
  muteButton.setAttribute('aria-pressed', String(now));
  announce(now ? 'Sound off' : 'Sound on');
}

settingsMute.checked = isMuted();
settingsMute.addEventListener('change', () => setMute(settingsMute.checked));
muteButton.setAttribute('aria-pressed', String(isMuted()));
muteButton.addEventListener('click', () => setMute(!isMuted()));

const settings = setupSettings(() => {
  openOverlays(false);
  openStats(false);
  panning.clear();
  tooltip.hide();
}, showPreview);

/** Which way the view goes for each held key. Arrows always work too. */
const PAN: Record<string, [number, number]> = {
  up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0],
};
const panning = new Map<string, [number, number]>();
/** How fast the held keys move the map, pixels a second. */
const PAN_SPEED = 700;

/** Moves the map by the keys held, for a frame `seconds` long. */
function panByKeys(seconds: number) {
  let x = 0;
  let y = 0;
  for (const [dx, dy] of panning.values()) {
    x += dx;
    y += dy;
  }
  const length = Math.hypot(x, y);
  if (length === 0) return;
  const step = (PAN_SPEED * seconds) / length;
  panCamera(-x * step, -y * step);
  heldThanks = null;
  // A road being drawn follows the pointer onto the ground now under it,
  // and the note follows the pin that the keyboard is on.
  showPreview();
}

/** Raises the next point of the road `steps` levels, or lowers it, or says
 *  why it cannot go up yet. */
function raise(steps: number) {
  const levels = choices('road-level');
  const next = levels[chosen('road-level') + steps];
  if (!next) return;
  if (next.disabled) return refuseLocked(next);
  choose('road-level', { index: levels.indexOf(next) });
  announce(next.parentElement!.dataset.name!);
}

/** Picks the thing at `number` in the group chosen, or says why it cannot
 *  be picked yet. */
function pickNumber(picker: Picker, number: number) {
  const item = itemsOfGroup(picker)[number - 1];
  if (!item) return;
  if (!item.disabled) return choose(picker.items, { index: choices(picker.items).indexOf(item) });
  refuseLocked(item);
}

/** Says why a choice that is still locked cannot be made. */
function refuseLocked(choice: HTMLInputElement) {
  const label = choice.parentElement!;
  tooltip.flash(label);
  report(`${label.dataset.name}: ${label.dataset.lock}`, 'refused');
}

/** Starts a new town at the map address `href`, in place of the one
 *  kept. */
function restart(href: string) {
  if (sandbox) throw new Error('Exit the sandbox before restarting.');
  forgetTown();
  location.assign(href);
}

const devConsole = new DevConsole([
  {
    name: 'unlock',
    about: 'Unlocks every road and building',
    run: () => {
      sim.unlock_everything();
      return 'Everything is unlocked.';
    },
  },
  {
    name: 'free',
    args: '[on|off]',
    about: 'Turns free build on or off: roads cost nothing',
    run: ([on]) => {
      if (on !== undefined && on !== 'on' && on !== 'off') throw new Error('Say on or off.');
      if (sandbox) throw new Error('Roads are always free in the sandbox.');
      pay.setFree(on === undefined ? !sim.free_build() : on === 'on');
      return `Free build ${sim.free_build() ? 'on' : 'off'}.`;
    },
  },
  {
    name: 'budget',
    args: '<dollars>',
    about: 'Adds dollars to the budget, or takes them away below zero',
    run: ([amount]) => {
      const added = Number(amount);
      if (!Number.isInteger(added)) throw new Error('Say how many dollars, such as budget 1000.');
      sim.add_budget(added);
      return `The crew has ${dollars(sim.budget())}.`;
    },
  },
  {
    name: 'restart',
    args: '[new|hamlet|<seed>]',
    about: 'Starts a new town on this map, a new map, the hamlet or map <seed>. The town kept is lost',
    run: ([on]) => {
      if (on === undefined) restart(mapLink.href);
      else if (on === 'new') restart(newMapLink.href);
      else if (on === 'hamlet') restart('?map=hamlet');
      else if (/^\d+$/.test(on)) restart(`?seed=${Number(on) >>> 0}`);
      else throw new Error('Say new, hamlet or a seed number.');
    },
  },
]);

window.addEventListener('keydown', (event) => {
  track(event);
  // A dialog keeps its keys to itself.
  if (levelUpModal.open && event.key === 'Escape') {
    event.preventDefault();
    levelUpModal.close();
    return;
  }
  if (event.defaultPrevented || event.isComposing || document.querySelector('dialog[open]')) return;
  const target = event.target;
  if (target instanceof HTMLElement && (target.isContentEditable ||
    target.closest('select, textarea, input:not([type=radio]):not([type=checkbox])'))) return;
  const key = event.key;
  // Buttons and choices keep their space bar and arrow keys.
  if ((key === ' ' || key.startsWith('Arrow')) && target instanceof Element && target.closest('button, input')) return;
  const action = actionFor(keys, shortcutKey(event));
  if (document.body.hasAttribute('data-watch')) {
    if (key === 'Escape' || (action === 'watch' && !event.repeat)) {
      event.preventDefault();
      document.body.removeAttribute('data-watch');
      statsButton.focus();
    }
    return;
  }
  if (action === 'watch' && !event.repeat) {
    event.preventDefault();
    closePopup();
    setTool('look');
    stopInspecting();
    panning.clear();
    tooltip.hide();
    document.body.setAttribute('data-watch', '');
    return;
  }
  if (event.code === 'Backquote' && !event.ctrlKey && !event.metaKey && !event.altKey) {
    event.preventDefault();
    devConsole.toggle();
    return;
  }
  // Alt changes snapping even when the pointer stays still.
  if (event.altKey) return showPreview();
  if (event.ctrlKey || event.metaKey) {
    const key = event.key.toLowerCase();
    if (key === 'z' || key === 'y') {
      event.preventDefault();
      if (key === 'y' || event.shiftKey) redo();
      else undo();
    }
    return;
  }
  const direction = key.startsWith('Arrow') ? key.slice(5).toLowerCase() : action;
  if (direction && PAN[direction]) {
    event.preventDefault();
    panning.set(event.code || key, PAN[direction]);
    return;
  }
  const picker = PICKERS[tool];
  const mode = ROAD_MODES.find(mode => mode.value !== 'road' && mode.value === action);
  if (action) event.preventDefault();
  if (key === 'Escape') {
    if (!closePopup()) stepBack();
  } else if (action === 'pause') {
    setPaused(!paused);
  } else if (picker && action === tool) {
    // The key of the tool in hand, pressed again: its next group.
    nextGroup(picker);
  } else if (tool === 'road' && roadMode() === 'road' && action === 'curve') {
    choose('road-curve', { index: 1 - chosen('road-curve') });
  } else if (mode) {
    setRoadMode(mode.value);
  } else if (tool === 'road' && (action === 'raise' || action === 'lower')) {
    raise(action === 'raise' ? 1 : -1);
  } else if (action && toolButtons.some(button => button.dataset.tool === action)) {
    setTool(action as Tool);
  } else if (picker && /^[1-9]$/.test(key)) {
    pickNumber(picker, Number(key));
  } else if (action === 'tiles' && !tilesButton.hidden) {
    tilesButton.click();
  } else if (action === 'overlay') {
    const all = choices('overlay');
    choose('overlay', { index: (all.findIndex((choice) => choice.checked) + 1) % all.length });
  } else if (action === 'snap') {
    setSnapping(!snapping);
  } else if (action === 'flip') {
    flipRoad();
  } else if (action === 'slip' && flips()) {
    setSlipLane(!slipLane);
    announce(slipLane ? 'Slip lane on' : 'Slip lane off');
  } else if (action === 'hold') {
    setHold(sim.road_hold() === 0);
  } else if (action === 'smaller' || action === 'larger') {
    stepHold(action === 'larger');
  } else if (action === 'hints') {
    bringBackHints();
  } else if (action === 'mute') {
    setMute(!isMuted());
  }
  showPreview();
});
window.addEventListener('keyup', (event) => {
  track(event);
  panning.delete(event.code || event.key);
  showPreview();
});
// A key let go in another window never comes back up here.
window.addEventListener('blur', () => panning.clear());

/** The clock, and the town in a few lines for the panel the glance at it
 *  opens. */
let shownTown = '';

function showClock(clock = sim.clock()) {
  const [day, time] = clock.split(', ');
  setText(clockDay, day);
  setText(clockTime, time);
}

function showStatus() {
  showClock();
  // The last thing the town says about itself is whether it is growing.
  const said = sim.town_status().split(' · ');
  // The glance has the people and how happy they are.
  const rest = said.slice(1, -1).filter((chip) => !chip.endsWith('% happy'));
  const chips = [...rest, `${sim.vehicle_count()} cars`];
  if (!sim.deck_enabled()) chips.push(said.at(-1)!);
  const text = chips.join('\n');
  if (text === shownTown) return;
  shownTown = text;
  townChips.replaceChildren(...chips.map((chip) => Object.assign(document.createElement('li'), { textContent: chip })));
  townWarning.textContent = said.at(-1)!;
}

/** The worst junctions, as last asked, and what the list of them says. */
let worstJunctions: Junction[] = [];
let shownLost = '';
const lostList = new LostList(find('#lost-time'), ({ x, y }) => centreOn(x, y));
const pay = new Pay(sim, centreOn, announce, showPreview);

// Large map tile boundaries & interactive "+" unlock pins.
const tileLayer = new TileLayer(sim, find('#tile-pins'), (tx, ty) => {
  if (sim.unlock_tile(tx, ty)) {
    play('unlock');
    announce('Map tile unlocked!');
    tileLayer.draw();
    showTilesBadge();
    showPreview();
  } else {
    play('refused');
    announce('No tile unlock tokens left. Clear the current City Level to earn one.');
  }
});
map.addChildAt(tileLayer.layer, map.getChildIndex(preview));
tileLayer.draw();

function showTilesBadge() {
  const info = tileLayer.info();
  tilesButton.hidden = !info.enabled;
  tilesBadge.hidden = info.tokens <= 0;
  tilesBadge.textContent = String(info.tokens);
}
showTilesBadge();

tilesButton.addEventListener('click', () => {
  const next = !tileLayer.isOpen();
  tileLayer.setOpen(next);
  tilesButton.setAttribute('aria-pressed', String(next));
  play('choose');
  if (next && sandbox) return announce('All map tiles are open in the sandbox.');
  announce(next ? 'Map tile view on: click a green + tile to unlock it' : 'Map tile view off');
});


function selectDeckBuilding(modelIdx: number) {
  setTool('build');
  const kind = catalogue[modelIdx]?.kind ?? 0;
  choose('build-kind', { index: kind });
  if (PICKERS.build) showGroup(PICKERS.build);
  const modelInput = choices('model').find((c) => Number(c.value) === modelIdx);
  if (modelInput) {
    modelInput.checked = true;
    modelInput.dispatchEvent(new Event('change', { bubbles: true }));
  }
  showDeck();
  showPreview();
}

/** How many buildings are left in the deck to place, or null when there is
 *  no deck (free build). */
function deckLeft(): number | null {
  return sim.deck_enabled() ? sim.deck_counts().reduce((sum, count) => sum + count, 0) : null;
}

function showDeck() {
  const enabled = sim.deck_enabled();
  const counts = enabled ? sim.deck_counts() : null;
  // The Build button counts what is left to place.
  const left = counts && counts.reduce((sum, count) => sum + count, 0);
  buildBadge.hidden = !left;
  buildBadge.textContent = String(left ?? 0);
  buildButton.dataset.stat = left === null ? '' : left === 0 ? DECK_EMPTY : `${left} to place`;
  for (const input of choices('model')) {
    const idx = Number(input.value);
    setDeckCount(input.parentElement!, counts ? counts[idx] ?? 0 : null);
  }
  // Keep the remaining buildings close to the Build tool.
  const activeModel = tool === 'build' ? chosen('model') : -1;
  const remaining: { idx: number; count: number }[] = [];
  if (counts) {
    for (let i = 0; i < counts.length; i++) {
      if (counts[i] > 0) remaining.push({ idx: i, count: counts[i] });
    }
  }
  const trayTool = tool === 'build' || (!desktop.matches && (tool === 'look' || tool === 'bulldoze'));
  const hidden = !enabled || remaining.length === 0 || !trayTool;
  deckTray.hidden = hidden;
  if (hidden) {
    lastDeckLayoutKey = '';
    return;
  }
  // Only rebuild the DOM when the actual remaining building counts change;
  // rebuilding on every frame destroys buttons mid-hover and swallows clicks.
  const layoutKey = remaining.map((r) => `${r.idx}:${r.count}`).join(',');
  if (layoutKey === lastDeckLayoutKey) {
    for (const btn of deckTray.querySelectorAll<HTMLButtonElement>('.deck-card')) {
      btn.setAttribute('aria-pressed', String(Number(btn.dataset.model) === activeModel));
    }
    return;
  }
  lastDeckLayoutKey = layoutKey;
  const cards = remaining.map(({ idx, count }) => {
    const model = catalogue[idx];
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'deck-card';
    btn.dataset.model = String(idx);
    if (count > 1) btn.dataset.stacked = 'true';
    btn.setAttribute('aria-pressed', String(idx === activeModel));
    btn.title = `${model.name} (${PLACEMENT_HINTS[model.placement] ?? 'Dry land'}) — click to place`;
    const iconWrap = document.createElement('span');
    iconWrap.className = 'dc-icon';
    if (modelIconUrls[idx]) {
      const img = document.createElement('img');
      img.src = modelIconUrls[idx];
      img.alt = '';
      img.draggable = false;
      iconWrap.append(img);
    }
    const meta = document.createElement('span');
    meta.className = 'dc-meta';
    const name = document.createElement('span');
    name.className = 'dc-name';
    name.textContent = model.name;
    const hint = document.createElement('span');
    hint.className = 'dc-hint';
    hint.dataset.place = String(model.placement);
    hint.textContent = PLACEMENT_HINTS[model.placement] ?? 'Dry land';
    meta.append(name, hint);
    const badge = document.createElement('span');
    badge.className = 'dc-count';
    badge.textContent = `×${count}`;
    btn.append(iconWrap, meta, badge);
    btn.addEventListener('click', () => selectDeckBuilding(idx));
    return btn;
  });
  deckTray.replaceChildren(...cards);
}
buildModels.addEventListener('change', () => showDeck());
showDeck();

function showLevelUpPopup(level: number, money: number, tileTokens: number) {
  const lvl = Math.round(level);
  find('#level-up-modal .lu-kicker').textContent = currentScenario && lvl === 2 ? `${currentScenario.name} complete` : 'Level Up!';
  luTitle.textContent = `City Level ${lvl}`;
  luRewards.replaceChildren();
  if (money > 0) {
    const pill = document.createElement('span');
    pill.className = 'lu-pill';
    pill.textContent = `+$${Math.round(money).toLocaleString()}`;
    luRewards.append(pill);
  }
  if (tileTokens > 0) {
    const pill = document.createElement('span');
    pill.className = 'lu-pill tile-pill';
    const n = Math.round(tileTokens);
    pill.textContent = `+${n} Map Tile${n > 1 ? 's' : ''}`;
    luRewards.append(pill);
  }
  const batch = Sim.level_building_batch(lvl);
  luBuildings.replaceChildren();
  for (let i = 0; i + 1 < batch.length; i += 2) {
    const modelIdx = batch[i];
    const count = batch[i + 1];
    const model = catalogue[modelIdx];
    if (!model) continue;
    const card = document.createElement('div');
    card.className = 'lu-bcard';
    const iconWrap = document.createElement('span');
    iconWrap.className = 'lu-icon';
    if (modelIconUrls[modelIdx]) {
      const img = document.createElement('img');
      img.src = modelIconUrls[modelIdx];
      img.alt = '';
      img.draggable = false;
      iconWrap.append(img);
    }
    const text = document.createElement('div');
    const title = document.createElement('strong');
    title.textContent = `${model.name} ×${count}`;
    const sub = document.createElement('small');
    sub.textContent = PLACEMENT_HINTS[model.placement] ?? 'Dry land';
    text.append(title, sub);
    card.append(iconWrap, text);
    luBuildings.append(card);
  }
  luBuildingsWrap.hidden = batch.length === 0;

  const unlocks = Sim.level_unlock_labels(lvl);
  luUnlocks.replaceChildren();
  for (const label of unlocks) {
    const li = document.createElement('li');
    li.textContent = label;
    luUnlocks.append(li);
  }
  luUnlocksWrap.hidden = unlocks.length === 0;
  if (!levelUpModal.open) levelUpModal.showModal();
}

function openBuilding(x: number, y: number, people = false) {
  moving = null;
  openStats(false);
  openOverlays(false);
  if (tool !== 'look') setTool('look');
  letters.unpick();
  cameFrom = null;
  inspecting = sim.pick_building(x, y);
  showInspector();
  if (!inspecting) return;
  centreOn(x, y);
  buildingPanel.focusTab(people);
}

function guidePlayer() {
  if (!sim.deck_enabled() || sim.city_level() !== 1 || inspecting || moving) return tip();
  if (currentScenario) return missionCard.needsBlocks ? tip(currentScenario.tip, () => setTool('road')) : tip();
  const blocked = missionCard.blocked;
  if (blocked) return tip('No route. Inspect the blocked trip and check one-way arrows.', () => openBuilding(...blocked));
  if (left === Infinity) return tip('Draw a two-way street. Click each end, then press Esc.', () => setTool('road'));
  const all = plots();
  const home = all.find(b => b.model === 0);
  if (!home) return tip('Place a home beside the street.', () => selectDeckBuilding(0));
  if (!all.some(b => catalogue[b.model].kind !== 0)) return tip('Add a shop so residents can work and visit.', () => selectDeckBuilding(3));
  if (all.some(b => b.model === 3) && !all.some(b => b.model === 9)) {
    return tip('Place a farm on striped soil. Trucks need a route to the shops.', () => selectDeckBuilding(9));
  }
  if (missionCard.needsBlocks) {
    return tip('Build a side street between homes and jobs. Let a worker drive across the junction.', () => setTool('road'));
  }
  if (worstJunctions.length) {
    const worst = worstJunctions[0];
    return tip('Find the busiest delay. Try a second route.', () => centreOn(worst.x, worst.y));
  }
  const [id, name] = sim.first_resident().split('|');
  if (!name) return tip('Waiting for people to move in. Inspect this home.', () => openBuilding(home.x, home.y, true));
  tip(`Meet ${name}. Follow their first trip.`, () => {
    setTool('look');
    letters.unpick();
    cameFrom = null;
    inspecting = sim.pick_by_id(id);
    showInspector();
    if (inspecting) follow.focus();
  });
}

const missionCard = new MissionCard(sim, {
  goTo: (x, y) => centreOn(x, y),
  building: openBuilding,
  openUnplaced: () => {
    const counts = sim.deck_counts();
    const first = counts.findIndex((c) => c > 0);
    if (first >= 0) selectDeckBuilding(first);
  },
  onLevelUp: (level, money, tileTokens, buildingsAdded) => {
    play('unlock');
    const parts = [`City Level ${Math.round(level)}!`];
    if (money > 0) parts.push(`+$${Math.round(money).toLocaleString()}`);
    if (tileTokens > 0) parts.push(`+${Math.round(tileTokens)} map tile`);
    if (buildingsAdded > 0) parts.push(`+${Math.round(buildingsAdded)} buildings`);
    announce(parts.join(' · '));
    showDeck();
    showTilesBadge();
    tileLayer.draw();
    pay.refresh();
    showLevelUpPopup(level, money, tileTokens);
  },
});
/** Pixels per metre the rings were last drawn for, 0 to draw them again. */
let ringZoom = 0;

function showLostTime() {
  worstJunctions = readJunctions(sim.worst_junctions(SHOWN));
  const key = listKey(worstJunctions);
  if (key === shownLost) return;
  shownLost = key;
  ringZoom = 0;
  lostList.show(worstJunctions);
}

/** Whether the road chosen is a one-way street. */
function oneWayChosen(): boolean {
  return chosenRoad().backward === 0;
}

// Milestones: the progress card under the town, and the choices that are
// still locked.
const milestone = find('#milestone');
const milestoneBar = find<HTMLProgressElement>('#milestone-bar');
const unlockList = find('#unlocks');
const glancePeople = find('#glance-people');
const glanceHappy = find('#glance-happy');
const glanceDrives = find('#glance-drives');
const drivesBar = find('#drives-bar');
const drivesFill = find('#drives-fill');
const drivesText = find('#drives');
const growthSum = find('#growth-sum');
/** The slowest drives the bar shows, as times as long as on empty roads. */
const SLOWEST_SHOWN = 3;
/** The most people the town has had, as last shown. */
let shownMost = -1;
let shownProgress = '';
/** What the next milestone unlocks, by name. */
let unlocks: string[] = [];

/** Locks the choices that the town has not yet unlocked, each saying when
 *  it will, and the groups with nothing unlocked in them, and says which
 *  have just unlocked. */
function showLocks(most: number) {
  const unlocked: string[] = [];
  const lock = (choice: HTMLInputElement, at: number) => setLock(choice.parentElement!, most < at ? { at, most } : null);
  for (const picker of Object.values(PICKERS)) {
    const ats = new Map(choices(picker.items).map((item) => [item, picker.unlocksAt?.(Number(item.value)) ?? 0]));
    for (const [item, at] of ats) {
      if (lock(item, at) && shownMost >= 0) unlocked.push(item.parentElement!.dataset.name!);
    }
    for (const tab of picker.tabs ? choices(picker.tabs) : []) {
      lock(tab, Math.min(...itemsOfGroup(picker, Number(tab.value)).map((item) => ats.get(item)!)));
    }
  }
  // Raised roads, all levels at once.
  const raisedAt = sim.elevation_unlocks_at();
  const raisedNow = choices('road-level').map((level) => level.value !== '0' && lock(level, raisedAt));
  if (raisedNow.some(Boolean) && shownMost >= 0) unlocked.push('Raised roads');
  if (unlocked.length > 0) report(`Unlocked: ${unlocked.join(', ')}`, 'unlock');
}

/** Where on the drives bar drives that take `times` as long as on empty
 *  roads go, in per cent. */
function drivesAt(times: number): string {
  return `${(100 * Math.min(Math.max((times - 1) / (SLOWEST_SHOWN - 1), 0), 1)).toFixed(1)}%`;
}

/** Drives this many times as long as on empty roads stop the town growing. */
const GROWTH_STOPS = growth_stops_at();
find('#drives-stop').style.left = drivesAt(GROWTH_STOPS);
/** Drives longer than this many times as long as on empty roads slow the
 *  town's growth. */
const GROWTH_SLOWS = growth_slows_at();
find('#drives-slows').style.left = drivesAt(GROWTH_SLOWS);

/** The people in town and how far it is to the next milestone, how slow
 *  the drives to work are, how fast the town grows, and whether it has
 *  stopped growing. */
function showProgress() {
  const [people, level, next, commute, drive, happy, growing] = sim.glance();
  const deck = sim.deck_enabled();
  const impact = find('#impact');
  const change = sim.commute_change();
  impact.hidden = !change;
  setText(impact, change);
  setText(find('#transport-pay'), sim.free_build() ? '' :
    `${dollars(pay_floor())} daily + ${dollars(pay_on_time())} per worker on time. ${dollars(pay_delivery())} on delivery · ${sim.delivery_count()} loads to current buildings.`);
  const sum = deck ? missionCard.targets : sim.growth_sum();
  if (level !== shownMost) {
    showLocks(level);
    shownMost = level;
    unlocks = sim.next_unlocks();
    unlockList.replaceChildren(...unlocks.map((name) => Object.assign(document.createElement('li'), { textContent: name })));
  }
  townWarning.hidden = deck || growing === 1;
  const text = [people, deck, level, next, missionCard.goals, commute.toFixed(1), Math.round(drive), Math.round(happy * 100), sum].join('/');
  if (text === shownProgress) return;
  shownProgress = text;
  glancePeople.textContent = `${people} ${people === 1 ? 'person' : 'people'}`;
  glanceHappy.hidden = happy < 0;
  glanceHappy.textContent = `${Math.round(happy * 100)}% happy`;
  glanceDrives.textContent = commute < 0 ? 'no drives yet' : `drives ${commute.toFixed(1)}×`;
  // Warns from where growth starts to slow: the warning chip shows once it stops.
  glanceDrives.toggleAttribute('data-slow', commute > GROWTH_SLOWS);
  milestone.replaceChildren(
    deck ? `City Level ${level} · ${missionCard.goals}/${missionCard.goalCount} goals` : `Sandbox · ${people} people`,
    Object.assign(document.createElement('small'), {
      textContent:
        deck ? `Level ${level + 1} · ${unlocks.length ? 'New roads and tools' : 'More buildings'}`
          : next ? 'City missions off' : 'Everything is unlocked',
    }),
  );
  unlockList.hidden = !deck;
  milestoneBar.hidden = !deck;
  milestoneBar.value = missionCard.goals / missionCard.goalCount;
  drivesBar.hidden = deck;

  drivesFill.style.width = drivesAt(commute);
  drivesBar.toggleAttribute('data-slow', commute >= GROWTH_STOPS);
  drivesText.textContent =
    commute < 0
      ? 'Waiting for commutes or deliveries.'
      : `Commutes and deliveries take ${commute.toFixed(1)}× as long as on empty roads. ` +
        (drive < 0 ? '' : `Completed trips average ${Math.round(drive)} s. `) +
        (deck ? "" : `Growth slows past ${GROWTH_SLOWS.toFixed(1)}× and stops at ${GROWTH_STOPS.toFixed(1)}×`);
  growthSum.textContent = sum;
}

showProgress();
showHistory();
// The first look at the letters, before the game takes a step: a letter
// that the first steps bring is news, one that was there is not.
letters.refresh();
showPreview();

/** Says something about keeping the town, until the player puts it away. */
function showKeepNote(message: string) {
  find('#keep-note-text').textContent = message;
  keepNote.hidden = false;
  announce(message);
}
keepClose.addEventListener('click', () => (keepNote.hidden = true));
keepRetry.addEventListener('click', tryAgain);
/** What the line says where the town that is kept did not open. */
const refused =
  kept === 'failed'
    ? 'The saved town could not be opened. This is a new map.'
    : kept === 'crashed'
      ? 'Your town did not open last time. This is a new map.'
      : null;
if (refused) showKeepNote(refused);
// A town taken for crashed can be opened all the same, for as long as it
// is kept.
keepRetry.hidden = kept !== 'crashed';

/** The town that the browser keeps, in a few words. */
function keptTown(): string {
  if (activeName) return `“${activeName}”`;
  const people = keptPeople();
  if (people === null) return 'The saved town';
  return `Your town of ${people} ${people === 1 ? 'person' : 'people'}`;
}

/** Says that this game is not being kept, and which town is, with the
 *  button that keeps this one instead. The line stays for as long as that
 *  is so: it has no cross. Where the town kept did not open, the line that
 *  said so says this too. */
function showNotKept() {
  keepThis.hidden = false;
  keepClose.hidden = true;
  showKeepNote(refused ? `${refused} It is not kept.` : `This town is not kept. ${keptTown()} is.`);
}

/** The town as it is now, to keep. */
const town = () => ({ map: mapName, camera: camera(), people: sim.glance()[0], game: sim.save() });

find('#towns').hidden = sandbox;
find('#scenario-button').hidden = sandbox;
const library = sandbox ? null : townLibrary(town, () => mine, makeMine);
setupSandbox(mapLink.href, () => mine, town, currentScenario?.name);

// The town is kept by itself only while it is the town the browser keeps.
let fits = true;
keepTown(
  () => (mine ? town() : null),
  (fitted) => {
    if (!fitted && fits) {
      showKeepNote('This town is too large to keep: what you build from now on will be gone when you come back.');
    }
    fits = fitted;
  },
);

// "Keep this one instead" asks first, and names the town that is kept.
// Nothing is written until the answer is yes, so no leaves all as it was.
let pressedOutside = false;
keepThis.addEventListener('click', () => {
  find('#keep-instead-lost').textContent = `${keptTown()} will be replaced.`;
  keepInstead.returnValue = '';
  pressedOutside = false;
  keepInstead.showModal();
});
keepInstead.addEventListener('close', () => {
  const yes = keepInstead.returnValue === 'yes';
  if (yes && keepNow(town)) {
    // This is the kept town from now on, as any other.
    makeMine();
    announce('This town is kept now.');
    return;
  }
  // No, or the town could not be kept, for want of room or after a crash:
  // all is as it was, with the focus on the button.
  if (yes) showKeepNote(`This town could not be kept. ${keptTown()} is still kept.`);
  keepThis.focus();
});
// A click outside the question means no: a press that starts and ends
// on what is behind it. The question is all form inside its edge, so a
// click behind it is on the dialog itself and outside its box.
const outside = ({ clientX: x, clientY: y }: MouseEvent) => {
  const box = keepInstead.getBoundingClientRect();
  return x < box.left || x > box.right || y < box.top || y > box.bottom;
};
keepInstead.addEventListener('pointerdown', (event) => (pressedOutside = outside(event)));
keepInstead.addEventListener('click', (event) => {
  if (event.target === keepInstead && pressedOutside && outside(event)) keepInstead.close();
  pressedOutside = false;
});

// Simulated seconds that have passed but are not yet a whole step.
let owed = 0;
let frames = 0;
/** How many steps a town that was opened has yet to run to count as one
 *  that opens. A crash stops the game before the count is down. */
let onTrial = opened ? OPENS_AFTER : 0;

app.ticker.add((ticker) => {
  const seconds = Math.min(ticker.deltaMS / 1000, LONGEST_FRAME);
  const blocked = levelUpModal.open || settings.open || reference.open || library?.open || sandboxDialog.open || scenarios.open;
  if (!blocked) panByKeys(seconds);
  if (!paused && !blocked) {
    owed += seconds * pace();
    for (; owed >= stepSeconds; owed -= stepSeconds) {
      sim.step();
      townHistory.step();
      if (onTrial > 0 && --onTrial === 0) openedWell();
    }
    pay.pass(seconds);
  }
  drawTown();
  const count = sim.vehicle_count();
  // A new view every frame: WASM memory moves when it grows.
  const frame = new Float32Array(wasm.memory.buffer, sim.frame_ptr(), count * floats);
  cars.draw(frame, count, floats, owed / stepSeconds, map.scale.x, (height) => {
    const level = levelOf(height, decks.highest);
    return level === 0 ? cars.layer : decks.levels[level].cars;
  });
  drawSelection();
  placeRoadNotes();
  letters.place();
  junctions.draw(controlLayer, 1 / map.scale.x);
  if (ringZoom !== map.scale.x) {
    ringZoom = map.scale.x;
    drawRings(ringLayers, worstJunctions, 1 / ringZoom);
  }
  // Traffic builds up and clears slowly: twice a second is plenty, and at
  // once when the map is zoomed.
  if (trafficLayer.visible && (frames % 30 === 0 || traffic.zoom !== map.scale.x)) drawTraffic();
  if (congestionLayer.visible && (frames % 30 === 0 || congestion.zoom !== map.scale.x)) drawCongestion();

  // Moods & logistics change more slowly still.
  if (moodLayer.visible && frames % 60 === 0) drawMoods();
  if (logisticsLayer.visible && frames % 30 === 0) drawLogistics();
  tileLayer.place((wx, wy) => {
    const pt = map.toGlobal({ x: wx, y: wy });
    return [pt.x, pt.y];
  });
  // Words change slowly: a few times a second is plenty.
  if (frames++ % 10 === 0) {
    showStatus();
    showLostTime();
    pay.refresh();
    letters.refresh();
    missionCard.refresh();
    guidePlayer();
    showProgress();
    showDeck();
    showTilesBadge();
    tileLayer.draw();
    showHistory();
    showInspector();
    showRoadNotes();
    junctions.refresh();
  }
});
