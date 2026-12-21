import type { Application } from 'pixi.js';
import { setupEditPreview } from './edit-preview';
import { setupRoadActions } from './road-actions';
import { announce, button, element, find } from '../dom';
import { play, type SoundName } from '../sound';
import { options as optionKeys, type Action } from '../keys';
import { keys } from '../settings';
import type { TownMap } from '../map/scene';
import { setupRoadNotes } from '../map/road-notes';
import { setupMapTip } from '../inspection/map-tip';
import { setupInspector } from '../inspection/inspector';
import { setupMapCursor } from '../input/map-cursor';
import { setupTouch } from '../input/touch';
import { setupPointer, type Point, type Press } from '../input/pointer';
import { JunctionTool } from '../junctions/junction';
import { setupDeck, DECK_EMPTY } from '../progress/deck';
import { setupToolbar, LEVEL_ITEMS, ROAD_MODES, bulldozeMode } from './toolbar';
import { setupToolHints } from './hints';
import { setupBuses } from '../transit/buses';
import { setupBrushes } from './brushes';
import { setupClipboard } from './clipboard';
import { setupConstruction } from './construction';
import { setupRoadControls } from './road-controls';
import { setupHighways } from './highway-placement';
import { setupRoads } from './roads';
import { isInterchange, LayoutTool, LAYOUT_ITEMS } from './layouts';
import { roadPreview } from './preview';
import { Tooltip } from './tooltip';
import {
  checked, choices, chosen, choose, itemsOfGroup, nextGroup, roadMode, showGroup,
  type Picker, type Tool, type RoadMode,
} from './choices';

/** How close the pointer has to come to a junction or road to attach, px. */
const REACH = 14;
/** The same limit in metres however far the map is zoomed out. */
const LONGEST_REACH = 30;

export type Editor = ReturnType<typeof setupEditor>;

export function setupEditor(
  app: Application, town: TownMap, scenarioName: string | undefined,
  actions: { closePanels(): void; refreshPay(): void; townChanged(): void },
) {
  const { sim, scene, view, catalogue } = town;
  const { map, preview, drawRoads, showOverlay } = scene;
  const { toMap } = view;
  const { closePanels, refreshPay, townChanged } = actions;
  const canvas = app.canvas;
  const toolButtons = [...document.querySelectorAll<HTMLButtonElement>('#tools [data-tool]')];
  const undoButton = find<HTMLButtonElement>('#undo');
  const redoButton = find<HTMLButtonElement>('#redo');
  const options = find('#options');
  const spacings = find('#spacings');
  const caption = find('#caption');
  const continuation = find('#continuation');
  const newStreet = find('#new-street');
  const back = find('#step-back');
  const backLabel = find('#step-back span');
  newStreet.onclick = stepBack;
  const roadCurveBar = find('#road-curve-bar');
  const gridBar = find('#grid-bar');
  const laneBar = find('#add-lane-bar');
  const tooltip = new Tooltip(find('#tip'), [options, roadCurveBar, gridBar, laneBar, find('#tools')]);

  let tool: Tool = 'look';
  const activeTool = () => tool;
  const look = () => setTool('look');
  const input = setupPointer(canvas, view, {
    stopFollowing: () => inspection.setFollowing(false),
    start, release, showPreview,
    drag(press, point, first) {
      if (first && tool === 'road' && !press.pans) roads.beginDrag(press);
      if (clickByClick()) roads.trace(press, point);
      if (!press.placing) return;
      // A row starts where the pointer went down.
      if (first) construction.placeBuilding(press, press);
      construction.placeBuilding(press, point);
    },
    extend(path) {
      // The Clear brush takes what it passes over as it goes: cars move.
      if (tool === 'bulldoze' && bulldozeMode().traffic) brushes.clearUnder(path.slice(-4));
      if (tool === 'road' && roadMode() === 'buslane') {
        const picked = scene.pickRoad([path.at(-2)!, path.at(-1)!], view.projection);
        path.splice(-2, 2, ...picked);
      }
    },
    cancel(press) {
      // Keep an earlier road and any buildings that have already gone up.
      if (press.picked) roads.reset();
      if (press.startedRoad) sim.road_stop();
      roads.endStroke();
      if (press.placing) construction.endBuildStroke(press.placed);
    },
    doubleClick() {
      sim.road_stop();
      showPreview();
    },
  }, keys);

  const touch = setupTouch(input, stepBack, clickByClick, () => sim.road_drawing());
  const mapKey = setupMapCursor(canvas, view, input);
  const toolbar = setupToolbar(app, sim, catalogue, showPreview);
  const { pickers, modelIconUrls, roadSpeed, oneWayChosen, buildModels } = toolbar;
  const deck = setupDeck(sim, catalogue, modelIconUrls, scenarioName, activeTool, selectDeckBuilding);
  const { showDeck, deckLeft } = deck;
  const inspection = setupInspector(sim, scene, view, input, modelIconUrls, {
    activeTool, look, closePanels, showPreview, report,
    previewOpen: () => edits.open,
    demolish({ at, id, name, kind }) {
      edits.confirm(`Demolish ${name}?`, () => {
        if (sim.building_key_at(...at) !== id) return [['Building changed. Select it again.'], true];
        brushes.highlightBuilding(sim.building_at(...at));
        const consequence = kind === 'home' ? 'Residents will leave town.' : 'Workers will lose their jobs.';
        return [[`Free. ${consequence} Undo restores the building empty.`], false];
      }, () => {
        if (!sim.demolish_building(...at)) return false;
        report(`${name} removed`, 'demolish');
        choose('bulldoze-mode', { index: 0 });
        setTool('bulldoze');
        return true;
      });
    },
    road: point => roadActions(point),
    openStop(id) {
      setTool('bus');
      buses.inspectStop(id);
    },
  });
  const mapTip = setupMapTip(canvas, town, input, () => !edits.open && tool === 'look' && !inspection.moving, inspection.letters);
  const { letters, notes, showInspector, stopInspecting } = inspection;
  const { showChips, showLetterNote, letGoOfThanks } = notes;
  let buildingPlot: DOMRect | null = null;
  const { showRoadNotes, placeRoadNotes } = setupRoadNotes(
    town, find('#note'), () => buildingPlot ?? mapTip.bounds,
    () => tool !== 'look' || !!inspection.moving || edits.open,
  );
  const context = { ...town, input, reach, report, showChips, showPreview };
  const drawing = roadPreview(town, showChips, (free) =>
    canvas.classList.toggle('road-start', free && input.mouse),
  );
  const controls = setupRoadControls(context, clickByClick, oneWayChosen);
  const edits = setupEditPreview(context, () => {
    inspection.clearSelection();
    junctions.open(-1);
    input.clearPoint();
    hints.edited();
    roadsChanged();
  });
  const roads = setupRoads(context, drawing, roadSpeed, controls.assisted, edits);
  const roadActions = setupRoadActions(context, drawing, toolbar, edits, (mode, point) => {
    setTool('road', 'shortcut');
    choose('road-mode', { index: choices('road-mode').findIndex(c => c.value === mode) });
    if (mode === 'addlane') choose('extra-lane', { index: 0 });
    roads.fromInspector(mode, point);
  }, beginRamp);
  const construction = setupConstruction(context, showDeck, showHistory, look);
  const clipboard = setupClipboard(context, drawing, look, () => {
    showDeck();
    roadsChanged();
  });
  const buses = setupBuses(context, look, townChanged, showHistory);
  const brushes = setupBrushes(context, drawing.drawFootprint, edits);
  const junctions = new JunctionTool(sim, view, report, roadsChanged, previewJunction, toolbar.slip);
  const layouts = new LayoutTool(sim, drawing, report);
  const hints = setupToolHints(context, junctions);
  const highways = setupHighways(context, drawing, layouts, toolbar.slip, () => {
    hints.edited();
    roadsChanged();
  });
  function beginRamp(entering: boolean, road?: number, x?: number, y?: number) {
    if (tool !== 'road') setTool('road', 'shortcut');
    if (!clickByClick()) setRoadMode('road');
    input.callOffPress();
    touch.select(tool, true);
    roads.reset();
    highways.begin(entering, road, x === undefined || y === undefined ? undefined : [x, y]);
  }

  const firstInterchange = LAYOUT_ITEMS.findIndex((_, i) => isInterchange(i));
  const slip = toolbar.slip;
  const links = element('div', { id: 'highway-links', hidden: true });
  function highwayLink(name: string, detail: string, select: () => void) {
    const action = button(name, name, select);
    action.append(element('small', { textContent: detail }));
    links.append(action);
    return action;
  }
  const exitLink = highwayLink('Add exit', 'Leave highway', () => beginRamp(false));
  const entranceLink = highwayLink('Add entrance', 'Join highway', () => beginRamp(true));
  const slipLink = highwayLink('Slip road', 'Draw manually', () => {
    choose('road-mode', { index: 0 });
    choose('road-group', { index: toolbar.roads[slip].group });
    choose('road-type', { index: slip });
  });
  const interchanges = highwayLink('Interchanges', 'Place a layout', () => {
    setTool('layout', 'shortcut');
    if (!isInterchange(chosen('layout'))) choose('layout', { index: firstInterchange });
  });
  options.append(links);

  const newLayouts = button('New layouts', '', () => setTool('layout'));
  const editJunctions = button('Edit junctions', '', () => setTool('junction'));
  find('#caption').before(newLayouts, editJunctions);

  function previewJunction(node: number, layout: number | 'slips') {
    if (junctions.panel.node !== node) return;
    if (layout === 'slips') {
      const speed = toolbar.roads[slip].speed / 3.6;
      edits.confirm('Roundabout slips', () => {
        if (!sim.junction_slips(node, speed, false)) return [['Select a four-way ring.'], true];
        drawing.showRoundaboutSlips();
        return edits.current();
      }, () => {
        const built = sim.junction_slips(node, speed, true);
        if (built) report('Roundabout slip roads built', 'roadBuilt');
        return built;
      });
      return;
    }
    const [x, y] = sim.node_position(node);
    edits.confirm(LAYOUT_ITEMS[layout].name, () => {
      const [chips, refused] = layouts.preview(preview, layout, x, y, 0, 1, 1 / map.scale.x);
      if (!refused) chips.push('Replaced roads may lose signs and lane connections.');
      return [chips, refused];
    }, () => layouts.click(layout, x, y, 0, 1));
  }

  /** Whether the road tool is in hand and draws one road, click by click. */
  function clickByClick(): boolean {
    return tool === 'road' && roadMode() === 'road';
  }

  function reach(): number {
    return Math.min(REACH / map.scale.x, LONGEST_REACH);
  }

  /** Says what came of something the player did, and plays its sound where
   *  the pointer is. */
  function report(message: string, sound?: SoundName) {
    announce(message);
    if (sound) play(sound, { x: input.point?.x });
  }

  function describeCursor() {
    if (!input.point) return;
    const ground = toMap(input.point);
    const [x, y] = scene.pickPlot(ground, view.projection) ?? scene.pickRoad(ground, view.projection);
    const note = find('#note');
    if (!note.hidden && note.innerText) return announce(note.innerText);
    const raw = sim.building_hover(x, y, scene.overlay) || sim.street_hover(x, y, reach(), scene.overlay);
    if (!raw) return announce(`Map ${Math.round(x)}, ${Math.round(y)}`);
    const { title, detail, status } = JSON.parse(raw);
    announce([title, detail, status].filter(Boolean).join('. '));
  }

  function forgetClicks() {
    highways.reset();
    inspection.forgetMove();
    roads.reset();
  }

  /** A drag turns an interchange around the press in one-degree steps. */
  function layoutAt(pointer: Point, press: Press | null): [number, number, number] {
    if (!press?.dragged) return [...toMap(pointer), highways.degrees];
    const [x, y] = toMap(press), [u, v] = toMap(pointer);
    const degrees = Math.round(Math.atan2(v - y, u - x) * 180 / Math.PI);
    return [x, y, (degrees + 360) % 360];
  }

  function showContinuation() {
    const pin = clickByClick() && !highways.ramp ? sim.continuation_pin() : [];
    const active = pin.length > 0;
    continuation.hidden = newStreet.hidden = !active;
    const label = active ? 'New street' : 'Back';
    if (backLabel.textContent !== label) {
      backLabel.textContent = label;
      back.ariaLabel = active ? 'New street' : 'Step back';
    }
    if (!active) return;
    const point = map.toGlobal({ x: pin[0], y: pin[1] });
    const rise = pin[2] * scene.elevation * view.projection.rise * map.scale.x;
    continuation.style.translate = `${point.x}px ${point.y - rise}px`;
  }

  /** Redraws what the tool in hand would do where the pointer is. */
  function showPreview() {
    if (edits.open) return edits.map?.redraw();
    scene.clearPreview();
    if (!clickByClick() || highways.ramp || !input.point || input.press?.pans) canvas.classList.remove('road-start');
    buildingPlot = null;
    brushes.reset();
    showContinuation();
    const { flipped, extra } = controls.refresh();
    const { moving } = inspection;
    hints.show(tool, !!moving, extra, roads.nextStep(), !continuation.hidden);
    if (highways.ramp || highways.staged) find('#help').textContent = '';
    const { point: pointer, press } = input;
    scene.roadTargets.mode = tool === 'road' ? roadMode() : undefined;
    if (tool === 'road' || tool === 'junction') scene.showDirections('all');
    else if (tool === 'look' && pointer && !moving && !press?.pans) {
      scene.showDirections(sim.highway_at(...toMap(pointer)));
    } else scene.showDirections(-1);
    if (highways.ramp || (tool === 'layout' && isInterchange(chosen('layout')))) {
      letters.hover(null);
      showChips([]);
      if (highways.ramp) return highways.showRamp();
      return highways.showCrossing(pointer && !press?.pans ? layoutAt(pointer, press) : undefined);
    }
    if (tool === 'bus') {
      letters.hover(null);
      return buses.hover(pointer && !press?.pans ? toMap(pointer) : null);
    }
    if (tool === 'copy') {
      letters.hover(null);
      return clipboard.draw();
    }
    if (pointer === null || (tool === 'look' && !moving) || press?.pans) return showLetterNote();
    if (tool === 'bulldoze' && !press && letters.at(pointer.x, pointer.y)) return showLetterNote();
    letters.hover(null);
    const [x, y] = toMap(pointer);
    const pixel = 1 / map.scale.x;

    if (tool === 'junction') {
      const [chips, refused] = junctions.preview(preview, checked('junction').value, x, y, reach(), pixel);
      return showChips(chips, refused);
    }

    if (tool === 'layout') {
      const [chips, refused] = layouts.preview(preview, chosen('layout'), x, y, 0, reach(), pixel);
      return showChips(chips, refused);
    }

    if (tool === 'build' || moving) {
      buildingPlot = construction.showBuilding(x, y, moving);
      return;
    }
    if (tool === 'bulldoze') return brushes.showBulldozer(x, y);
    const start = roads.previewRoad(x, y, flipped, pointer.x);
    if (input.target) touch.preview(start, sim.road_drawing());
  }

  function start(press: Press, button: number) {
    // Any button but the main one moves the map, as does the main one with
    // no tool in hand.
    press.pans = button !== 0 || tool === 'look' || tool === 'bus';
    // Protect the pin before even the Clear brush can start a stroke.
    if (tool === 'bulldoze' && letters.at(press.x, press.y)) press.pans = true;
    if (press.pans) return;
    if (highways.ramp) return showPreview();
    const brushing = tool === 'bulldoze' && bulldozeMode().radius > 0;
    if (tool === 'road' && roadMode() === 'buslane') {
      press.path = scene.pickRoad(toMap(press), view.projection);
    } else if ((tool === 'road' && roadMode() === 'upgrade') || brushing) {
      press.path = toMap(press);
    }
    if (tool === 'build') {
      // Nothing goes up until the pointer lifts or drags: a second finger
      // may yet make this a pinch.
      press.placing = construction.canPlaceBuilding();
      showPreview();
    } else if (clickByClick()) {
      // Like a layout, the whole set is built on release, never on a pinch.
      if (!sim.road_drawing() && roads.roundaboutSlips(...toMap(press))) {
        press.roundabout = true;
        return showPreview();
      }
      roads.beginStroke(press);
      showPreview();
    } else if (tool === 'bulldoze') {
      if (bulldozeMode().traffic) return brushes.clearUnder(press.path!);
      // A finger comes down without moving over the map first, so the piece
      // of road under it is found now.
      showPreview();
    } else if (tool === 'layout' || tool === 'copy' || tool === 'road' || tool === 'junction') {
      // A finger has no hover before touching the map.
      showPreview();
    }
  }

  function needsConfirmation() {
    return tool === 'layout' || (tool === 'copy' && clipboard.pasting)
      || (tool === 'road' && roads.needsConfirmation());
  }

  function release(press: Press, button: number) {
    const pointer = input.point;
    const { pans, dragged, placing, path } = press;
    if (edits.open) {
      if (!dragged && button === 0 && pointer) edits.map?.pick(...scene.pickRoad(toMap(pointer), view.projection));
      return;
    }
    if (mapTip.previewed(press)) return;
    if (!pans && pointer && highways.ramp) {
      const point = toMap(pointer);
      highways.pick(scene.pickRoad(point, view.projection));
      return showPreview();
    }
    if (!pans && pointer && tool === 'layout' && isInterchange(chosen('layout'))) {
      return highways.stage(layoutAt(pointer, press));
    }
    if (press.touch && pointer && !pans && needsConfirmation()) {
      touch.stage(pointer);
      return;
    }
    const revision = sim.edit_revision();
    if (pans) {
      if (!dragged && button === 2) stepBack();
      else if (!dragged && pointer && tool === 'bus') buses.click(toMap(pointer));
      else if (!dragged && pointer) {
        if (tool === 'bulldoze' && button === 0) setTool('look');
        // A wider inspection tap must never change where construction snaps.
        inspection.click(pointer, button, press.touch ? Math.min(36, Math.max(3, 22 / map.scale.x)) : reach());
      }
    } else if (tool === 'copy') {
      if (pointer) clipboard.release(press, pointer);
      return;
    } else if (placing) {
      if (!dragged && pointer) construction.placeBuilding(press, pointer);
      construction.endBuildStroke(press.placed);
      if (press.placed) input.clearPoint();
    } else if (tool === 'bulldoze') {
      if (!dragged && pointer && letters.at(pointer.x, pointer.y)) return;
      brushes.demolish(press);
    } else if (tool === 'junction') {
      if (pointer && (!dragged || press.touch)) junctions.click(checked('junction').value, ...toMap(pointer), reach());
    } else if (tool === 'layout') {
      if (pointer && !dragged) {
        const built = layouts.click(chosen('layout'), ...toMap(pointer), 0, reach());
        if (built) input.clearPoint();
      }
    } else if (tool === 'road' || path) {
      const before = sim.road_changes();
      roads.release(press);
      // The next preview starts when the cursor moves off the new endpoint.
      if (sim.road_changes() !== before) input.clearPoint();
    }
    if (!pans && !placing && (sim.edit_revision() !== revision || press.cleared > 0)) hints.edited();
    roadsChanged();
  }

  /** Takes one step back, for Escape and a right click: first stop the road
   *  being drawn; with none, put the tool down; with no tool in hand, put
   *  away the thank-you line that is held, and then stop looking at whoever
   *  was picked. */
  function stepBack() {
    if (input.press && (highways.ramp || highways.staged || clickByClick())) input.callOffPress();
    if (highways.cancel()) return;
    if (tool === 'bus' && buses.back()) return;
    if (inspection.moving) inspection.finishMove(inspection.moving.id);
    else if (roads.back()) return play('close');
    else if (input.press?.path) input.callOffPress();
    else if (junctions.panel.node >= 0) junctions.panel.back();
    else if (tool !== 'look') return setTool('look', 'close');
    else if (!letGoOfThanks()) {
      if (!inspection.goBack()) stopInspecting();
      return;
    }
    play('close');
  }

  function showHistory() {
    undoButton.setAttribute('aria-disabled', String(!(buses.drafting ? buses.canUndo : sim.can_undo())));
    redoButton.setAttribute('aria-disabled', String(!(buses.drafting ? buses.canRedo : sim.can_redo())));
    if (sim.can_undo()) townChanged();
  }

  /** Call after anything that may have changed the roads. */
  function roadsChanged() {
    refreshPay();
    if (clickByClick()) showCaption();
    // A road or a home that goes can take a letter with it, or change the
    // way that its writer drives.
    letters.refresh();
    showInspector();
    showRoadNotes();
    drawRoads();
    showRoadEdits();
    showHistory();
    showPreview();
  }

  function setTool(next: Tool, cue: 'tool' | 'close' | 'shortcut' = 'tool') {
    // With the deck used up there is nothing to build: say so, and keep the
    // tool in hand.
    if (next === 'build' && deckLeft() === 0) {
      report(DECK_EMPTY, 'refused');
      return;
    }
    if (next !== tool && cue === 'close') play('close');
    else if (next !== tool) {
      // Each tool clicks at its own pitch, so that the ear learns them.
      const at = toolButtons.findIndex((button) => button.dataset.tool === (next === 'copy' ? 'layout' : next));
      play('tool', { rate: 0.9 + at * 0.06 });
    }
    if (tool !== next || tool === 'copy') input.callOffPress();
    tool = next;
    clipboard.activate(tool === 'copy');
    if (tool === 'copy' || tool === 'bus') closePanels();
    buses.activate(tool === 'bus');
    showHistory();
    notes.holdThanks(null);
    forgetClicks();
    sim.road_stop();
    // Only the tool in hand has a panel open: the inspector is Look's, the
    // junction panel is the junction tool's.
    if (tool !== 'junction') junctions.open(-1);
    if (tool !== 'look') inspection.clearSelection();
    canvas.dataset.tool = tool;
    for (const button of toolButtons) {
      const selected = button.dataset.tool === tool;
      button.setAttribute('aria-pressed', String(selected));
      if (selected) button.scrollIntoView({ block: 'nearest', inline: 'nearest' });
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
          chooseModel(first);
          showDeck();
        }
      }
    }
    options.hidden = !pickers[tool] || (tool === 'build' && sim.deck_enabled());
    touch.select(tool, cue === 'shortcut');
    showCaption();
    tooltip.hide();
    showOverlay();
    showPreview();
  }

  /** Names what is chosen in the tool in hand and says what it is, above the
   *  choices. */
  function showCaption() {
    newLayouts.hidden = tool !== 'junction';
    editJunctions.hidden = tool !== 'layout';
    links.hidden = tool !== 'road' || chosen('road-group') !== 2;
    if (!links.hidden) {
      exitLink.disabled = entranceLink.disabled = slipLink.disabled = choices('road-type')[slip].disabled;
      interchanges.disabled = choices('layout')[firstInterchange].disabled;
    }
    const picker = pickers[tool];
    if (!picker) return;
    let { name, stat } = checked(picker.items).parentElement!.dataset;
    if (tool === 'road') {
      const mode = checked('road-mode');
      const action = mode.parentElement!.dataset;
      if (mode.value === 'addlane' && chosen('extra-lane')) {
        name = 'Add bus lane';
        stat = 'Widen a town road and keep all traffic lanes';
      } else if (mode.value === 'reshape' || mode.value === 'addlane' || mode.value === 'buslane') {
        name = action.name;
        stat = action.stat;
      } else {
        const level = mode.value === 'road' ? checked('road-level').parentElement!.dataset.name : action.name;
        stat = `${stat} · ${level}`;
      }
    }
    const detail = ` · ${stat}`;
    if (caption.textContent !== name + detail) {
      caption.replaceChildren(element('strong', { textContent: name }), detail);
    }
  }

  function undo() {
    if (buses.changeStops(false)) return;
    if (!sim.undo()) {
      if (sim.can_undo()) report(sim.build_note(), 'refused');
      return;
    }
    forgetClicks();
    report('Undone', 'undo');
    roadsChanged();
  }

  function redo() {
    if (buses.changeStops(true)) return;
    if (!sim.redo()) {
      if (sim.can_redo()) report(sim.build_note(), 'refused');
      return;
    }
    forgetClicks();
    announce('Redone');
    play('undo', { rate: 1.2 });
    roadsChanged();
  }

  /** Picks how the road tool draws, with the road tool in hand. Picking the
   *  one already in use goes back to drawing single roads. */
  function setRoadMode(mode: RoadMode) {
    if (tool !== 'road') setTool('road', 'shortcut');
    const value = roadMode() === mode ? 'road' : mode;
    choose('road-mode', { index: choices('road-mode').findIndex((choice) => choice.value === value) });
  }

  // Keep the first street simple. Shortcuts can still reveal a selected mode.
  function showRoadEdits() {
    if (tool === 'road') {
      find('#road-modes').toggleAttribute('data-empty', sim.generated_play() && scene.bounds().left === Infinity);
    }
  }

  /** The spacing matters only to a parallel road (grid has its own Density bar). */
  function showRoadModes() {
    showRoadEdits();
    spacings.hidden = roadMode() !== 'parallel';
    roadCurveBar.hidden = !clickByClick();
    gridBar.hidden = !(tool === 'road' && roadMode() === 'grid');
    laneBar.hidden = !(tool === 'road' && roadMode() === 'addlane');
    showDeck();
  }

  find('#road-modes').addEventListener('change', () => {
    input.callOffPress();
    sim.road_stop();
    forgetClicks();
    showRoadModes();
    touch.select(tool, true);
  });

  for (const button of toolButtons) {
    button.addEventListener('click', () => setTool(button.dataset.tool as Tool));
  }
  find('#copy-again').addEventListener('click', () => touch.select(tool, true));
  find('#select-area').onclick = () => setTool('copy');
  find('#bulldoze-modes').addEventListener('change', () => {
    // Switching brushes must never turn a traffic stroke into demolition.
    input.callOffPress();
    touch.select(tool, true);
  });
  undoButton.addEventListener('click', undo);
  redoButton.addEventListener('click', redo);
  options.addEventListener('change', event => {
    highways.reset();
    if (tool === 'layout') {
      touch.select(tool, true);
    }
    showCaption();
    if (event.target instanceof HTMLInputElement) {
      const picker = pickers[tool];
      const choice = picker?.tabs === event.target.name ? checked(picker.items) : event.target;
      choice.parentElement!.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
  });
  roadCurveBar.addEventListener('change', showCaption);
  laneBar.addEventListener('change', () => {
    play('choose');
    showCaption();
    showPreview();
  });
  options.addEventListener('change', showPreview);
  // The lanes panel goes with the Lanes button.
  options.addEventListener('change', () => junctions.chose(checked('junction').value));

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

  function chooseModel(modelIdx: number) {
    const kind = catalogue[modelIdx]?.kind ?? 0;
    choose('build-kind', { index: kind });
    if (pickers.build) showGroup(pickers.build);
    const modelInput = choices('model').find((c) => Number(c.value) === modelIdx);
    if (modelInput) modelInput.checked = true;
    return modelInput;
  }

  function selectDeckBuilding(modelIdx: number) {
    if (sim.deck_enabled() && !sim.deck_counts()[modelIdx]) return;
    if (input.press?.placing) input.callOffPress();
    setTool('build');
    chooseModel(modelIdx)?.dispatchEvent(new Event('change', { bubbles: true }));
    showDeck();
    showPreview();
  }

  buildModels.addEventListener('change', () => showDeck());

  function selectLevel(index: number) {
    if (!clickByClick() || highways.ramp) return;
    const next = choices('road-level')[index];
    if (!next) return;
    if (next.disabled) return refuseLocked(next);
    choose('road-level', { index });
    announce(next.parentElement!.dataset.name!);
  }

  function pickOption(picker: Picker, index: number) {
    const item = itemsOfGroup(picker)[index];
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

  function shortcut(action: Action) {
    const picker = pickers[tool];
    const mode = ROAD_MODES.find(mode => mode.value !== 'road' && mode.value === action);
    if (picker && action === tool) {
      // The key of the tool in hand, pressed again: its next group.
      nextGroup(picker);
    } else if (tool === 'layout' && isInterchange(chosen('layout')) && (action === 'smaller' || action === 'larger')) {
      highways.rotateBy(action === 'smaller' ? -1 : 1);
    } else if (tool === 'road' && roadMode() === 'road' && action === 'curve') {
      choose('road-curve', { index: 1 - chosen('road-curve') });
    } else if (mode) {
      setRoadMode(mode.value);
    } else if (tool === 'road' && (action === 'raise' || action === 'lower')) {
      selectLevel(chosen('road-level') + (action === 'raise' ? 1 : -1));
    } else if (action && toolButtons.some(button => button.dataset.tool === action)) {
      setTool(action as Tool, 'shortcut');
    } else if (picker && optionKeys.includes(action)) {
      const index = optionKeys.indexOf(action);
      const offset = tool === 'road' ? LEVEL_ITEMS.length : 0;
      if (index < offset) selectLevel(index);
      else pickOption(picker, index - offset);
    } else if (action === 'hints') {
      find('#reference-button').click();
    } else if (tool === 'road') {
      controls.shortcut(action);
    }
  }

  function clipboardKey(key: 'c' | 'x' | 'v') {
    if (tool !== 'copy') setTool('copy');
    clipboard.shortcut(key);
  }

  setTool(tool);
  return {
    activeTool, inspection, junctions, buses, deck, pickers, input, tooltip, mapTip,
    mapKey, describeCursor, showPreview, showHistory, showRoadNotes, placeRoadNotes, report,
    setTool, beginRamp, selectDeckBuilding, shortcut, clipboardKey, stepBack, undo, redo,
  };
}
