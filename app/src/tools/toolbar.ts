import { Application } from 'pixi.js';
import {
  Sim,
  pavement,
  road_group_count,
  road_group_name,
  road_type_count,
  road_type_group,
  road_type_lanes,
  road_type_name,
  road_type_speed,
} from '../pkg/sim_wasm.js';
import { type Model } from '../map/buildings';
import { find } from '../dom';
import { KIND_ICONS, buildingIcons, lineIcon, roadIcon } from '../icons';
import { JUNCTION_ITEMS } from '../junctions/junction';
import { LAYOUT_ITEMS, isInterchange, layoutUnlocksAt } from './layouts';
import { tile, type Item } from './strip';
import { play } from '../sound';
import { options as pickKeys, shortcuts } from '../keys';
import { LEVELS, hex, roadColour, roadInk } from '../theme';
import { checked, choices, chosen, groupChosen, roadMode, showGroup, type Picker, type Tool } from './choices';

/** The pictures on the road tabs. */
const TWO_WAY_ICON = 'M11 27V6M5 12l6-6 6 6M21 5v21M15 20l6 6 6-6';
const HIGHWAY_ICON = 'M4 28 10 4M28 28 22 4M16 28v-6m0-5v-5m0-5V4M5 13h22';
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
export const LEVEL_ITEMS = [
  { name: 'Ground', stat: 'Roads on the ground', icon: 'M3 21h26v5H3z' },
  { name: 'Level 1', stat: 'Bridges one level up, over the ground', icon: 'M3 12h26v5H3zM9 17v10M23 17v10' },
  { name: 'Level 2', stat: 'Bridges two levels up, over level 1', icon: 'M3 4h26v5H3zM9 9v18M23 9v18' },
];

/** How the road tool draws, as the buttons for it show it. */
export const ROAD_MODES = [
  { value: 'road', name: 'Curve', stat: 'One road at a time, straight or curved', icon: 'M5 27C9 14 21 19 27 5' },
  { value: 'grid', name: 'Grid', stat: 'Click a corner, the end of one side, then the opposite edge', icon: 'M4 11h24M4 21h24M11 4v24M21 4v24' },
  { value: 'parallel', name: 'Parallel', stat: 'A road beside another', icon: 'M4 21 21 4M11 28 28 11' },
  { value: 'upgrade', name: 'Upgrade', stat: 'Change roads to the kind chosen', icon: 'M16 27V7M8 15l8-8 8 8M5 27h22' },
  {
    value: 'addlane',
    name: 'Add lane',
    stat: 'Widen a stretch of road for regular traffic or buses',
    icon: 'M7 4v24M16 4v24M21 16h8M25 12v8',
  },
  {
    value: 'buslane', name: 'Bus lane', stat: 'Click or drag on one side to reserve or restore the kerb lane',
    icon: 'M6 22V8Q6 4 10 4h12q4 0 4 4v14H6ZM6 15h20M10 19h2M20 19h2M9 22v4M23 22v4M4 29h24',
  },
  { value: 'reshape', name: 'Reshape', stat: 'Bend a road or move a junction', icon: 'M4 24Q16 1 28 24M16 5v14M12 9l4-4 4 4' },
] as const;

/** How the bulldozer takes things away: a whole piece at a time, or with a
 *  brush of `radius` m. */
export const BULLDOZE_MODES = [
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
    help: 'Paint over roads to cut them away, a little at a time. Buildings stay in place. Undo restores the road.',
    icon: 'M13 16a3 3 0 1 0 6 0a3 3 0 1 0-6 0',
  },
  {
    radius: 18,
    name: 'Large brush',
    stat: '36 m across: a crossroads at a time',
    help: 'Paint over roads to clear them away in wide strokes. Buildings stay in place. Undo restores the road.',
    icon: 'M5 16a11 11 0 1 0 22 0a11 11 0 1 0-22 0',
  },
  {
    traffic: true,
    radius: 18,
    name: 'Clear traffic',
    stat: 'Vehicles only · roads and buildings stay in place',
    help: 'Paint over traffic to clear it. Buses return to service and their riders try driving.',
    icon: 'M3 19l3-7h10l3 7v5H3zM3 19h16M6 24v3m10-3v3M21 6l8 8m0-8-8 8',
  },
];

export function bulldozeMode() {
  return BULLDOZE_MODES[chosen('bulldoze-mode')];
}

export function setupToolbar(app: Application, sim: Sim, catalogue: Model[], showPreview: () => void) {
  /** Every kind of road the road tool lays, by the number the simulation
   *  gives it, and the groups they are in. Speeds are in km/h. */
  const roads = Array.from({ length: road_type_count() }, (_, road) => {
    const [forward, backward] = road_type_lanes(road);
    return { name: road_type_name(road), group: road_type_group(road), forward, backward, speed: road_type_speed(road) };
  });
  const roadGroupNames = Array.from({ length: road_group_count() }, (_, group) => road_group_name(group));
  /** The kinds of building, by the number the simulation gives each. */
  const KINDS = ['Residential', 'Commercial', 'Offices', 'Production'];

  const roadGroups = find('#road-groups');
  const roadOptions = find('#road-options');
  const roadTools = find('#road-tools');
  const roadModes = find('#road-modes');
  const buildModels = find('#build-models');
  const options = find('#options');
  const roadLevels = find('#road-levels');

  const buildKinds = find('#build-kinds');
  const junctionItems = find('#junction-items');
  const layoutItems = find('#layout-items');
  const bulldozeModes = find('#bulldoze-modes');

  const direction = find('#highway-direction');
  const busLanes = find('#road-bus');
  const roadCurves = find('#road-curves');

  const gridDensities = find('#grid-densities');

  /** The kind of road chosen. */
  function chosenRoad() {
    return roads[chosen('road-type')];
  }

  const divided = (road: (typeof roads)[number]) => road.speed >= 90 && !road.backward;
  function bothSides() {
    return roadMode() === 'road' && chosen('highway-direction') === 2;
  }

  // Show the speed and lane count together, even on a touch screen.
  function highwayIcon(road: (typeof roads)[number]) {
    const sign = document.createElement('span');
    sign.className = 'highway-sign';
    sign.setAttribute('aria-hidden', 'true');
    const limit = document.createElement('b');
    limit.textContent = String(road.speed);
    const lanes = document.createElement('span');
    lanes.textContent = road.forward + '+' + road.backward;
    const speed = road.speed / 3.6;
    lanes.style.backgroundColor = hex(roadColour(speed));
    lanes.style.color = hex(roadInk(speed));
    sign.append(limit, lanes);
    return sign;
  }

  let showingBoth: boolean | undefined;

  /** Tells the road tool the lanes of the kind of road chosen. */
  function chooseLanes() {
    const road = chosenRoad();
    const { forward, backward } = road;
    sim.set_road_lanes(forward, backward);
    busLanes.hidden = roadMode() !== 'road' || forward < 2 || divided(road);
    const sides = choices('road-bus');
    sides[2].parentElement!.hidden = !backward;
    if (sides[2].checked && !backward) sides[1].checked = true;
    if (!busLanes.hidden) sim.set_road_bus_lanes(chosen('road-bus'));
    direction.hidden = !divided(road);
    const both = bothSides();
    sim.set_highway_pair(!direction.hidden && both);
    if (showingBoth === both) return;
    showingBoth = both;
    for (const [i, choice] of choices('road-type').entries()) {
      const road = roads[i];
      if (!divided(road)) continue;
      const back = both ? road.forward : 0;
      const tile = choice.parentElement!;
      tile.querySelector('.highway-sign span')!.textContent = both ? `${road.forward}+${back}` : `${road.forward} ↑`;
      tile.dataset.stat = roadStat({ ...road, backward: back }) + (both ? ' · 18 m apart' : ' · one-way');
      tile.querySelector('.description')!.textContent = [tile.dataset.stat, tile.dataset.lock].filter(Boolean).join('. ');
    }
  }

  /** The speed limit of the kind of road chosen, m/s. */
  function roadSpeed(): number {
    return chosenRoad().speed / 3.6;
  }

  const pickers: Partial<Record<Tool, Picker>> = {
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
      parts: [layoutItems, find('#select-area')],
      last: [],
    },
    bulldoze: {
      items: 'bulldoze-mode',
      parts: [bulldozeModes],
      last: [],
    },
  };

  /** Whether the road chosen is a one-way street. */
  function oneWayChosen(): boolean {
    const road = chosenRoad();
    return road.backward === 0 && !(divided(road) && bothSides());
  }

  /** What a road is like, in a few words. */
  function roadStat({ forward, backward, speed }: (typeof roads)[number]): string {
    if (backward === 0) return `${speed} km/h · ${forward} lane${forward > 1 ? 's' : ''}`;
    return `${speed} km/h · ${forward}+${backward} lanes`;
  }

  /** The pick key of each thing, numbered afresh in each group after any
   *  keys reserved for elevation. A thing past the last pick key has none. */
  function keysInGroups<Thing>(things: Thing[], groupOf: (thing: Thing) => number, offset = 0): (string | undefined)[] {
    return things.map((thing, at) => {
      const pick = pickKeys[offset + things.slice(0, at).filter((other) => groupOf(other) === groupOf(thing)).length];
      return pick && shortcuts[pick].key;
    });
  }

  /** Fills a group of radio buttons named `name` with a button for each item,
   *  and chooses the first. */
  function fill(group: HTMLElement, name: string, items: Item[]) {
    group.append(...items.map((item) => tile(name, item)));
    choices(name)[0].checked = true;
  }

  // The choices of roads and of buildings, from what the simulation says can
  // be built.
  const roadKeys = keysInGroups(roads, (road) => road.group, LEVEL_ITEMS.length);
  fill(
    roadGroups,
    'road-group',
    roadGroupNames.map((name, group) => {
      const inGroup = roads.filter((road) => road.group === group);
      // Arrows both ways, or one way, so that the tab reads apart from the
      // roads under it.
      const oneWay = inGroup[0].backward === 0;
      const highway = inGroup.some(divided);
      const stat = highway ? 'Country roads, expressways and motorways' : inGroup.map((road) => road.name).join(', ');
      const icon = lineIcon(highway ? HIGHWAY_ICON : oneWay ? ONE_WAY_ICON : TWO_WAY_ICON);
      return { value: String(group), name, icon, stat, shortcut: 'road', steps: true, named: true };
    }),
  );
  fill(
    roadOptions,
    'road-type',
    roads.map((road, at) => ({
      value: String(at),
      name: road.name,
      icon: road.speed >= 90 ? highwayIcon(road) : roadIcon(road.forward, road.backward, road.speed),
      stat: roadStat(road),
      key: roadKeys[at],
    })),
  );
  fill(
    roadModes,
    'road-mode',
    ROAD_MODES.map(({ icon, ...mode }) => ({
      ...mode, named: true, icon: lineIcon(icon), shortcut: mode.value === 'road' ? undefined : mode.value,
    })),
  );
  fill(
    roadCurves,
    'road-curve',
    CURVE_SHAPES.map(({ icon, ...shape }, at) => ({ ...shape, value: String(at), icon: lineIcon(icon), shortcut: 'curve', steps: true })),
  );
  if (matchMedia('(pointer: coarse)').matches) choices('road-curve')[1].checked = true;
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
      key: String(at + 1),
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
  fill(junctionItems, 'junction', JUNCTION_ITEMS.map(item => ({ ...item, named: true })));
  fill(layoutItems, 'layout', LAYOUT_ITEMS);
  for (const choice of choices('layout')) {
    if (isInterchange(Number(choice.value))) choice.parentElement!.dataset.previewable = '';
  }
  fill(
    bulldozeModes,
    'bulldoze-mode',
    BULLDOZE_MODES.map(({ name, stat, icon }, at) => ({ value: String(at), name, stat, named: true, icon: lineIcon(icon), key: String(at + 1) })),
  );
  for (const picker of Object.values(pickers)) {
    const group = (name: string) => choices(name)[0].closest<HTMLElement>('[role="radiogroup"]')!;
    if (picker.tabs) group(picker.tabs).addEventListener('change', () => showGroup(picker));
    group(picker.items).addEventListener('change', () => {
      picker.last[groupChosen(picker)] = checked(picker.items).value;
    });
    showGroup(picker);
  }
  chooseLanes();
  options.addEventListener('change', chooseLanes);
  busLanes.addEventListener('change', () => {
    play('choose');
    chooseLanes();
    showPreview();
  });
  direction.addEventListener('change', () => {
    play('choose');
    chooseLanes();
    showPreview();
  });
  roadLevels.addEventListener('change', () => {
    const level = chosen('road-level');
    play(level > sim.road_level() ? 'up' : 'down');
    sim.set_road_level(level);
    showPreview();
  });

  const slip = roads.findIndex(road => road.name === 'Slip road');
  return { slip, roads, chooseLanes, pickers, modelIconUrls, roadSpeed, oneWayChosen, buildModels };
}
