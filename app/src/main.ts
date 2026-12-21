import { Application } from 'pixi.js';
import init, { floats_per_vehicle, step_seconds, steps_per_day } from './pkg/sim_wasm.js';
import { announce, find, lessMotion } from './dom';
import { Steps } from './steps';
import { tuneAll } from './tuning';
import { GRASS } from './theme';
import { play } from './sound';
import { setupAtmosphere } from './audio/atmosphere';
import { setupReference } from './help';
import { setupSettings } from './settings';
import { setupPlayback } from './playback';
import { setupKeyboard } from './input/keyboard';
import { readCatalogue } from './map/buildings';
import { townFrame } from './map/framing';
import { setupCamera } from './map/camera';
import { levelOf } from './map/decks';
import { createScene } from './map/scene';
import { Pay } from './progress/pay';
import { setupStatus } from './progress/status';
import { setupCity } from './progress/city';
import { chosen } from './tools/choices';
import { setupEditor } from './tools/editor';
import { setupCommands } from './towns/commands';
import { openedWell, sandbox } from './towns/keep';
import { sandboxDialog } from './towns/sandbox';
import { setupAreas } from './progress/areas';
import { startTown } from './towns/session';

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

const wasm = await init();
tuneAll();
// Before the town is opened, so that a town being opened is marked as
// such for as short a time as can be: see `openTown`.
const app = new Application();
const touch = matchMedia('(pointer: coarse)').matches;
const simple = new URLSearchParams(location.search).has('simple');
const display = {
  resizeTo: window,
  autoStart: false,
  background: GRASS,
  antialias: !touch,
  autoDensity: true,
  resolution: simple ? 1 : touch ? Math.min(2, window.devicePixelRatio) : window.devicePixelRatio,
};
try {
  await app.init({ ...display, preference: simple ? 'canvas' : touch ? ['webgl', 'canvas'] : undefined });
} catch (error) {
  // The WebGL probe can pass even when allocating the full display fails.
  if (simple) throw error;
  await app.init({ ...display, preference: 'canvas', resolution: 1 });
}
// The page's own rules choose the cursor over the map: Pixi would write
// one on the canvas that wins over them.
app.renderer.events.cursorStyles.default = '';
const { sim, opened, currentScenario, mapLink, newMapLink, keepInstead, setupSaving } = await startTown();

const steps = new Steps(sim);
const stepSeconds = step_seconds();
const floats = floats_per_vehicle();
const catalogue = readCatalogue();

const canvas = app.canvas;
canvas.tabIndex = 0;
canvas.setAttribute('role', 'application');
canvas.setAttribute(
  'aria-label',
  'Map of a small town. Arrows move the cursor, Shift for fine steps. Enter uses the tool, Escape cancels. Plus and minus zoom.',
);
document.body.prepend(canvas);
document.body.removeAttribute('data-starting');

const scene = createScene(app, sim, catalogue, touch || simple);
const { map, cars, decks, controlLayer, drawTown, refreshOverlays } = scene;
scene.drawRoads();
scene.drawBuildingsIfChanged();
const view = setupCamera(
  app, map, sim, () => townFrame(scene.bounds(), scene.plotBounds), !!currentScenario, opened?.town.camera,
  () => editor.showPreview(), on => editor.inspection.setFollowing(on),
);

// How tall the dock is, for the CSS: the junction panel stops above it, so
// that the help line shows.
new ResizeObserver(([entry]) =>
  document.body.style.setProperty('--dock-height', `${entry.borderBoxSize[0].blockSize}px`),
).observe(find('#dock'));
// The desktop map buttons can wrap as the window or interface scale changes.
new ResizeObserver(([entry]) =>
  document.body.style.setProperty('--actions-height', `${entry.borderBoxSize[0].blockSize}px`),
).observe(find('#map-actions'));
// Any other choice, in the strip or the overlays.
for (const strip of [find('#options'), find('#overlay-choices')]) {
  strip.addEventListener('change', () => play('choose'));
}

const town = { sim, scene, view, catalogue };
const reference = setupReference(sim.generated_play());
const status = setupStatus(sim, scene, view.centreOn, keepInstead, () => editor.inspection.notes.letGoOfThanks(), node => {
  editor.setTool('junction');
  find<HTMLInputElement>('input[name=junction][value="0"]').click();
  editor.junctions.open(node);
  find('#junction-name').focus({ preventScroll: true });
});
const { townHistory, showStatus, showLostTime, drawDelays } = status;
const { library, townChanged } = setupSaving(view.camera, announce, () => {
  // WebGL clears the drawing buffer after each frame.
  app.render();
  const image = document.createElement('canvas');
  image.width = 224;
  image.height = 144;
  const scale = Math.max(image.width / canvas.width, image.height / canvas.height);
  const width = canvas.width * scale;
  const height = canvas.height * scale;
  image.getContext('2d')!.drawImage(canvas, (image.width - width) / 2, (image.height - height) / 2, width, height);
  return image.toDataURL('image/webp', 0.8);
});
const editor = setupEditor(app, town, currentScenario?.name, {
  closePanels: status.closePanels,
  refreshPay: () => pay.refresh(),
  townChanged,
});
find('#town-bus-performance').onclick = () => editor.buses.showPerformance();
scene.setOverlayCamera((x, y) => {
  editor.inspection.setFollowing(false);
  view.centreOn(x, y);
});
const { inspection, junctions, showPreview, showHistory, showRoadNotes, placeRoadNotes } = editor;
const { letters, showInspector, drawSelection } = inspection;
const { levelUpModal } = editor.deck;
const playback = setupPlayback();
const hearTown = setupAtmosphere(town, floats, stepSeconds * steps_per_day());
const pay = new Pay(sim, view.centreOn, announce, showPreview, sandbox, status.roads);
const devConsole = setupCommands(sim, pay, mapLink, newMapLink, library.playtest);
const keyboard = setupKeyboard(editor, view, status.closePopup, playback, devConsole);
const settings = setupSettings(() => {
  status.closePanels();
  keyboard.stopPanning();
  editor.tooltip.hide();
}, showPreview);
const city = setupCity(town, currentScenario, editor, pay, status.reviewTraffic);
const areas = setupAreas(town, townChanged, city.expand);
for (const id of ['#town-goals', '#overlay-goals']) {
  const button = find(id);
  button.onclick = () => {
    library.dialog.close();
    status.closePanels();
    inspection.clearSelection();
    const toggle = find('#mission-toggle');
    if (toggle.ariaExpanded !== 'true') toggle.click();
    toggle.focus();
  };
}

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
  const blocked = levelUpModal.open || settings.open || reference.open ||
    library.dialog.open || sandboxDialog.open || townHistory.statistics.open || pay.finances.dialog.open || areas.dialog.open ||
    editor.buses.performance.open || editor.buses.schedule.open;
  if (!blocked) {
    keyboard.panByKeys(seconds);
    view.rotate(seconds);
  }
  if (!playback.paused && !blocked) {
    if (!lessMotion.matches) scene.advanceWater?.(seconds);
    owed += seconds * pace();
    for (; owed >= stepSeconds; owed -= stepSeconds) {
      steps.advance();
      townHistory.step();
      if (onTrial > 0 && --onTrial === 0) openedWell();
    }
    pay.pass(seconds);
  }
  const tool = editor.activeTool();
  drawTown(view.projection, tool === 'look' || tool === 'road' || tool === 'build' || tool === 'layout');
  scene.shelters.refresh(sim, view.projection, frames);
  scene.parking.refresh(sim);
  const count = sim.draw_count();
  // A new view every frame: WASM memory moves when it grows.
  const frame = new Float32Array(wasm.memory.buffer, sim.frame_ptr(), count * floats);
  const bounds = view.viewport();
  const blend = owed / stepSeconds;
  cars.draw(frame, count, floats, blend, map.scale.x, (height) => {
    const level = scene.elevation ? 0 : levelOf(height, decks.highest);
    return level === 0 ? cars.layer : decks.levels[level].cars;
  }, bounds, view.projection.tilted, scene.elevation,
    scene.parking.vehicles(sim.time() + blend * stepSeconds, bounds));
  // Only moving traffic contributes to street sound.
  hearTown(frame.subarray(0, sim.vehicle_count() * floats), bounds, map.scale.x, playback.paused || blocked);
  if (!areas.dialog.open) {
    drawSelection(blend);
    areas.placePins();
  }
  editor.mapTip.refresh(blocked);
  placeRoadNotes();
  letters.place();
  junctions.draw(controlLayer, 1 / map.scale.x, bounds, scene.elevation);
  drawDelays();
  city.placeTiles();

  // Words change slowly: a few times a second is plenty.
  if (frames % 10 === 0) {
    editor.buses.refresh();
    showStatus();
    showLostTime();
    pay.refresh();
    letters.refresh();
    city.refresh(status.worstJunctions);
    showHistory();
    showInspector();
    showRoadNotes();
    junctions.refresh();
  }
  refreshOverlays(frames++, bounds);
});

// Include the first draw in startup so a renderer error reaches the retry screen.
app.ticker.update();
app.start();
