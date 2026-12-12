import { Application } from 'pixi.js';
import init, { floats_per_vehicle, lane_width, model_reach, pavement, step_seconds } from './pkg/sim_wasm.js';
import { readCatalogue } from './map/buildings';
import { find, lessMotion, setText } from './dom';
import { tuneAll } from './tuning';
import { levelOf } from './map/decks';
import { KERB, drawRoad, eachLine, lengthOf, polyline, walk } from './map/draw';
import { Letters } from './inspection/letters';
import { LostList, SHOWN, drawRings, listKey, readJunctions, type Junction } from './map/lost-time';
import { JunctionTool } from './junctions/junction';
import { LayoutTool } from './tools/layouts';
import { isNew, resetHints, used } from './hints';
import { setupReference } from './help';
import { BuildingPanel, type Report } from './inspection/building-panel';
import { DevConsole } from './dev-console';
import { sandbox, forgetTown, openedWell } from './towns/keep';
import { sandboxDialog } from './towns/sandbox';
import { helpPinned, restoreGuide, tip } from './desktop';
import { HistoryPanel } from './progress/history-panel';
import { MissionCard } from './progress/mission';
import { Pay, dollars, priced } from './progress/pay';
import { actionFor, shortcutKey } from './keys';
import { keys, setupSettings } from './settings';
import { TileLayer } from './progress/tiles';
import { Tooltip } from './tools/tooltip';
import { isMuted, play, setMuted, type SoundName } from './sound';
import { BUILDABLE, GRASS, INK, PAPER, PLACE_RINGS, REFUSED, ROUTE, mix } from './theme';
import { createScene } from './map/scene';
import { setupCamera, PIN_REACH, BOTTOM_ROOM } from './map/camera';
import { roadPreview } from './tools/preview';
import { Grid } from './tools/grid';
import { setupRoadNotes } from './map/road-notes';
import { setupToolbar, BULLDOZE_MODES, ROAD_MODES } from './tools/toolbar';
import { checked, choices, chosen, choose, itemsOfGroup, nextGroup, roadMode, showGroup, type Picker, type Tool, type RoadMode } from './tools/choices';
import { setupProgress } from './progress/card';
import { setupDeck, DECK_EMPTY } from './progress/deck';
import { startTown } from './towns/session';

/** How close the pointer has to come to a junction or road to attach, px. */
const REACH = 14;
/** The same limit in metres however far the map is zoomed out. */
const LONGEST_REACH = 30;
/** How far the pointer moves with a button down before it is a drag, px. */
const DRAG_START = 6;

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

const HELP_MODES: Record<Exclude<RoadMode, 'road'>, string> = {
  grid: 'Click corner 1, click to set baseline length & angle, then click to expand grid blocks. Right-click or Esc steps back.',
  parallel: 'Point beside a road and click to build another alongside it, on that side.',
  upgrade:
    'Click a road, or drag along roads, to make them the kind chosen. One-way: they run the way you drag; click one to turn it round.',
  reshape: 'Click a road to bend it, or a junction to move it. Click again to confirm. Esc cancels.',
  addlane: 'Click beside a road where the new lane starts, then click where it ends. Point into a lane the road has already to make it longer. Esc or right-click: start again.',
};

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
const { sim, opened, currentScenario, scenarios, mapLink, newMapLink, keepInstead, setupSaving } = startTown();

const stepSeconds = step_seconds();
const floats = floats_per_vehicle();
const roadWidth = 2 * lane_width();
const catalogue = readCatalogue();

const canvas = app.canvas;
canvas.setAttribute('role', 'img');
canvas.setAttribute(
  'aria-label',
  'Map of a small town between mountains, a river and a lake: its buildings, and cars on its streets',
);
document.body.prepend(canvas);

const {
  map, preview, selection, controlLayer, cars, decks, ringLayers, bounds, plots,
  drawRoads, drawTown, showOverlay, refreshOverlays,
} = createScene(app, sim, catalogue);

drawRoads();
const { camera, moveCamera, panCamera, centreOn, toMap, showBlockedTrip, followPoint } =
  setupCamera(app, map, sim, bounds, !!currentScenario, opened?.town.camera, showPreview, setFollowing);

// Controls.
const toolButtons = [...document.querySelectorAll<HTMLButtonElement>('#tools [data-tool]')];
const overlays = find('#overlays');
const overlayButton = find<HTMLButtonElement>('#overlay-button');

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

const hintsButton = find<HTMLButtonElement>('#hints');
const options = find('#options');

const spacings = find('#spacings');

const caption = find('#caption');
const townChips = find('#town');
const townWarning = find('#town-warning');
const statsButton = find<HTMLButtonElement>('#stats-button');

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
const { showRoadNotes, placeRoadNotes } = setupRoadNotes(sim, map, note);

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

const roadCurveBar = find('#road-curve-bar');
const gridBar = find('#grid-bar');

let moving: Pick<Report, 'id' | 'model'> | null = null;
let reshapeFrom: [number, number, number] | null = null;
const grid = new Grid();

/** Where on the map the lane being added starts, once clicked. */
let laneFrom: [number, number] | null = null;

/** Forgets the clicks of a grid or a lane that is under way. */
function forgetClicks() {
  moving = null;
  reshapeFrom = null;
  grid.reset();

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

/** Whether the road tool is in hand and draws one road, click by click. */
function clickByClick(): boolean {
  return tool === 'road' && roadMode() === 'road';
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
  const empty = tool === 'look' && bounds().left === Infinity && sim.deck_enabled();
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
  if (mode === 'addlane') return showAddLane(x, y, laneFrom, reach());
  if (mode === 'parallel') {
    sim.parallel_preview(x, y, chosen('spacing'), roadSpeed());
    return showLayout('Point beside a road');
  }
  if (mode === 'grid') return showGrid(grid, x, y, reach(), assisted(), roadSpeed());

  sim.road_preview(x, y, reach(), assisted(), held.shift, roadSpeed());
  showRoad(x, y, flip.on, pointer.x);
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
  for (const [their, picker] of Object.entries(pickers)) {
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
        if (pickers.build) showGroup(pickers.build);
        const input = choices('model').find((c) => Number(c.value) === first);
        if (input) input.checked = true;
      }
    }
  }
  options.hidden = !pickers[tool] || (tool === 'build' && sim.deck_enabled());
  showCaption();
  tooltip.hide();
  showOverlay();
  showPreview();
}

/** Names what is chosen in the tool in hand and says what it is, above the
 *  choices. */
function showCaption() {
  const picker = pickers[tool];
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
    followPoint(marks.at(-3)!, marks.at(-2)!);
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

find('#road-modes').addEventListener('change', () => {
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

const { pickers, modelIconUrls, roadSpeed, oneWayChosen, buildModels } = setupToolbar(app, sim, catalogue, showPreview);
const { drawFootprint, drawGhost, drawMark, showRoad, showLayout, showAddLane, showGrid } =
  roadPreview(sim, map, preview, oneWayChosen, showChips);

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
  else if (grid.back()) showPreview();
  else if (laneFrom) {
    laneFrom = null;
    showPreview();
  } else if (press?.path) callOffPress();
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

const { showDeck, deckLeft, levelUpModal, showLevelUpPopup } =
  setupDeck(sim, catalogue, modelIconUrls, currentScenario?.name, () => tool, selectDeckBuilding);

setTool(tool);

/** How long the dashes of a usual way take to move on by one, ms. */
const WAY_PERIOD = 900;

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

    path,
    placing: false,
    placed: 0,
    cleared: 0,
  };
  if (pans) return;
  if (tool === 'build') {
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
  const { pans, dragged, startedRoad, path, placing } = press;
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
  const picker = pickers[tool];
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
  if (pickers.build) showGroup(pickers.build);
  const modelInput = choices('model').find((c) => Number(c.value) === modelIdx);
  if (modelInput) {
    modelInput.checked = true;
    modelInput.dispatchEvent(new Event('change', { bubbles: true }));
  }
  showDeck();
  showPreview();
}

buildModels.addEventListener('change', () => showDeck());
showDeck();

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
  if (bounds().left === Infinity) return tip('Draw a two-way street. Click each end, then press Esc.', () => setTool('road'));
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

const showProgress = setupProgress(sim, missionCard, pickers, report);

const { library, townChanged } = setupSaving(camera, announce);
showProgress();
showHistory();
// The first look at the letters, before the game takes a step: a letter
// that the first steps bring is news, one that was there is not.
letters.refresh();
showPreview();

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
  refreshOverlays(frames);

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
