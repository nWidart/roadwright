// Road geometry is rebuilt from the same strips as the map after an edit.
// A section is a point on the centre line and its sideways step per metre.
import { Faces, type Vertex } from './solids';
import { ring } from './architecture';
import { DASH, KERB, LANE_DASH, eachLine, type Points } from './draw';
import { surfaceAt } from './decks';
import { BRIDGE, INK, PILLAR, mix, roadColour, roadInk } from '../theme';

interface Section {
  x: number; y: number; z: number;
  nx: number; ny: number;
  distance: number;
}

function sections(line: Points, heights?: Points, level = 0) {
  const path: Section[] = [];
  let nx = 0, ny = 0;
  for (let i = 0; i < line.length; i += 2) {
    const x = line[i], y = line[i + 1], z = (heights?.[i / 2] ?? 0) * level;
    const prev = path.at(-1);
    let distance = 0;
    if (prev) {
      const dx = x - prev.x, dy = y - prev.y;
      const length = Math.hypot(dx, dy);
      if (length < 0.001) continue;
      distance = prev.distance + length;
      nx = -dy / length;
      ny = dx / length;
      if (path.length === 1) {
        prev.nx = nx;
        prev.ny = ny;
      } else {
        // Meet on the bisector. Limit the join at a very sharp corner.
        const scale = 1 / Math.max(0.5, 1 + nx * prev.nx + ny * prev.ny);
        prev.nx = (nx + prev.nx) * scale;
        prev.ny = (ny + prev.ny) * scale;
      }
    }
    path.push({ x, y, z, nx, ny, distance });
  }
  return path;
}

function point(p: Section, offset: number, up = 0): Vertex {
  return [p.x + offset * p.nx, p.y + offset * p.ny, Math.max(0, p.z + up)];
}

function between(a: Section, b: Section, distance: number): Section {
  const t = (distance - a.distance) / (b.distance - a.distance);
  const lerp = (x: number, y: number) => x + (y - x) * t;
  return { x: lerp(a.x, b.x), y: lerp(a.y, b.y), z: lerp(a.z, b.z),
    nx: lerp(a.nx, b.nx), ny: lerp(a.ny, b.ny), distance };
}

/** A continuous ledge with vertical sides and a cap only at each end. */
function ledge(faces: Faces, path: Section[], inner: number, outer: number,
  bottom: number, top: number, colour: number, slabs = false) {
  const wall = mix(colour, INK, 0.42);
  for (let i = 1; i < path.length; i++) {
    const a = path[i - 1], b = path[i];
    const corners = (p: Section) => [point(p, inner, bottom), point(p, inner, top),
      point(p, outer, top), point(p, outer, bottom)];
    const l = corners(a), r = corners(b);
    if (i === 1) faces.face(wall, l);
    if (i === path.length - 1) faces.face(wall, r);
    faces.face(wall, [l[0], r[0], r[1], l[1]]);
    faces.face(wall, [l[3], r[3], r[2], l[2]]);
    const joints = Math.max(1, Math.round((b.distance - a.distance) / 2.4));
    faces.face(colour, [l[1], r[1], r[2], l[2]], joints, 1, slabs ? -1 : 0);
  }
}

function edges(faces: Faces, path: Section[], width: number, speed: number, pavement: number) {
  const half = width / 2;
  // Match the routes residents can walk. Faster roads have a low verge.
  const sidewalk = Math.round(speed * 3.6) <= 50;
  for (const sign of [-1, 1]) {
    const edge = sign * half;
    if (sidewalk) ledge(faces, path, edge, edge + sign * pavement, 0, 0.22, 0xdcd6c7, true);
    else ledge(faces, path, edge, edge + sign * KERB, 0, 0.12, 0x888d91);
  }
}

export function streets(surfaces: Float32Array, bridges: Float32Array, pavement: number) {
  const faces = new Faces();
  eachLine(surfaces, 2, (from, to, at) => {
    const width = surfaces[at + 2];
    // Narrow strips fill the gap where a lane tapers. They have no kerb.
    if (width >= 6) edges(faces, sections(surfaces.subarray(from, to)), width, surfaces[at + 1], pavement);
  });
  eachLine(bridges, 1, (from, to, at) => {
    const path = sections(bridges.subarray(from, to));
    const rail = bridges[at + 1] / 2 + 1.2;
    for (const sign of [-1, 1]) {
      ledge(faces, path, sign * rail, sign * (rail + 0.38), 0, 0.74, BRIDGE);
      ledge(faces, path, sign * rail, sign * (rail + 0.38), 0.74, 0.92, INK);
    }
  });
  return faces;
}

type Clearance = (x: number, y: number, height: number) => boolean;

/** Only needed while placing piers. A lower road and its sidewalks must
 *  fit between the supports, including where roads cross at an angle. */
export function pierClearance(roads: Float32Array, levels: Points, level: number): Clearance {
  const paths: { from: number; to: number; z: number; radius: number; l: number; r: number; t: number; b: number }[] = [];
  eachLine(roads, 2, (from, to, at) => {
    const radius = roads[at + 2] / 2 + 3.5;
    let l = Infinity, r = -Infinity, t = Infinity, b = -Infinity;
    for (let i = from; i < to; i += 2) {
      l = Math.min(l, roads[i] - radius);
      r = Math.max(r, roads[i] + radius);
      t = Math.min(t, roads[i + 1] - radius);
      b = Math.max(b, roads[i + 1] + radius);
    }
    paths.push({ from, to, z: levels[paths.length] * level, radius, l, r, t, b });
  });
  return (x, y, height) => {
    for (const p of paths) {
      if (p.z >= height || x < p.l || x > p.r || y < p.t || y > p.b) continue;
      for (let i = p.from; i + 3 < p.to; i += 2) {
        const u = x - roads[i], v = y - roads[i + 1];
        const dx = roads[i + 2] - roads[i], dy = roads[i + 3] - roads[i + 1];
        const t = Math.max(0, Math.min(1, (u * dx + v * dy) / (dx * dx + dy * dy || 1)));
        if (Math.hypot(u - t * dx, v - t * dy) < p.radius) return false;
      }
    }
    return true;
  };
}

function deck(faces: Faces, path: Section[], width: number, colour: number, clear?: Clearance) {
  const edge = width / 2;
  ledge(faces, path, -edge, edge, -0.85, 0, colour);
  for (const sign of [-1, 1]) {
    ledge(faces, path, sign * edge, sign * (edge + 0.86), -0.85, 0.16, BRIDGE);
    ledge(faces, path, sign * (edge + 0.48), sign * (edge + 0.86), 0.16, 0.74, 0x98a3ad);
  }
  // Opposite piers on each span, set back from the ends.
  for (let i = 1, next = 13; i < path.length; i++) {
    const a = path[i - 1], b = path[i];
    for (; next <= b.distance; next += 26) {
      const p = between(a, b, next);
      if (p.z < 1.45) continue;
      for (const sign of [-1, 1]) {
        const [x, y] = point(p, sign * (edge - 0.3));
        if (clear && !clear(x, y, p.z)) continue;
        faces.block(ring(x, y, 0.66, 0), p.z - 0.78, PILLAR);
        faces.block(ring(x, y, 0.96, p.z - 1.23), 0.46, BRIDGE);
      }
    }
  }
}

function stripe(faces: Faces, path: Section[], kind: number, speed: number, lane: number) {
  const dash = kind === 0 ? DASH : kind === 2 ? LANE_DASH : null;
  const half = kind === 5 ? lane / 2 : kind === 0 || kind === 1 ? 0.215 : 0.16;
  const ink = kind === 5 ? mix(roadColour(speed), INK, 0.24) : roadInk(speed);
  const paint = (a: Section, b: Section) => {
    const h = kind === 5 ? 0.014 : 0.032;
    faces.face(ink, [point(a, half, h), point(a, -half, h), point(b, -half, h), point(b, half, h)]);
  };
  for (let i = 1; i < path.length; i++) {
    const a = path[i - 1], b = path[i];
    if (!dash) { paint(a, b); continue; }
    const period = dash[0] + dash[1];
    for (let d = Math.floor(a.distance / period) * period + dash[1] / 2; d < b.distance; d += period) {
      const start = Math.max(d, a.distance), end = Math.min(d + dash[0], b.distance);
      if (start < end) paint(between(a, b, start), between(a, b, end));
    }
  }
}

/** Sloping deck, piers, markings and junctions in the simulation's metres. */
export function viaduct(roads: Float32Array, junctions: Float32Array, level: number, lane: number, clear?: Clearance) {
  const faces = new Faces();
  for (let at = 0; at < roads.length;) {
    const [count, kind, width, speed] = roads.subarray(at, at + 4);
    at += 4;
    const xy: number[] = [], heights: number[] = [];
    for (let i = 0; i < count; i++, at += 3) {
      xy.push(roads[at], roads[at + 1]);
      heights.push(roads[at + 2]);
    }
    const path = sections(xy, heights, level);
    if (kind) stripe(faces, path, kind - 1, speed, lane);
    else deck(faces, path, width, surfaceAt(roadColour(speed), (heights[0] + heights[count - 1]) / 2), clear);
  }
  for (let at = 0; at < junctions.length;) {
    const [count, h, radius, speed, x, y] = junctions.subarray(at, at + 6);
    at += 6;
    const base = h * level - 0.85;
    const colour = surfaceAt(roadColour(speed), h);
    const corners: Vertex[] = [];
    for (let i = 0; i < count; i++, at += 2) corners.push([junctions[at], junctions[at + 1], base]);
    if (count >= 3) faces.block(corners, 0.85, BRIDGE, colour);
    if (radius) faces.block(ring(x, y, radius, base, 20), 0.85, BRIDGE, colour);
  }
  return faces;
}

export function plannedRoad(faces: Faces, line: Points, heights: Points, level: number,
  width: number, speed: number, pavement: number, colour: number) {
  const path = sections(line, heights, level);
  if (path.some(p => p.z > 0)) deck(faces, path, width, colour);
  else {
    ledge(faces, path, -width / 2, width / 2, 0, 0.06, colour);
    edges(faces, path, width, speed, pavement);
  }
}
