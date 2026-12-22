// What lies beside a road: the worn verge, guard rails along motorways,
// marker posts along country roads and street lamps on town sidewalks. All
// of it is worked out again from the road strips after each road edit,
// like the roads themselves. When only buildings change, only the lamps
// near them are worked out again.
import { Container, Geometry, GlProgram, Mesh, Point, Shader, State, type Rectangle } from 'pixi.js';
import type { Sim } from '../pkg/sim_wasm.js';
import { INK, ROADSIDE_EARTH, ROADSIDE_GRASS, SHRUBS, glsl, mix } from '../theme';
import { softNoiseShader } from './noise';
import { ring, shrub } from './architecture';
import { WALK_SHOULDER, boxOf, overlaps, shoulderWidth } from './clearing';
import { Grid, eachLine, inside, keyOf, noise } from './draw';
import type { Box } from './land';
import { Faces, Solids } from './solids';
import type { Projection } from './projection';
import { ledge, point, sections, type Section } from './strips';
import { railRuns } from './streets';

/** Distance between lamps on one side of a street, m. Lamps on the other
 *  side stand halfway between. */
export const LAMP_SPACING = 32;
/** Width of a lamp post, m. Lamps are hidden when this is under 2 pixels. */
const LAMP_WIDTH = 0.3;
/** Distance between marker posts along a country road, m. */
const MARKER_SPACING = 50;
/** Distance from the edge of a road to a guard rail or a marker post, m. */
const POST_OFFSET = 1.1;

/** How far past its width the uneven edge of a shoulder may reach. */
const RAGGED = 1.25;

/** Flat ground paint beside a road. Each corner carries how far it lies
 *  out from the edge, the width of the shoulder there, and whether it is
 *  beside a sidewalk; the shader draws the shoulder from those. */
class Verge {
  positions: number[] = [];
  /** Distance out from the edge, shoulder width, 1 beside a sidewalk. */
  edges: number[] = [];
  indices: number[] = [];

  /** `width` can change between bands: it holds from there on. */
  constructor(public width: number, private walk = 0) {}

  private add(x: number, y: number, out: number) {
    this.positions.push(x, y);
    this.edges.push(out, this.width, this.walk);
    return this.positions.length / 2 - 1;
  }

  /** How far the geometry reaches: the most the uneven edge can. */
  get reach() { return this.width * RAGGED + 0.1; }

  /** A band out from the edge at each point, joined into quads. A point
   *  that is left out breaks the band. */
  band(points: { x: number; y: number; nx: number; ny: number; keep: boolean }[]) {
    let last: number[] | null = null;
    for (const p of points) {
      if (!p.keep) { last = null; continue; }
      const next = [0, this.reach].map(out => this.add(p.x + p.nx * out, p.y + p.ny * out, out));
      if (last) this.join(last, next);
      last = next;
    }
  }

  /** Round a corner, from one direction to the other. */
  fan(x: number, y: number, from: number, sweep: number) {
    const steps = Math.max(1, Math.ceil(Math.abs(sweep) / (Math.PI / 8)));
    this.band(Array.from({ length: steps + 1 }, (_, i) => {
      const angle = from + sweep * i / steps;
      return { x, y, nx: Math.cos(angle), ny: Math.sin(angle), keep: true };
    }));
  }

  private join(a: number[], b: number[]) {
    this.indices.push(a[0], b[0], b[1], a[0], b[1], a[1]);
  }
}

type Dry = (x: number, y: number) => boolean;

/** Both edges of every road strip, and round every junction. `dry` says
 *  where there is ground: a bridge has no verge. */
export function verges(strips: Float32Array, junctions: Float32Array, dry: Dry = () => true) {
  const verge = new Verge(0);
  eachLine(strips, 3, (from, to, at) => {
    const path = sections(strips.subarray(from, to));
    const edge = strips[at + 2] / 2;
    verge.width = shoulderWidth(Math.min(strips[at + 1], strips[at + 3]));
    const keep = path.map(p => dry(p.x, p.y));
    for (const side of [-1, 1]) {
      verge.band(path.map((p, i) => ({
        x: p.x + side * edge * p.nx, y: p.y + side * edge * p.ny, nx: side * p.nx, ny: side * p.ny, keep: keep[i],
      })));
    }
  });
  eachLine(junctions, 4, (from, to, at) => {
    verge.width = shoulderWidth(junctions[at + 2]);
    const corners: number[] = [];
    for (let i = from; i < to; i += 2) corners.push(junctions[i], junctions[i + 1]);
    outline(verge, corners);
    const [radius, x, y] = [junctions[at + 1], junctions[at + 3], junctions[at + 4]];
    if (radius > 0) {
      const circle: number[] = [];
      for (let i = 0; i < 24; i++) circle.push(x + radius * Math.cos(i * Math.PI / 12), y + radius * Math.sin(i * Math.PI / 12));
      outline(verge, circle);
    }
  });
  return verge;
}

/** Out from each side of a closed outline, rounded at its outside corners.
 *  A line of two points, as at a dead end, gets both sides. */
function outline(verge: Verge, corners: number[]) {
  const count = corners.length / 2;
  if (count < 2) return;
  let area = 0;
  for (let i = 0; i < count; i++) {
    const j = (i + 1) % count;
    area += corners[2 * i] * corners[2 * j + 1] - corners[2 * j] * corners[2 * i + 1];
  }
  const turn = area < 0 ? -1 : 1;
  const normals: [number, number][] = [];
  for (let i = 0; i < count; i++) {
    const j = (i + 1) % count;
    const dx = corners[2 * j] - corners[2 * i], dy = corners[2 * j + 1] - corners[2 * i + 1];
    const length = Math.hypot(dx, dy) || 1;
    normals.push([turn * dy / length, -turn * dx / length]);
  }
  for (let i = 0; i < count; i++) {
    const j = (i + 1) % count;
    const [nx, ny] = normals[i];
    const a = { x: corners[2 * i], y: corners[2 * i + 1], nx, ny, keep: true };
    const b = { x: corners[2 * j], y: corners[2 * j + 1], nx, ny, keep: true };
    verge.band([a, b]);
    // Round the corner at the end of this side when it turns outwards.
    const [mx, my] = normals[j];
    let sweep = Math.atan2(nx * my - ny * mx, nx * mx + ny * my);
    if (Math.abs(Math.abs(sweep) - Math.PI) < 1e-6) sweep = Math.PI;
    if (sweep * turn > 1e-6 || count === 2) verge.fan(b.x, b.y, Math.atan2(ny, nx), count === 2 ? turn * Math.PI : sweep);
  }
}

/** A thin worn strip at the foot of each sidewalk, beyond its slabs. */
export function walkVerges(sidewalks: Float32Array, pavement: number) {
  const verge = new Verge(WALK_SHOULDER, 1);
  eachLine(sidewalks, 0, (from, to) => {
    const path = sections(sidewalks.subarray(from, to));
    if (path.length < 2) return;
    verge.band(path.map(p => ({
      x: p.x + pavement * p.nx, y: p.y + pavement * p.ny, nx: p.nx, ny: p.ny, keep: true,
    })));
  });
  return verge;
}

/** Where a bridge crosses water, from the bridges and their widths. */
function dryGround(bridges: Float32Array): Dry {
  const spans = new Grid<{ points: Float32Array; reach: number }>(GRID);
  eachLine(bridges, 2, (from, to, at) => {
    const points = bridges.subarray(from, to);
    // Wide enough for a lane that eases out beside the bridge.
    const reach = bridges[at + 1] / 2 + 2;
    spans.add({ points, reach }, points, reach);
  });
  return (x, y) => !spans.at(x, y).some(s => nearLine(s.points, x, y, s.reach));
}

function nearLine(points: ArrayLike<number>, x: number, y: number, reach: number) {
  for (let i = 2; i < points.length; i += 2) {
    const ax = points[i - 2], ay = points[i - 1], dx = points[i] - ax, dy = points[i + 1] - ay;
    const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)));
    if (Math.hypot(x - ax - t * dx, y - ay - t * dy) < reach) return true;
  }
  return false;
}

/** Side of the squares that things near a road are filed under, m. */
const GRID = 64;

interface Strip { path: Section[]; width: number; speed: number }

function readStrips(strips: Float32Array) {
  const all: Strip[] = [];
  eachLine(strips, 3, (from, to, at) => {
    const path = sections(strips.subarray(from, to));
    if (path.length > 1) all.push({ path, width: strips[at + 2], speed: Math.round(Math.min(strips[at + 1], strips[at + 3]) * 3.6) });
  });
  return all;
}

const RAIL = 0x9aa5b1;
const RAIL_POST = 0x5d6878;

/** Low guard rails beside motorways, a little out from the edge so that
 *  they never cover a lane in the tilted view. They break wherever another
 *  road joins or leaves. */
export function guardRails(strips: Float32Array, dry: Dry = () => true) {
  const faces = new Faces();
  const all = readStrips(strips);
  for (const strip of all) {
    if (strip.speed < 100 || strip.width < 6) continue;
    for (const side of [-1, 1]) {
      const offset = side * (strip.width / 2 + POST_OFFSET);
      for (const run of railRuns(strip.path, offset, all)) {
        // Leave out the parts over water: a bridge has rails of its own.
        let piece: Section[] = [];
        const flush = () => { if (piece.length > 1) rail(faces, piece, offset, side); piece = []; };
        for (const p of run) {
          if (dry(p.x, p.y)) piece.push(p);
          else flush();
        }
        flush();
      }
    }
  }
  return faces;
}

function rail(faces: Faces, run: Section[], offset: number, side: number) {
  ledge(faces, run, offset, offset + side * 0.16, 0.32, 0.68, RAIL);
  const length = run[run.length - 1].distance - run[0].distance;
  const spacing = length / Math.max(1, Math.round(length / 6));
  along(run, 0, spacing - 1e-6, p => {
    const [x, y] = point(p, offset + side * 0.2);
    faces.block(ring(x, y, 0.11, 0, 4), 0.62, RAIL_POST);
  });
}

/** The island in the middle of a roundabout: where it is and how far its
 *  edge lies from the middle, m. */
interface Island { x: number; y: number; radius: number }

/** Finds roundabout islands in the road strips: pieces of road that all
 *  bend round the same middle at the same radius, and between them go
 *  most of the way round. A road that only curves never does. */
export function islands(strips: Float32Array): Island[] {
  const arcs: { x: number; y: number; r: number; turn: number; inner: number }[] = [];
  for (const { path, width } of readStrips(strips)) {
    if (path.length < 3) continue;
    const [a, b, c] = [path[0], path[path.length >> 1], path[path.length - 1]];
    const circle = through(a, b, c);
    if (!circle || circle.r < 6 || circle.r > 30) continue;
    if (path.some(p => Math.abs(Math.hypot(p.x - circle.x, p.y - circle.y) - circle.r) > 0.3)) continue;
    let turn = 0;
    for (let i = 1; i < path.length; i++) {
      const from = Math.atan2(path[i - 1].y - circle.y, path[i - 1].x - circle.x);
      const to = Math.atan2(path[i].y - circle.y, path[i].x - circle.x);
      turn += Math.abs(Math.atan2(Math.sin(to - from), Math.cos(to - from)));
    }
    arcs.push({ ...circle, turn, inner: circle.r - width / 2 });
  }
  const found: Island[] = [];
  const used = new Set<number>();
  arcs.forEach((arc, i) => {
    if (used.has(i)) return;
    const ring = arcs.map((other, j) => ({ other, j })).filter(({ other }) =>
      Math.hypot(other.x - arc.x, other.y - arc.y) < 1 && Math.abs(other.r - arc.r) < 0.6);
    // Entries take short gaps out of the ring.
    if (ring.reduce((sum, { other }) => sum + other.turn, 0) < Math.PI * 1.4) return;
    for (const { j } of ring) used.add(j);
    found.push({ x: arc.x, y: arc.y, radius: Math.min(...ring.map(({ other }) => other.inner)) });
  });
  return found;
}

/** The circle through three points, if they are not in a line. */
function through(a: Section, b: Section, c: Section) {
  const d = 2 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
  if (Math.abs(d) < 1e-6) return null;
  const [sa, sb, sc] = [a.x * a.x + a.y * a.y, b.x * b.x + b.y * b.y, c.x * c.x + c.y * c.y];
  const x = (sa * (b.y - c.y) + sb * (c.y - a.y) + sc * (a.y - b.y)) / d;
  const y = (sa * (c.x - b.x) + sb * (a.x - c.x) + sc * (b.x - a.x)) / d;
  return { x, y, r: Math.hypot(a.x - x, a.y - y) };
}

const ISLAND_KERB = 0xe6e0d0;

/** A low kerb round each island and low shrubs inside it, never tall
 *  enough to hide the lanes on the far side. */
export function islandFaces(found: Island[], faces = new Faces()) {
  for (const { x, y, radius } of found) {
    if (radius < 2) continue;
    const count = Math.max(16, Math.round(radius * 4));
    const line: number[] = [];
    for (let i = 0; i <= count; i++) {
      const angle = i / count * Math.PI * 2;
      line.push(x + radius * Math.cos(angle), y + radius * Math.sin(angle));
    }
    // Going round the right way, the inside lies to the left.
    ledge(faces, sections(line), 0, 0.45, 0, 0.18, ISLAND_KERB);
    // A loose ring of low shrubs, set a little in and out of line.
    const shrubs = Math.max(3, Math.round(radius * 0.7));
    for (let i = 0; i < shrubs; i++) {
      const seed = Math.round(x * 13 + y * 7) + i * 31;
      const angle = (i + 0.5 + 0.4 * (noise(seed) - 0.5)) / shrubs * Math.PI * 2;
      const at = radius * (0.5 + 0.2 * noise(seed + 1));
      const r = 0.7 + 0.35 * noise(seed + 2);
      const { crown, light } = SHRUBS[i & 1];
      shrub(faces, x + at * Math.cos(angle), y + at * Math.sin(angle), r, 0.55 + 0.25 * r, seed, crown, light);
    }
    if (radius > 5) shrub(faces, x, y, 1.1, 0.8, Math.round(x + y), SHRUBS[0].crown, SHRUBS[0].light);
  }
  return faces;
}

/** A post at the side of a road, and the way its lamp arm points. */
interface Spot { x: number; y: number; ax: number; ay: number }

/** Marker posts on both sides of country roads, at a regular spacing. */
export function markerSpots(strips: Float32Array, blocked: (x: number, y: number) => boolean) {
  const spots: Spot[] = [];
  const all = readStrips(strips);
  // Not on another road, such as a slip road that eases out beside this one.
  const roads = new Grid<{ strip: Strip; line: number[]; reach: number }>(GRID);
  for (const strip of all) {
    const line = strip.path.flatMap(p => [p.x, p.y]), reach = strip.width / 2 + 0.6;
    roads.add({ strip, line, reach }, line, reach);
  }
  const onRoad = (x: number, y: number, self: Strip) =>
    roads.at(x, y).some(other => other.strip !== self && nearLine(other.line, x, y, other.reach));
  for (const strip of all) {
    const { path, width, speed } = strip;
    if (speed < 70 || speed >= 100 || width < 6) continue;
    for (const side of [-1, 1]) {
      along(path, MARKER_SPACING / 2, MARKER_SPACING, p => {
        const [x, y] = point(p, side * (width / 2 + POST_OFFSET));
        if (!blocked(x, y) && !onRoad(x, y, strip)) spots.push({ x, y, ax: -side * p.nx, ay: -side * p.ny });
      });
    }
  }
  return spots;
}

/** Visit points every `every` metres along a path, starting at `start`,
 *  with the unit normal of the piece of path there. */
function along(path: Section[], start: number, every: number, visit: (p: Section) => void) {
  let i = 1;
  for (let d = path[0].distance + start; d <= path[path.length - 1].distance; d += every) {
    while (i < path.length - 1 && path[i].distance < d) i++;
    const a = path[i - 1], b = path[i];
    const t = (d - a.distance) / (b.distance - a.distance);
    const dx = b.x - a.x, dy = b.y - a.y, length = Math.hypot(dx, dy);
    visit({ x: a.x + dx * t, y: a.y + dy * t, z: 0, nx: -dy / length, ny: dx / length, distance: d });
  }
}

/** Distance from the kerb to the middle of a lamp post, m. */
const LAMP_SETBACK = 0.55;

/** A lamp, and the place of its sidewalk in the list of sidewalks. */
interface Lamp extends Spot { walk: number }

/** Lamps along each sidewalk, a spacing apart. Each sidewalk picks where
 *  its first lamp goes so that its lamps fall between those across the
 *  street, as far as `blocked` allows. */
export function lampSpots(sidewalks: Float32Array, pavement: number, blocked: (x: number, y: number) => boolean) {
  const layout = new LampLayout(sidewalks, pavement);
  layout.place(blocked, null);
  return layout.placed.flat();
}

/** The lamps of every sidewalk, worked out in the order of the sidewalks:
 *  each keeps clear of the lamps of the sidewalks before it. After a change
 *  only the sidewalks that it reaches are worked out again, and those whose
 *  neighbours' lamps moved, so that the lamps stand where a fresh layout
 *  would put them. */
class LampLayout {
  private paths: Section[][] = [];
  /** The ground that each sidewalk's lamps can stand on. */
  private boxes: Box[] = [];
  readonly placed: Lamp[][] = [];
  /** Every lamp placed, filed by where it stands. */
  private near = new Grid<Lamp>(LAMP_SPACING);
  private setback: number;

  constructor(sidewalks: Float32Array, pavement: number) {
    this.setback = Math.min(LAMP_SETBACK, pavement / 2);
    eachLine(sidewalks, 0, (from, to) => {
      const path = sections(sidewalks.subarray(from, to));
      if (path.length < 2) return;
      this.paths.push(path);
      this.boxes.push(boxOf(path.flatMap(p => [p.x, p.y]), this.setback));
      this.placed.push([]);
    });
  }

  /** Places the lamps again on the sidewalks that reach into one of the
   *  boxes in `redo`, or on every sidewalk. Returns the lamps that came or
   *  went. */
  place(blocked: (x: number, y: number) => boolean, redo: Box[] | null): Lamp[] {
    const moved: Lamp[] = [];
    const reach = [...redo ?? []];
    this.paths.forEach((path, walk) => {
      if (redo && !reach.some(box => overlaps(box, this.boxes[walk]))) return;
      const [before, after] = [this.placed[walk], this.lay(path, walk, blocked)];
      if (before.length === after.length && before.every((lamp, i) => lamp.x === after[i].x && lamp.y === after[i].y)) return;
      for (const lamp of before) this.near.remove(lamp, [lamp.x, lamp.y], LAMP_SPACING);
      for (const lamp of after) this.near.add(lamp, [lamp.x, lamp.y], LAMP_SPACING);
      // The sidewalks after this one keep clear of its lamps.
      for (const lamp of [...before, ...after]) reach.push(boxOf([lamp.x, lamp.y], LAMP_SPACING));
      moved.push(...before, ...after);
      this.placed[walk] = after;
    });
    return moved;
  }

  /** The lamps of one sidewalk, at the phase that fits the most of them
   *  and keeps them furthest from the lamps of the sidewalks before it. */
  private lay(path: Section[], walk: number, blocked: (x: number, y: number) => boolean) {
    /** Distance to the nearest lamp already placed, up to a spacing. */
    const gap = (x: number, y: number) => {
      let best = LAMP_SPACING;
      for (const s of this.near.at(x, y)) if (s.walk < walk) best = Math.min(best, Math.hypot(s.x - x, s.y - y));
      return best;
    };
    let best: Lamp[] = [], score = -1;
    for (let phase = 0; phase < LAMP_SPACING; phase += LAMP_SPACING / 8) {
      const trial: Lamp[] = [];
      let room = 0;
      along(path, phase, LAMP_SPACING, p => {
        const x = p.x + this.setback * p.nx, y = p.y + this.setback * p.ny;
        const space = gap(x, y);
        // Keep away from lamps across the street and at the ends of the
        // sidewalks next to this one.
        if (space < LAMP_SPACING * 0.4 || blocked(x, y)) return;
        trial.push({ x, y, ax: -p.nx, ay: -p.ny, walk });
        room += space;
      });
      const value = trial.length * LAMP_SPACING + room;
      if (value > score) { score = value; best = trial; }
    }
    return best;
  }
}

interface Blockers {
  junctions: Float32Array;
  /** x, y, facing, model, width and depth of each building. */
  buildings: Float32Array;
  shelters: { kerb: [number, number] | number[] }[];
  /** Raised strips: count, kind, width, speed, end speed, then x, y, level. */
  raised: Float32Array;
  pavement: number;
}

/** Places where a lamp must not stand: in or at the mouth of a junction,
 *  across a driveway, at a bus shelter or under a raised road. */
export function lampBlockers(blockers: Blockers) {
  const found = new LampBlockers(blockers);
  found.setBuildings(blockers.buildings);
  return found.blocked;
}

/** The drive of a building, where it crosses the sidewalk. */
interface Drive { blocks: (x: number, y: number) => boolean; at: [number, number]; reach: number }

/** The places where a lamp must not stand. The drives change as buildings
 *  come and go; the rest only with the roads and the bus stops. */
class LampBlockers {
  private fixed = new Grid<(x: number, y: number) => boolean>(GRID);
  private drives = new Grid<Drive>(GRID);
  /** The drive of each building, by a number made from the building. */
  private known = new Map<number, Drive[]>();
  private pavement: number;

  constructor({ junctions, shelters, raised, pavement }: Omit<Blockers, 'buildings'>) {
    this.pavement = pavement;
    const near = this.fixed;
    eachLine(junctions, 4, (from, to, at) => {
      const corners = Array.from(junctions.subarray(from, to));
      const [radius, cx, cy] = [junctions[at + 1], junctions[at + 3], junctions[at + 4]];
      const ring = [...corners, corners[0], corners[1]];
      near.add((x, y) => Math.hypot(x - cx, y - cy) < radius + 2.5 ||
        (corners.length >= 4 && (inside(corners, x, y) || nearLine(ring, x, y, 2.5))), [...corners, cx, cy], radius + 2.5);
    });
    for (const { kerb: [sx, sy] } of shelters) near.add((x, y) => Math.hypot(x - sx, y - sy) < 6, [sx, sy], 6);
    for (let at = 0; at < raised.length;) {
      const [count, kind, width] = [raised[at], raised[at + 1], raised[at + 2]];
      at += 5;
      const points: number[] = [];
      for (let i = 0; i < count; i++, at += 3) if (raised[at + 2] > 0) points.push(raised[at], raised[at + 1]);
      const reach = width / 2 + 1.5;
      if (!kind && points.length >= 4) near.add((x, y) => nearLine(points, x, y, reach), points, reach);
    }
  }

  /** Files the drive of each building, and returns the ground where drives
   *  came or went. */
  setBuildings(buildings: Float32Array): Box[] {
    const { pavement } = this;
    const changed: Box[] = [];
    const known = new Map<number, Drive[]>();
    for (let at = 0; at < buildings.length; at += 6) {
      const building = buildings.subarray(at, at + 6);
      const key = keyOf(building);
      let drive = this.known.get(key)?.pop();
      if (!drive) {
        const [bx, by, facing, , width, depth] = building;
        const [fx, fy] = [Math.cos(facing), Math.sin(facing)];
        // The drive runs from the front of the plot across the sidewalk.
        drive = {
          blocks: (x, y) => {
            const forward = (x - bx) * fx + (y - by) * fy, side = fy * (x - bx) - fx * (y - by);
            return forward > depth / 2 - 1 && forward < depth / 2 + pavement + 2 && Math.abs(side) < 4.2;
          },
          at: [bx, by], reach: Math.hypot(width, depth) / 2 + pavement + 3,
        };
        this.drives.add(drive, drive.at, drive.reach);
        changed.push(boxOf(drive.at, drive.reach));
      }
      known.set(key, [...known.get(key) ?? [], drive]);
    }
    for (const gone of this.known.values()) {
      for (const drive of gone) {
        this.drives.remove(drive, drive.at, drive.reach);
        changed.push(boxOf(drive.at, drive.reach));
      }
    }
    this.known = known;
    return changed;
  }

  blocked = (x: number, y: number) =>
    this.fixed.at(x, y).some(test => test(x, y)) || this.drives.at(x, y).some(drive => drive.blocks(x, y));
}

/** The lamps and marker posts of the roads as they are, kept up to date as
 *  buildings come and go. */
class Lights {
  private blockers: LampBlockers;
  private layout: LampLayout;
  /** Where marker posts may stand, before buildings take any. */
  private posts: Spot[];
  /** The same, filed by where they stand. */
  private near = new Grid<Spot>(GRID);
  /** The posts that no drive takes. */
  private shown = new Set<Spot>();
  markers: Spot[] = [];
  private laid = false;

  constructor(strips: Float32Array, sidewalks: Float32Array, dry: Dry, fixed: Omit<Blockers, 'buildings'>) {
    this.blockers = new LampBlockers(fixed);
    this.layout = new LampLayout(sidewalks, fixed.pavement);
    this.posts = markerSpots(strips, (x, y) => !dry(x, y) || this.blockers.blocked(x, y));
    for (const post of this.posts) this.near.add(post, [post.x, post.y], 0);
  }

  get lamps() { return this.layout.placed.flat(); }

  /** Takes the buildings as they are now. Returns the lamps and posts that
   *  came or went, or null the first time, when all of them did. */
  update(buildings: Float32Array): Spot[] | null {
    const changed = this.blockers.setBuildings(buildings);
    const { blocked } = this.blockers;
    const moved: Spot[] = [];
    const test = (post: Spot) => {
      const stands = !blocked(post.x, post.y);
      if (stands === this.shown.has(post)) return;
      if (stands) this.shown.add(post);
      else this.shown.delete(post);
      moved.push(post);
    };
    // Only the posts where a drive came or went can change.
    if (!this.laid) this.posts.forEach(test);
    else for (const box of changed) eachIn(this.near, box, post => { if (inBox(post, box)) test(post); });
    if (moved.length) this.markers = this.posts.filter(post => this.shown.has(post));
    moved.push(...this.layout.place(blocked, this.laid ? changed : null));
    if (this.laid) return moved;
    this.laid = true;
    return null;
  }
}

const inBox = ({ x, y }: Spot, box: Box) => x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;

/** Visits what `grid` files under the squares that a box covers. A thing
 *  filed under several squares is visited once for each. */
function eachIn<T>(grid: Grid<T>, box: Box, visit: (thing: T) => void) {
  for (let x = Math.floor(box.left / GRID) * GRID; x < box.right + GRID; x += GRID) {
    for (let y = Math.floor(box.top / GRID) * GRID; y < box.bottom + GRID; y += GRID) grid.at(x, y).forEach(visit);
  }
}

/** Side of the squares the lamps are drawn in, m. */
const LAMP_CHUNK = 256;
const chunkOf = ({ x, y }: Spot) => (Math.floor(x / LAMP_CHUNK) + 32768) * 65536 + Math.floor(y / LAMP_CHUNK) + 32768;
function chunkBox(key: number): Box {
  const [column, row] = [Math.floor(key / 65536) - 32768, key % 65536 - 32768];
  return { left: column * LAMP_CHUNK, top: row * LAMP_CHUNK, right: (column + 1) * LAMP_CHUNK, bottom: (row + 1) * LAMP_CHUNK };
}
/** Lets go of a mesh and what it holds on the graphics card. */
function drop(solids: Solids) {
  solids.replace(new Faces());
  solids.destroy();
}

/** How far beyond the ground under the screen a lamp can still show: its
 *  height rises up the screen in the tilted view, m. */
const LAMP_REACH = 16;

// A pale pole, and a low one: seen from a low camera, a tall dark pole
// reads as a bar painted across the road behind it.
const POLE = 0xc3c8d2;
const LANTERN = 0xfff0b3;
const MARKER = 0xf7f5ee;

/** Low-poly street lamps and marker posts. */
export function lampFaces(lamps: Spot[], markers: Spot[] = []) {
  const faces = new Faces();
  for (const { x, y, ax, ay } of lamps) {
    faces.block(ring(x, y, 0.28, 0, 4), 0.45, POLE);
    faces.block(ring(x, y, LAMP_WIDTH / 2, 0.45, 4), 3.8, POLE);
    // An arm out over the road with the lantern under its end.
    const [ex, ey] = [x + ax * 1.3, y + ay * 1.3];
    const [sx, sy] = [-ay * 0.08, ax * 0.08];
    faces.block([[x + sx, y + sy, 4], [ex + sx, ey + sy, 4], [ex - sx, ey - sy, 4], [x - sx, y - sy, 4]], 0.14, POLE);
    const [hx, hy] = [-ay * 0.24, ax * 0.24];
    const [lx, ly] = [ax * 0.36, ay * 0.36];
    faces.block([[ex - lx + hx, ey - ly + hy, 3.75], [ex + lx + hx, ey + ly + hy, 3.75],
      [ex + lx - hx, ey + ly - hy, 3.75], [ex - lx - hx, ey - ly - hy, 3.75]], 0.28, mix(POLE, INK, 0.2), LANTERN);
  }
  for (const { x, y } of markers) {
    faces.block(ring(x, y, 0.16, 0, 4), 0.85, MARKER);
    faces.block(ring(x, y, 0.16, 0.85, 4), 0.28, INK);
  }
  return faces;
}

// The shoulder is drawn on the ground with the map's own transform. Its
// outer edge is broken by noise fixed to the world, so that it stays put
// as the camera moves, and it is crisp: a soft fade would read as a glow.
// Where two shoulders overlap, the one nearer its own road shows.
const vertex = `
  in vec2 aPosition;
  in vec3 aEdge;
  uniform mat3 uProjectionMatrix;
  uniform mat3 uWorldTransformMatrix;
  uniform mat3 uTransformMatrix;
  out vec3 edge;
  out vec2 world;
  void main() {
    vec3 screen = uWorldTransformMatrix * uTransformMatrix * vec3(aPosition, 1.0);
    edge = aEdge;
    world = aPosition;
    gl_Position = vec4((uProjectionMatrix * screen).xy, 0.985 + 0.01 * min(aEdge.x / 4.0, 1.0), 1.0);
  }
`;
export const fragment = `
  precision highp float;
  in vec3 edge;
  in vec2 world;
  ${softNoiseShader}
  void main() {
    float out_ = edge.x, width = edge.y;
    bool walk = edge.z > 0.5;
    // Broad bays and small nicks along the edge.
    float ragged = 0.72 + 0.42 * soft(world * 0.32) + 0.16 * (mottling(world * 2.1) - 0.5);
    float limit = width * ragged;
    if (out_ > limit) discard;
    vec3 colour = ${glsl(ROADSIDE_GRASS)};
    if (!walk) {
      // Packed earth and gravel next to the road, then worn grass.
      float earth = width * (0.5 + 0.2 * soft(world * 0.7 + 9.0));
      colour = mix(${glsl(ROADSIDE_EARTH)}, colour, smoothstep(earth - 0.06, earth + 0.06, out_));
      colour *= 0.97 + 0.05 * hash(floor(world * 5.0));
    }
    float alpha = 0.9;
    // A thin dark line at the foot of a sidewalk, where it stands up.
    if (walk && out_ < 0.14) {
      colour = ${glsl(INK)};
      alpha = 0.38;
    }
    gl_FragColor = vec4(colour * alpha, alpha);
  }
`;

class VergeMesh extends Container {
  private shader = new Shader({ glProgram: GlProgram.from({ vertex, fragment }), resources: {} });

  private geometry?: Geometry;

  replace(verge: Verge) {
    for (const mesh of this.removeChildren()) mesh.destroy();
    this.geometry?.destroy(true);
    this.geometry = undefined;
    if (!verge.indices.length) return;
    const geometry = this.geometry = new Geometry({
      attributes: {
        aPosition: { buffer: new Float32Array(verge.positions), format: 'float32x2' },
        aEdge: { buffer: new Float32Array(verge.edges), format: 'float32x3' },
      },
      indexBuffer: new Uint32Array(verge.indices),
    });
    const state = new State();
    state.depthTest = true;
    this.addChild(new Mesh({ geometry, shader: this.shader, state, eventMode: 'none' }));
  }
}

/** The roadside for the WebGL map. `ground` goes under the road paint and
 *  `rails` and `lamps` with the other solids. */
export class Roadside {
  readonly ground = new Container();
  readonly rails = new Solids();
  /** The lamps and posts, in squares, so that a change redraws only the
   *  squares where they moved. */
  readonly lamps = new Container();
  private chunks = new Map<number, Solids>();
  /** The squares whose lamps moved since they were drawn. */
  private stale = new Set<number>();
  private roadVerge = this.ground.addChild(new VergeMesh());
  private walkVerge = this.ground.addChild(new VergeMesh());
  private roads = -1;
  private edits = -1;
  private buildings = -1;
  private shelters = '';
  /** The ground-level roads as of the last road change, which the lamps
   *  need again when only the buildings change. */
  private strips: Float32Array = new Float32Array();
  private junctions: Float32Array = new Float32Array();
  private sidewalks: Float32Array = new Float32Array();
  private dry: Dry = () => true;
  private lights?: Lights;

  /** On phones there are no lamps or marker posts. */
  constructor(private sim: Sim, private light: boolean) {
    this.ground.eventMode = this.rails.eventMode = this.lamps.eventMode = 'none';
  }

  /** Rebuild after an edit, and show what suits the view. Lamps and
   *  marker posts are only worked out when they can be seen, and only the
   *  squares of them on `screen` are drawn. */
  refresh(view: Projection, zoom: number, pavement: number, screen?: Rectangle) {
    const { sim } = this;
    if (this.roads !== sim.road_changes()) {
      this.roads = sim.road_changes();
      const strips = this.strips = sim.pavement(true);
      const junctions = this.junctions = sim.junctions_for_view(true);
      const dry = this.dry = dryGround(sim.bridges_for_view(true));
      this.sidewalks = sim.sidewalks();
      this.roadVerge.replace(verges(strips, junctions, dry));
      this.walkVerge.replace(walkVerges(this.sidewalks, pavement));
      this.rails.replace(islandFaces(islands(strips), guardRails(strips, dry)));
      this.lights = undefined;
    }
    this.walkVerge.visible = view.tilted && zoom >= 0.65;
    this.rails.visible = view.tilted && zoom >= 2.5;
    this.lamps.visible = !this.light && view.tilted && zoom * LAMP_WIDTH >= 2;
    if (!this.lamps.visible) return;
    // Bus stops only move with an edit.
    if (this.edits !== sim.edit_revision()) {
      this.edits = sim.edit_revision();
      const shelters = sim.bus_shelters();
      if (shelters !== this.shelters) this.lights = undefined;
      this.shelters = shelters;
    }
    if (!this.lights) {
      const { strips, junctions, sidewalks, dry } = this;
      this.lights = new Lights(strips, sidewalks, dry, {
        junctions, shelters: JSON.parse(this.shelters) as { kerb: [number, number] }[], raised: sim.raised_pavement(), pavement,
      });
      this.buildings = -1;
    }
    if (this.buildings !== sim.building_changes()) {
      this.buildings = sim.building_changes();
      const moved = this.lights.update(sim.buildings());
      if (!moved) {
        for (const solids of this.chunks.values()) drop(solids);
        this.chunks.clear();
      }
      for (const spot of moved ?? [...this.lights.lamps, ...this.lights.markers]) this.stale.add(chunkOf(spot));
    }
    this.show(screen);
  }

  /** Shows only the squares of lamps on `screen`, drawn up to date. Those
   *  off screen wait until they come on. */
  private show(screen?: Rectangle) {
    let ground: Box | undefined;
    if (screen) {
      const corners = [[screen.left, screen.top], [screen.right, screen.top], [screen.left, screen.bottom],
        [screen.right, screen.bottom]].flatMap(([x, y]) => { const p = this.lamps.toLocal(new Point(x, y)); return [p.x, p.y]; });
      ground = boxOf(corners, LAMP_REACH);
    }
    const due = [...this.stale].filter(key => !ground || overlaps(chunkBox(key), ground));
    if (due.length) this.draw(due);
    for (const [key, solids] of this.chunks) solids.visible = !ground || overlaps(chunkBox(key), ground);
  }

  /** Draws the lamps and posts again in the squares `keys`. */
  private draw(keys: number[]) {
    const { lights } = this;
    if (!lights) return;
    const wanted = new Set(keys);
    const [lamps, markers] = [new Map<number, Spot[]>(), new Map<number, Spot[]>()];
    for (const [spots, into] of [[lights.lamps, lamps], [lights.markers, markers]] as const) {
      for (const spot of spots) {
        const key = chunkOf(spot);
        if (wanted.has(key)) into.set(key, [...into.get(key) ?? [], spot]);
      }
    }
    for (const key of keys) {
      this.stale.delete(key);
      let solids = this.chunks.get(key);
      if (!lamps.has(key) && !markers.has(key)) {
        if (solids) drop(solids);
        this.chunks.delete(key);
        continue;
      }
      if (!solids) this.chunks.set(key, solids = this.lamps.addChild(new Solids()));
      solids.replace(lampFaces(lamps.get(key) ?? [], markers.get(key)));
    }
  }
}
