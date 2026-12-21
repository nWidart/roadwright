import { Application, Container, Graphics, RendererType } from 'pixi.js';
import { Sim, lane_width, park_reach, pavement, resource_name, vehicle_length } from '../pkg/sim_wasm.js';
import { drawBuildings, footprint, type Model } from './buildings';
import { BusShelters } from '../transit/shelters';
import { BusDemand } from './demand';
import { Logistics } from './logistics';
import type { Bounds, View } from './camera';
import { signposts } from '../junctions/signs';
import { asphalt, pierClearance, streets, viaduct } from './streets';
import { Faces, Ghost, Solids } from './solids';
import type { Projection } from './projection';
import { Parking } from './parking';
import { Cars } from './cars';
import { Decks, levelOf } from './decks';
import { eachLine } from './draw';
import { RoadTargets } from './road-targets';
import { RoadPaint } from './road-paint';
import { Roadside } from './roadside';
import { paintArrows, raisedArrows, readSigns, type LaneSign } from './lanes';
import { RingLayer } from './lost-time';
import { grassReach, meadow } from './grass';
import { Trees, drawGround, drawTerrain } from './scenery';
import { Clearing } from './clearing';
import { Cover, Land } from './cover';
import { play } from '../sound';
import { CanvasTrafficOverlay, TrafficOverlay } from './traffic';
import { Environment } from './environment';
import { OverlayKey } from './overlay-key';
import { classify, layers, type Layer } from './overlay-bands';
import { CLOSED, HEDGE, INK } from '../theme';
import { drawBridges, outlineAlpha } from './roads';
import { checked } from '../tools/choices';

/** Models that reach beyond their own ground, by name. */
const PARK = 'Park';

export type Scene = ReturnType<typeof createScene>;

export interface TownMap {
  sim: Sim;
  scene: Scene;
  view: View;
  catalogue: Model[];
}

export function createScene(app: Application, sim: Sim, catalogue: Model[], light = false) {
  // Everything in `map` is positioned in metres; the camera moves and scales it.
  const map = new Container();
  app.stage.addChild(new Container()).addChild(map);
  const roadTargets = app.stage.addChild(new RoadTargets());
  const relief = app.renderer.type === RendererType.WEBGL
    ? {
      town: new Solids(), garden: new Solids(), forest: new Solids(), peaks: new Solids(), streets: new Solids(),
      deck: new Solids('deck'), asphalt: new Solids('asphalt'), posts: new Solids(),
      arrows: new Solids(), directions: new Solids(),
    } : null;
  const roadside = relief ? new Roadside(sim, light) : null;
  const ground = new Graphics();
  const water = new Graphics();
  const mountains = new Graphics();
  const bridgeLayer = new Graphics();
  const driveLayer = new Graphics();
  /** Soft edges round the lots, under them, in the tilted view. */
  const lotEdges = new Graphics();
  const paint = new RoadPaint(lane_width());
  const { distantKerbs, kerbs, surfacesByColour, markings } = paint;
  const turnArrowLayer = new Graphics();
  const directionLayer = new Graphics();
  const trafficLayer = new Container();
  const parking = new Parking();
  const cars = new Cars(app.renderer, vehicle_length());
  const buildingLayer = new Graphics();
  /** The flat roofs of the buildings that also stand in 3D. */
  const overheadLayer = new Graphics();
  const moodLayer = new Graphics();
  const demand = new BusDemand();
  const shelters = new BusShelters(map, !!relief);
  const logistics = new Logistics(resource_name);
  const logisticsLayer = logistics.layer;
  app.stage.addChild(logistics.captions);
  logisticsLayer.visible = logistics.captions.visible = false;
  const treeLayer = new Graphics();
  const selection = new Graphics();
  const environment = new Environment(sim);
  const preview = new Graphics();
  const ghost = relief ? new Ghost() : null;
  /** Traffic lights and signs. */
  const controlLayer = new Graphics();
  // The country never changes. Roads and buildings clear room in it.
  const treeSpots = sim.trees();
  const terrain = sim.terrain();
  const clearing = new Clearing();
  // Plants on the ground near the camera. Phones and the canvas leave them out.
  const cover = relief && !light ? new Cover(new Land(terrain, treeSpots), clearing) : undefined;
  map.addChild(
    ground,
    meadow(!!relief),
    water,
    mountains,
    ...(roadside ? [roadside.ground] : []),
    bridgeLayer,
    lotEdges,
    driveLayer,
    distantKerbs,
    kerbs,
    paint.tapers,
    ...surfacesByColour.values(),
    ...(relief ? [relief.asphalt] : []),
    markings,
    turnArrowLayer,
    directionLayer,
    trafficLayer,
    ...(relief ? [relief.streets] : []),
    ...(roadside ? [roadside.rails] : []),
    cars.layer,
    buildingLayer,
    overheadLayer,
    ...(cover ? [cover] : []),
    ...(relief ? [relief.town, relief.garden, relief.forest, relief.peaks] : []),
    environment.layer,
    moodLayer,
    logisticsLayer,
    treeLayer,
    shelters.layer,
    ...(relief ? [relief.deck, relief.arrows, relief.directions] : []),
    ...(relief ? [relief.posts] : []),
    ...(roadside ? [roadside.lamps] : []),
    controlLayer,
    demand.layer,
    selection,
    preview,
  );
  if (ghost) map.addChild(ghost);
  const planPaint = map.addChild(new Graphics());
  const guides = map.addChild(new Graphics());

  // The country never changes: drawn once.
  if (!relief) drawGround(ground, treeSpots);
  const surface = drawTerrain(water, mountains, terrain, relief?.peaks);
  if (surface?.water) map.addChildAt(surface.water.mesh, map.getChildIndex(water) + 1);
  if (surface?.fields) map.addChildAt(surface.fields, map.getChildIndex(water));
  // On phones, reuse the overhead crowns in both views. This saves a
  // second mesh for each tree while keeping the solid town.
  const forest = light ? undefined : relief?.forest;
  const trees = new Trees(treeLayer, treeSpots, clearing, forest);
  // Raised roads, over everything on the ground, with the overlays of their
  // lanes on them.
  const decks = new Decks(sim.highest_level());
  map.addChildAt(decks.layer, map.getChildIndex(treeLayer) + 1);
  // A planned road covers the traffic at its level but passes under higher decks.
  const roadPlans = [new Graphics()];
  map.addChildAt(roadPlans[0], map.getChildIndex(decks.layer));
  for (const { marks } of decks.levels.slice(1)) roadPlans.push(marks.addChild(new Graphics()));
  function clearPreview() {
    preview.clear();
    environment.proposal = undefined;
    planPaint.clear();
    guides.clear();
    for (const layer of roadPlans) layer.clear();
    if (ghost) ghost.visible = false;
  }
  const RoadOverlay = app.renderer.type === RendererType.CANVAS ? CanvasTrafficOverlay : TrafficOverlay;
  // flatMap, not map: `levels` has nothing at the ground, and flatMap skips it.
  const raisedOverlays = decks.levels.flatMap(({ overlays }, level) => {
    const [trafficOn, congestionOn] = [new Container(), new Container()];
    overlays.addChild(trafficOn, congestionOn);
    return [
      {
        level,
        traffic: new RoadOverlay(trafficOn, 0.8 * lane_width()),
        congestion: new RoadOverlay(congestionOn, { at: 1 }, 2),
      },
    ];
  });
  const traffic = new RoadOverlay(trafficLayer, 0.8 * lane_width());
  // Rings over the junctions where drivers lose the most time: one layer on
  // the ground, under the raised roads, and one over the cars of each level.
  const ringLayers = [new RingLayer(map), ...decks.levels.slice(1).map(({ marks }) => marks.addChild(new RingLayer(map)))];
  map.addChildAt(ringLayers[0], map.getChildIndex(decks.layer));
  // Paint arrows on the same deck as the lane. Temporary directions sit
  // separately so hovering a highway never redraws the permanent markings.
  const arrows = [turnArrowLayer, ...decks.levels.slice(1).map(({ overlays }) => overlays.addChildAt(new Graphics(), 0))];
  const directions = [directionLayer, ...decks.levels.slice(1).map(({ overlays }) => overlays.addChildAt(new Graphics(), 1))];
  let hints: LaneSign[] = [];
  let showing: number | 'all' = -1;

  function paintLevels(layers: Graphics[], signs: LaneSign[]) {
    const byLevel = layers.map(() => [] as LaneSign[]);
    for (const sign of signs) byLevel[levelOf(sign.height, decks.highest)].push(sign);
    layers.forEach((layer, level) => paintArrows(layer, byLevel[level]));
    if (relief) {
      const raised = layers === arrows ? relief.arrows : relief.directions;
      raised.replace(raisedArrows(signs, levelHeight));
    }
  }

  function showDirections(road: number | 'all', redraw = false) {
    if (showing === road && !redraw) return;
    showing = road;
    paintLevels(directions, road === 'all' ? hints : hints.filter(sign => sign.road === road));
  }

  const congestionLayer = new Container();
  map.addChildAt(congestionLayer, map.getChildIndex(trafficLayer) + 1);
  const congestion = new RoadOverlay(congestionLayer, { at: 1 }, 2);

  // Roads. Redrawn only when the simulation says they changed.
  let drawnRoads = -1;
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];

  const levelHeight = sim.level_height();
  let lifted = false;
  let hasDecks = false;
  let strips: Float32Array = new Float32Array();
  let raised: Float32Array = new Float32Array();

  function paintRoads() {
    bridgeLayer.clear();
    const bridges = sim.bridges_for_view(lifted);
    strips = sim.pavement(lifted);
    const junctions = sim.junctions_for_view(lifted);
    paint.draw(strips, junctions, sim.markings_for_view(lifted));
    relief?.asphalt.replace(asphalt(strips, junctions));
    drawBridges(bridgeLayer, bridges, 'built');
    return bridges;
  }

  function drawRoads() {
    if (drawnRoads === sim.road_changes()) return;
    drawnRoads = sim.road_changes();
    const roads = sim.roads();
    [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
    clearing.clearRoads(roads, { sidewalks: sim.sidewalks(), pavement: pavement(), junctions: sim.junctions_for_view(true) });
    trees.draw();
    const lanes = sim.lanes();
    traffic.setLanes(lanes);
    congestion.setLanes(roads);
    const [laneLevels, roadLevels] = [sim.lane_levels(), sim.road_levels()];
    for (const raised of raisedOverlays) {
      raised.traffic.setLanes(lanes, (lane) => laneLevels[lane] === raised.level);
      raised.congestion.setLanes(roads, (road) => roadLevels[road] === raised.level);
    }
    raised = sim.raised_pavement();
    const junctions = sim.raised_junctions();
    hasDecks = raised.length > 0;
    decks.draw(raised, junctions, lane_width());
    relief?.deck.replace(viaduct(raised, junctions, levelHeight, lane_width(),
      hasDecks ? pierClearance(roads, roadLevels, levelHeight) : undefined));
    const bridges = paintRoads();
    if (relief) {
      const ground = hasDecks && !lifted ? sim.bridges_for_view(true) : bridges;
      const overhead = hasDecks ? { roads, levels: roadLevels } : undefined;
      relief.streets.replace(streets(sim.sidewalks(), ground, pavement(), overhead));
    }
    const signs = readSigns(sim.turn_arrows(), sim.floats_per_lane());
    paintLevels(arrows, signs.filter(sign => sign.road < 0));
    hints = signs.filter(sign => sign.road >= 0);
    showDirections(showing, true);
    if (roads.length === 0) return;

    eachLine(roads, 2, (from, to) => {
      for (let point = from; point < to; point += 2) {
        left = Math.min(left, roads[point]);
        right = Math.max(right, roads[point]);
        top = Math.min(top, roads[point + 1]);
        bottom = Math.max(bottom, roads[point + 1]);
      }
    });
  }

  // The buildings: redrawn only when the simulation says they changed, as
  // the town builds by itself.
  let drawnBuildings = -1;
  let buildings: Float32Array = new Float32Array();
  let plotBounds: Bounds[] = [];

  let ends: number[] = [];

  function pickPlot([x, y]: [number, number], view: Projection, above = 0): [number, number] | null {
    if (!relief?.town.visible || !view.tilted) return null;
    let best = above, found = -1;
    // Reject distant plots before testing their walls and roofs. The
    // tallest stack is 32 metres and the shallowest angle is 25 degrees.
    for (let i = 0; i < plotBounds.length; i++) {
      const plot = plotBounds[i];
      if (x < plot.left - 75 || x > plot.right + 75 || y < plot.top - 75 || y > plot.bottom + 75) continue;
      const height = relief.town.heightAt(ends[i - 1] ?? 0, ends[i], x, y, view);
      if (height > best) { best = height; found = i; }
    }
    return found < 0 ? null : [buildings[found * 6], buildings[found * 6 + 1]];
  }

  function pickRoad(ground: [number, number], view: Projection): [number, number] {
    if (!relief || !lifted) return ground;
    const [x, y] = ground;
    const h = relief.deck.heightAt(0, relief.deck.end, x, y, view);
    const offset = h * view.rise / view.squash;
    return [x + offset * view.sin, y + offset * view.cos];
  }

  // Look and its tooltip must agree when a bus passes in front of a
  // shelter or a building hides the far side of the street.
  function lookAt(ground: [number, number], view: Projection) {
    const bus = cars.busAt(ground, view);
    const shelter = shelters.at(...ground);
    const height = Math.max(bus?.height ?? 0, shelter?.height ?? 0);
    const plot = pickPlot(ground, view, height);
    if (plot) return { plot };
    if (lifted && relief && (shelter || bus) &&
        relief.deck.heightAt(0, relief.deck.end, ...ground, view) > height) return {};
    if (bus && bus.height === height) return { bus };
    return { shelter };
  }

  let postRevision = -1, postLevel = -1;
  function drawTown(view: Projection, showDecks: boolean) {
    if (relief) {
      const { tilted } = view;
      // Use the map's layered paint for traffic readings and brush strokes.
      const solid = tilted && showDecks && overlay === 'none';
      if (solid !== lifted) {
        lifted = solid;
        if (hasDecks) paintRoads();
      }
      decks.layer.visible = !lifted;
      relief.deck.visible = relief.arrows.visible = relief.directions.visible = lifted;
      relief.asphalt.visible = map.scale.x > 1.7 && overlay === 'none';
      relief.posts.visible = tilted && map.scale.x >= 1;
      const level = lifted ? levelHeight : 0;
      if (relief.posts.visible && (postRevision !== sim.edit_revision() || postLevel !== level)) {
        relief.posts.replace(signposts(sim.junction_controls(), level, lane_width()));
        postRevision = sim.edit_revision();
        postLevel = level;
      }
      relief.streets.visible = tilted && map.scale.x >= 0.65;
      relief.town.visible = relief.garden.visible = tilted && !moodLayer.visible && !logisticsLayer.visible;
      overheadLayer.visible = !relief.town.visible;
      lotEdges.visible = tilted;
      relief.forest.visible = relief.peaks.visible = tilted;
      // Overlays read best on bare ground.
      cover?.show(tilted && overlay === 'none', map.scale.x, app.screen);
      treeLayer.visible = !forest || !tilted;
    }
    roadTargets.place(sim, map, view, lifted ? levelHeight : 0);
    drawBuildingsIfChanged();
    roadside?.refresh(view, map.scale.x, pavement(), app.screen);
  }

  function drawBuildingsIfChanged() {
    if (drawnBuildings === sim.building_changes()) return;
    drawnBuildings = sim.building_changes();
    buildings = sim.buildings();
    ends = [];
    const closed = new Set(sim.closed_buildings());
    const solids = relief
      ? { faces: new Faces(), garden: new Faces(), ends, closed, overhead: overheadLayer, edges: lotEdges } : undefined;
    const layouts = drawBuildings(driveLayer, buildingLayer, buildings, catalogue, pavement(), solids, sim.building_designs());
    parking.layout(sim.parking_plots(), layouts);
    if (solids) {
      relief?.town.replace(solids.faces);
      relief?.garden.replace(solids.garden);
    }
    const all = plots();
    // Compute these once per edit, not once per label on every frame.
    plotBounds = all.map(({ plot, x, y }) => {
      const w = Math.max(Math.abs(plot[0] - x), Math.abs(plot[2] - x));
      const h = Math.max(Math.abs(plot[1] - y), Math.abs(plot[3] - y));
      return { left: x - w, right: x + w, top: y - h, bottom: y + h };
    });
    drawClosed(all, closed);
    clearing.clearBuildings(all.map(({ plot }) => plot));
    trees.draw();
    if (moodLayer.visible || overlay === 'air' || overlay === 'noise' || demand.layer.visible) drawOverlay();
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
  function drawClosed(all: { plot: number[] }[], closed: Set<number>) {
    for (const at of closed) buildingLayer.poly(all[at].plot);
    if (closed.size > 0) buildingLayer.fill({ color: CLOSED, alpha: 0.7 });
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

  // Mark the lane or plot the camera found, even when its neighbours match too.
  const target = map.addChild(new Graphics());
  target.circle(0, 0, 17).stroke({ width: 5, color: INK })
    .circle(0, 0, 17).stroke({ width: 2, color: 0xffffff });
  target.visible = false;
  let marked = -1;
  let overlay: Layer | 'none' = 'none';
  const overlayKey = new OverlayKey(drawOverlay, index => {
    if (demand.layer.visible) {
      demand.locate(index);
      return;
    }
    marked = index;
    if (trafficLayer.visible) return traffic.position(index);
    if (congestionLayer.visible) return congestion.position(index);
    if (logisticsLayer.visible) return logistics.position(index);
    return { x: buildings[index * 6], y: buildings[index * 6 + 1] };
  });

  function showOverlay() {
    const next = checked('overlay').value as Layer | 'none';
    if (next !== overlay) {
      marked = -1;
      target.visible = false;
      overlayKey.show(next, false, sim.generated_play());
    }
    overlay = next;
    trafficLayer.visible = overlay === 'traffic' || overlay === 'usage';
    congestionLayer.visible = overlay === 'congestion';
    logisticsLayer.visible = logistics.captions.visible = overlay === 'logistics';
    demand.layer.visible = overlay === 'demand';
    moodLayer.visible = ['mood', 'access', 'noise', 'air'].includes(overlay);
    for (const raised of raisedOverlays) {
      raised.traffic.layer.visible = trafficLayer.visible;
      raised.congestion.layer.visible = congestionLayer.visible;
    }
    drawOverlay();
  }

  function readings(layer: Layer) {
    switch (layer) {
      case 'traffic': return sim.lane_delays();
      case 'usage': return sim.lane_usage();
      case 'congestion': return sim.road_slowness();
      case 'logistics':
        return logistics.update(sim.supply_sites(), sim.supply_pairs(), drawnBuildings, map.scale.x, sim.supply_focus());
      case 'mood': return sim.building_moods();
      default: return sim.building_effects();
    }
  }

  function drawOverlay() {
    if (overlay === 'none') return;
    if (overlay === 'demand') {
      return demand.update(buildings, sim.bus_demand(), overlayKey, map.scale.x);
    }
    const { groups, counts } = classify(overlay, readings(overlay));
    const { bands } = layers[overlay];
    const { filter } = overlayKey;
    if (marked >= 0 && (filter < 0 || groups[marked] !== filter || overlayEdit !== sim.edit_revision())) {
      marked = -1;
      target.visible = false;
    }
    overlayKey.update(overlay, groups, counts, overlay === 'logistics' ? logistics.title : undefined);
    if (trafficLayer.visible || congestionLayer.visible) {
      const kind = trafficLayer.visible ? 'traffic' : 'congestion';
      const ground = trafficLayer.visible ? traffic : congestion;
      ground.draw(groups, map.scale.x, bands, filter);
      for (const raised of raisedOverlays) raised[kind].draw(groups, map.scale.x, bands, filter);
    } else if (logisticsLayer.visible) {
      logistics.draw(groups, bands, filter);
    } else {
      // Show the field over the town. Solid plot colours are for isolated matches.
      moodLayer.visible = filter >= 0 || !sim.generated_play() || (overlay !== 'air' && overlay !== 'noise');
      if (moodLayer.visible) drawPlots(groups, bands, filter);
    }
  }

  let lastGroups: Int8Array | undefined;
  let lastPlots = -1;
  let lastLayer = '';
  let lastFilter = -1;

  function drawPlots(groups: Int8Array, bands: { color: number }[], filter: number) {
    if (lastPlots === drawnBuildings && lastLayer === overlay && lastFilter === filter &&
        groups.every((group, i) => group === lastGroups?.[i])) return;
    lastGroups = groups;
    lastPlots = drawnBuildings;
    lastLayer = overlay;
    lastFilter = filter;
    moodLayer.clear();
    const all = plots();
    if (overlay === 'mood' && filter < 0) {
      const parks = all.filter(({ model }) => catalogue[model].name === PARK);
      for (const { x, y } of parks) moodLayer.circle(x, y, park_reach());
      if (parks.length > 0) {
        moodLayer.fill({ color: HEDGE, alpha: 0.12 }).stroke({ width: 1.2, color: HEDGE, alpha: 0.8 });
      }
    }
    bands.forEach(({ color }, index) => {
      if ((filter >= 0 && filter !== index) || !groups.includes(index)) return;
      all.forEach(({ plot }, i) => { if (groups[i] === index) moodLayer.poly(plot); });
      moodLayer.fill(color).stroke({ width: 0.8, color: INK, join: 'round' });
    });
  }

  function bounds() {
    return { left, top, right, bottom };
  }

  let overlayTime = -1;
  let overlayEdit = -1;
  function refreshOverlays(frames: number, bounds: Bounds) {
    distantKerbs.tint = roadTargets.highlightEdges ? 0xffd84d : INK;
    distantKerbs.alpha = roadTargets.highlightEdges ? 1 : outlineAlpha(map.scale.x);
    distantKerbs.visible = distantKerbs.alpha > 0;

    environment.refresh(overlay, overlayKey.filter, bounds, frames);
    if (overlay === 'none') return;
    if ((overlay === 'air' || overlay === 'noise') && environment.layer.visible && overlayKey.filter < 0) {
      overlayKey.fieldHint(overlay, environment.hasSources(overlay));
    }
    // Plot colours reuse the card's survey. Refresh the other overlays
    // between status updates.
    const due = moodLayer.visible ? frames % 60 === 0 : frames % 30 === 3;
    const changed = overlayEdit !== sim.edit_revision() || (due && overlayTime !== sim.time());
    const resized = (trafficLayer.visible && traffic.zoom !== map.scale.x) ||
      (congestionLayer.visible && congestion.zoom !== map.scale.x) ||
      (logisticsLayer.visible && logistics.zoom !== map.scale.x);
    // Picking a building narrows the freight map to it at once.
    const picked = logisticsLayer.visible && logistics.focusChanged(sim.supply_focus());
    if (picked) {
      marked = -1;
      target.visible = false;
    }
    if (changed || resized || picked) {
      drawOverlay();
      overlayEdit = sim.edit_revision();
      overlayTime = sim.time();
    }
    if (marked >= 0) target.scale.set(1 / map.scale.x);
    if (logisticsLayer.visible) logistics.cull(bounds);
    if (demand.layer.visible) demand.refresh(map.scale.x, overlayKey, bounds);
  }

  return {
    /** Half the side of the grass under the map, m. */
    grassReach: grassReach(!!relief),
    map, preview, environment, guides, planPaint, roadPlans, clearPreview, selection, roadTargets, demand, shelters, controlLayer, cars, parking, decks, ringLayers, bounds, plots, terrain,
    get strips() { return strips; },
    get raised() { return raised; },
    get elevation() { return lifted ? levelHeight : 0; },
    advanceWater: surface?.water?.advance,
    drawRoads, drawTown, drawBuildingsIfChanged, ghost, pickRoad, pickPlot, lookAt, showOverlay, showDirections, refreshOverlays,
    get plotBounds() { return plotBounds; },
    get overlay() { return overlay; },
    setOverlayCamera(centreOn: (x: number, y: number) => void) {
      overlayKey.locate = (x, y) => {
        centreOn(x, y);
        target.position.set(x, y);
        target.visible = true;
      };
    },
  };
}
