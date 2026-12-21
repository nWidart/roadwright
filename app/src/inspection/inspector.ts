import { binding } from '../settings';
import { announce, find, lessMotion, setText } from '../dom';
import { reveal } from '../map/framing';
import { PIN_REACH, type View } from '../map/camera';
import type { Scene } from '../map/scene';
import { polyline, walk } from '../map/draw';
import type { Sim } from '../pkg/sim_wasm.js';
import { play } from '../sound';
import { INK, PAPER, PLACE_RINGS, ROUTE } from '../theme';
import type { Point, PointerInput } from '../input/pointer';
import type { Tool } from '../tools/choices';
import { BuildingPanel, type Report } from './building-panel';
import { Letters } from './letters';
import { roadClearance } from './road-clearance';
import { setupNotes } from './notes';

/** How long the dashes of a usual way take to move on by one, ms. */
const WAY_PERIOD = 900;

export function setupInspector(
  sim: Sim, scene: Scene, view: View, input: PointerInput, modelIconUrls: string[],
  actions: {
    activeTool(): Tool;
    look(): void;
    demolish(building: Report): void;
    previewOpen(): boolean;
    road(point?: [number, number, number]): void;
    openStop(id: number): void;
    closePanels(): void;
    showPreview(): void;
    report(message: string, sound: 'place' | 'refused'): void;
  },
) {
  const { map, selection } = scene;
  const { centreOn, toMap, showBlockedTrip, followPoint } = view;
  const { activeTool, look, closePanels, showPreview, report } = actions;
  let moving: Pick<Report, 'id' | 'model' | 'at'> | null = null;
  /** Whether the inspector is looking at someone or something. */
  let inspecting = false;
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
  scene.demand.focus = points => {
    setFollowing(false);
    view.showBusLine(points);
  };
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
    generated: () => sim.generated_play(),
    emissions: at => sim.generated_play() ? scene.environment.detail(at) : undefined,
    demand: ([x, y]) => scene.demand.at(x, y),
    goTo: (x, y) => centreOn(x, y),
    pick: pickPerson,
    demolish: actions.demolish,
    move: ({ id, model, at }) => {
      stopInspecting();
      moving = { id, model, at };
      showPreview();
      announce(`Choose a new spot beside a road. ${binding('stepBack')} cancels.`);
    },
    close: stopInspecting,
  });
  const letters = new Letters(
    sim,
    (x, y, box) => map.toGlobal(scene.shelters.pinPosition(x, y, box)),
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
  const notes = setupNotes(letters, input, activeTool, showPreview, roadClearance(sim, scene, view));
  inspectorClose.addEventListener('click', stopInspecting);

  /** Refresh the selected route with the inspector and after road edits. */
  let freightWay = false;
  let usualWay: Float32Array | null = null;
  const routeButton = find<HTMLButtonElement>('#freight-route');
  function routeOnly(on: boolean) {
    inspectorText.hidden = on;
    setText(routeButton, on ? 'Show letter' : 'Show freight route');
  }
  routeButton.onclick = () => {
    if (!freightWay || !usualWay) return;
    routeOnly(!inspectorText.hidden);
    if (!inspectorText.hidden) return;
    setFollowing(false);
    const points: [number, number][] = [];
    for (let i = 0; i < usualWay.length; i += 2) points.push([usualWay[i], usualWay[i + 1]]);
    const left = inspector.getBoundingClientRect().left;
    view.showStreet(points, left > innerWidth / 2 ? left : innerWidth);
  };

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
    actions.road();
    const letter = inspecting ? letters.picked : null;
    follow.hidden = !inspecting || !sim.inspect_marks().length;
    if (follow.hidden) setFollowing(false);
    const advice = letter ? sim.letter_help() : '';
    const freight = advice && sim.generated_play() ? sim.inspect_noise_route() : null;
    freightWay = !!freight?.length;
    routeButton.hidden = !freightWay;
    if (!freightWay && inspectorText.hidden) routeOnly(false);
    usualWay = freightWay ? freight : inspecting && !advice ? sim.inspect_usual_way() : null;
    const label = freightWay ? 'observed freight route' : 'usual way to work';
    if (inspectorWay.lastChild && inspectorWay.lastChild.textContent !== label) inspectorWay.lastChild.textContent = label;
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
  function inspect(pointer: Point, reach: number) {
    const ground = toMap(pointer);
    const { bus, plot, shelter } = scene.lookAt(ground, view.projection);
    letters.unpick();
    cameFrom = null;
    if (shelter) return actions.openStop(shelter.id);
    if (bus) inspecting = sim.pick(bus.x, bus.y, reach);
    else if (plot) inspecting = sim.pick_building(...plot);
    else {
      const point = scene.pickRoad(ground, view.projection);
      inspecting = sim.pick(...point, reach);
      actions.road([...point, reach]);
    }
    showInspector();
    if (inspecting) {
      closePanels();
      const building = buildingPanel.report;
      const point = building ? map.toGlobal({ x: building.at[0], y: building.at[1] }) : pointer;
      const panel = building ? find('#building-panel') : inspector;
      const [dx, dy] = reveal(point.x, point.y, panel.getBoundingClientRect(), innerWidth,
        find('#stats-button').getBoundingClientRect().bottom, find('#dock').getBoundingClientRect().top);
      if (dx || dy) view.panCamera(dx, dy);
      announce(sim.inspect().replaceAll('\n', ' '));
      play('look', { x: pointer.x });
    }
  }

  /** Looks at the writer of the letter at `place` in the list, with Look in
   *  hand: the inspector is Look's. With `go`, the camera moves to the pin;
   *  without, only if the inspector has come up over it. */
  function pickLetter(place: number, go: boolean) {
    closePanels();
    if (activeTool() !== 'look') look();
    cameFrom = null;
    setFollowing(false);
    routeOnly(false);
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
    notes.holdThanks(null);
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
    play('close');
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
    if (inspecting) play('close');
    clearSelection();
  }

  function clearSelection() {
    cameFrom = null;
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
  function drawSelection(blend: number) {
    selection.clear();
    if (!inspecting || actions.previewOpen()) return;
    const pixel = 1 / map.scale.x;
    if (buildingPanel.report) return drawPeopleOf(buildingPanel.report, pixel);
    const [dx, dy] = view.projection.ground(0, -scene.elevation * view.projection.rise);
    const route = sim.route_at(dx, dy);
    if (usualWay && usualWay.length >= 4) {
      drawWay(usualWay, pixel);
      if (freightWay) {
        drawPlace(usualWay[0], usualWay[1], 2, pixel);
        drawPlace(usualWay.at(-2)!, usualWay.at(-1)!, 3, pixel);
      }
    }
    if (route.length >= 4) {
      for (const [width, color] of [
        [Math.max(2.2, 7 * pixel), INK],
        [Math.max(1.2, 4 * pixel), ROUTE],
      ]) {
        polyline(selection, route);
        selection.stroke({ width, color, cap: 'round', join: 'round' });
      }
    }
    const marks = sim.marks_at(blend, dx, dy);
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

  function openBuilding(x: number, y: number, people = false) {
    moving = null;
    closePanels();
    if (activeTool() !== 'look') look();
    letters.unpick();
    cameFrom = null;
    inspecting = sim.pick_building(x, y);
    showInspector();
    if (!inspecting) return;
    centreOn(x, y);
    buildingPanel.focusTab(people);
  }

  function openResident(id: string) {
    letters.unpick();
    cameFrom = null;
    inspecting = sim.pick_by_id(id);
    showInspector();
    if (inspecting) follow.focus();
  }

  function click(pointer: Point, button: number, reach: number) {
    if (moving && button === 0) {
      const [x, y] = toMap(pointer);
      if (sim.move_building(moving.id, x, y)) {
        report('Building moved', 'place');
        finishMove(moving.id);
      } else {
        sim.move_preview(moving.id, x, y);
        report(sim.build_note(), 'refused');
      }
    } else if (activeTool() === 'look' && !moving) {
      // A press on a pin picks its letter. A press on a heart holds its
      // line in the note, and looks at nothing under it.
      const under = letters.at(pointer.x, pointer.y);
      if (!under) inspect(pointer, reach);
      else if (under.pin >= 0) pickLetter(under.pin, false);
      else notes.holdThanks(under.key);
    }
  }

  return {
    letters, notes, click, openBuilding, openResident, showInspector, drawSelection,
    setFollowing, goBack, stopInspecting, clearSelection, finishMove,
    get inspecting() { return inspecting; },
    get moving() { return moving; },
    forgetMove() { moving = null; },
  };
}
