import { Application, Container, Graphics } from 'pixi.js';
import { Sim, lane_width, park_reach, pavement, vehicle_length } from '../pkg/sim_wasm.js';
import { drawBuildings, footprint, type Model } from './buildings';
import type { View } from './camera';
import { find } from '../dom';
import { Cars } from './cars';
import { Decks, levelOf } from './decks';
import { KERB, eachLine, polyline } from './draw';
import { paintArrows, readSigns, type LaneSign } from './lanes';
import { RingLayer } from './lost-time';
import { Trees, drawGround, drawTerrain } from './scenery';
import { play } from '../sound';
import { CONGESTION_KEY, TRAFFIC_KEY, TrafficOverlay, showKey } from './traffic';
import { CLOSED, HEDGE, INK, MOODS, ROAD_COLOURS, SLOWNESS, roadColour } from '../theme';
import { drawBridges, drawMarkings, outlineAlpha } from './roads';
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

export function createScene(app: Application, sim: Sim, catalogue: Model[]) {
  // Everything in `map` is positioned in metres; the camera moves and scales it.
  const map = new Container();
  app.stage.addChild(map);
  const ground = new Graphics();
  const water = new Graphics();
  const mountains = new Graphics();
  const bridgeLayer = new Graphics();
  const driveLayer = new Graphics();
  const distantKerbs = new Graphics();
  const kerbs = new Graphics();
  const outlines = [[kerbs, KERB], [distantKerbs, 3 * KERB]] as const;
  // Faster roads cover the start of a slip road where the two overlap.
  const surfacesByColour = new Map(ROAD_COLOURS.map(color => [color, new Graphics()]));
  const markings = new Graphics();
  const turnArrowLayer = new Graphics();
  const directionLayer = new Graphics();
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
    distantKerbs,
    kerbs,
    ...surfacesByColour.values(),
    markings,
    turnArrowLayer,
    directionLayer,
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
  }

  function showDirections(road: number | 'all', redraw = false) {
    if (showing === road && !redraw) return;
    showing = road;
    paintLevels(directions, road === 'all' ? hints : hints.filter(sign => sign.road === road));
  }

  const congestionLayer = new Graphics();
  map.addChildAt(congestionLayer, map.getChildIndex(trafficLayer) + 1);
  const congestion = new TrafficOverlay(congestionLayer, { at: 1 }, SLOWNESS, 2);

  // Roads. Redrawn only when the simulation says they changed.
  let drawnRoads = -1;
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];

  function drawRoads() {
    if (drawnRoads === sim.road_changes()) return;
    drawnRoads = sim.road_changes();
    const roads = sim.roads();
    [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const layer of [bridgeLayer, kerbs, distantKerbs, ...surfacesByColour.values(), markings]) layer.clear();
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
    decks.draw(sim.raised_roads(), sim.raised_junctions(), lane_width());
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
    // The surfaces between junctions, by how wide they are, to draw each
    // width in one go.
    const surfaces = sim.road_surfaces();
    const byWidth = new Map<number, Map<number, [number, number][]>>();
    eachLine(surfaces, 2, (from, to, at) => {
      const color = roadColour(surfaces[at + 1]);
      const width = surfaces[at + 2];
      const byColour = byWidth.get(width) ?? new Map<number, [number, number][]>();
      const lines = byColour.get(color) ?? [];
      lines.push([from, to]);
      byColour.set(color, lines);
      byWidth.set(width, byColour);
    });
    // All the outlines go under all the surfaces, so that roads run into each
    // other at a junction with no line between them.
    for (const [width, byColour] of byWidth) {
      for (const [color, lines] of byColour) {
        const layer = surfacesByColour.get(color)!;
        for (const [from, to] of lines) {
          for (const [outline] of outlines) polyline(outline, surfaces, from, to);
          polyline(layer, surfaces, from, to);
        }
        layer.stroke({ width, color, join: 'round' });
      }
      for (const [outline, edge] of outlines) outline.stroke({ width: width + 2 * edge, color: INK, join: 'round' });
    }
    // Where roads meet: the patch between the ends of their surfaces, and a
    // round one no wider than the narrowest road, which rounds off the outside
    // of a corner. A dead end has none: it stops square.
    const junctions = sim.junctions();
    eachLine(junctions, 4, (from, to, at) => {
      const [radius, x, y] = [junctions[at + 1], junctions[at + 3], junctions[at + 4]];
      const color = roadColour(junctions[at + 2]);
      const layer = surfacesByColour.get(color)!;
      const corners = Array.from(junctions.subarray(from, to));
      for (const [outline, edge] of outlines) {
        outline.poly(corners).fill(INK).stroke({ width: 2 * edge, color: INK, join: 'round' });
        outline.circle(x, y, radius + edge).fill(INK);
      }
      layer.poly(corners).fill(color);
      layer.circle(x, y, radius).fill(color);
    });

    drawMarkings(markings, sim.markings(), lane_width());
    drawBridges(bridgeLayer, sim.bridges());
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

  const overlayKey = find('#overlay-key');

  let overlay = 'none';
  const useBands = [
    { upTo: 1, color: 0xadb5bd, words: 'empty' },
    { upTo: 3, color: 0x4dabf7, words: '1–2' },
    { upTo: 6, color: 0x845ef7, words: '3–5' },
    { upTo: Infinity, color: 0xf06595, words: '6+ vehicles' },
  ];

  /** Shows what the overlay that is on lays over the map, and the key to it. */
  function showOverlay() {
    overlay = checked('overlay').value;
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

  function bounds() {
    return { left, top, right, bottom };
  }

  function refreshOverlays(frames: number) {
    distantKerbs.alpha = outlineAlpha(map.scale.x);
    distantKerbs.visible = distantKerbs.alpha > 0;

    // Traffic builds up and clears slowly: twice a second is plenty, and at
    // once when the map is zoomed.
    if (trafficLayer.visible && (frames % 30 === 0 || traffic.zoom !== map.scale.x)) drawTraffic();
    if (congestionLayer.visible && (frames % 30 === 0 || congestion.zoom !== map.scale.x)) drawCongestion();

    // Moods & logistics change more slowly still.
    if (moodLayer.visible && frames % 60 === 0) drawMoods();
    if (logisticsLayer.visible && frames % 30 === 0) drawLogistics();
  }

  return {
    map, preview, selection, controlLayer, cars, decks, ringLayers, bounds, plots,
    drawRoads, drawTown, showOverlay, showDirections, refreshOverlays,
  };
}
