// Road geometry is rebuilt from the same strips as the map after an edit.
// A section is a point on the centre line and its sideways step per metre.
import { Faces, type Vertex } from './solids';
import { ring } from './architecture';
import { BUS_DASH, DASH, LANE_DASH, eachLine, type Points } from './draw';
import { BRIDGE, INK, PILLAR, mix, roadColour, roadInk } from '../theme';
import { between, bisect, ledge, point, sections, type Section } from './strips';
import { bridgeSide, RAIL_OFFSET } from './bridges';

/** Material coordinates are distances in metres. Only the aggregate
 *  continues through the junction, where lanes cross each other. */
export function asphalt(strips: Float32Array, junctions: Float32Array) {
  const faces = new Faces();
  eachLine(strips, 3, (from, to, at) => {
    const path = sections(strips.subarray(from, to));
    const width = strips[at + 2], edge = width / 2;
    // The ground already has its base colour. Use the red channel to
    // distinguish streets with drains from faster roads and narrow ramps.
    const speed = Math.round(strips[at + 1] * 3.6);
    const fixtures = speed === 30 || (speed === 50 && width >= 10) ? 0xff0000 : 0;
    for (let i = 1; i < path.length; i++) {
      const a = path[i - 1], b = path[i];
      faces.face(fixtures, [point(a, -edge), point(b, -edge), point(b, edge), point(a, edge)],
        b.distance, width, -2 - width, a.distance);
    }
  });
  eachLine(junctions, 4, (from, to) => {
    const corners: Vertex[] = [];
    for (let i = from; i < to; i += 2) corners.push([junctions[i], junctions[i + 1], 0]);
    if (corners.length >= 3) faces.face(0, corners, 0, 0, -2);
  });
  return faces;
}

/** Height of a sidewalk above the road, m. */
const SIDEWALK_HEIGHT = 0.26;
/** Width of the kerb stone along the road side of a sidewalk, m. */
const KERB_STONE = 0.24;

export function streets(sidewalks: Float32Array, bridges: Float32Array, pavement: number,
  overhead?: { roads: Float32Array; levels: Points }) {
  const faces = new Faces();
  // Neighbouring strips share their outside corner as well as the kerb.
  const ends = new Map<string, Section>();
  const paths: Section[][] = [];
  eachLine(sidewalks, 0, (from, to) => {
    const path = sections(sidewalks.subarray(from, to));
    if (path.length < 2) return;
    paths.push(path);
    for (const p of [path[0], path[path.length - 1]]) {
      const key = Math.round(p.x * 10) + ',' + Math.round(p.y * 10);
      const other = ends.get(key);
      if (!other) ends.set(key, p);
      else {
        bisect(other, p.nx, p.ny);
        p.nx = other.nx;
        p.ny = other.ny;
        ends.delete(key);
      }
    }
  });
  for (const path of paths) {
    ledge(faces, path, 0, pavement, 0, SIDEWALK_HEIGHT, 0xdcd6c7, 'slabs');
    // A kerb stone a little proud of the slabs, so that the edge of the
    // street reads as a step in the tilted view.
    ledge(faces, path, 0, KERB_STONE, 0, SIDEWALK_HEIGHT + 0.05, 0xf3efe4);
  }
  const crossings: Span[] = [];
  eachLine(bridges, 2, (from, to, at) => {
    const path = sections(bridges.subarray(from, to));
    if (path.length > 1) crossings.push({ path, width: bridges[at + 1], speed: bridges[at + 2] });
  });
  // Project raised roads onto the water to keep tall spans out of their way.
  const obstacles = [...crossings];
  if (crossings.length && overhead) {
    const { roads, levels } = overhead;
    let road = 0;
    eachLine(roads, 2, (from, to, at) => {
      if (levels[road++] > 0) {
        obstacles.push({ path: sections(roads.subarray(from, to)), width: roads[at + 2] + 2, speed: roads[at + 1] });
      }
    });
  }
  for (const { path, width, speed } of crossings) {
    for (const sign of [-1, 1]) {
      for (const run of railRuns(path, sign * (width / 2 + RAIL_OFFSET), obstacles)) {
        bridgeSide(faces, run, sign, width, Math.round(speed * 3.6));
      }
    }
  }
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

interface Span { path: Section[]; width: number; speed: number }

/** Break the guardrail where a slip road joins at the same height.
 *  Test the shoulder as well as the centre of the barrier. */
export function railRuns(path: Section[], offset: number, spans: Span[]) {
  // Only test nearby spans along each rail. A long elevated motorway
  // otherwise checks the entire raised network every fraction of a metre.
  const pad = Math.abs(offset) * 2;
  let left = Infinity, right = -Infinity, top = Infinity, bottom = -Infinity;
  for (const p of path) {
    left = Math.min(left, p.x - pad);
    right = Math.max(right, p.x + pad);
    top = Math.min(top, p.y - pad);
    bottom = Math.max(bottom, p.y + pad);
  }
  const others = spans.filter(s => s.path !== path && s.path.some((b, i) => {
    if (!i) return false;
    const a = s.path[i - 1], reach = s.width / 2 + 0.56;
    return Math.max(a.x, b.x) >= left - reach && Math.min(a.x, b.x) <= right + reach &&
      Math.max(a.y, b.y) >= top - reach && Math.min(a.y, b.y) <= bottom + reach;
  }));
  if (!others.length) return [path];
  const blocked = (section: Section) => {
    const [x, y, z] = point(section, offset);
    for (const other of others) {
      const gap = other.width / 2 + 0.56;
      for (let i = 1; i < other.path.length; i++) {
        const a = other.path[i - 1], b = other.path[i];
        if (x < Math.min(a.x, b.x) - gap || x > Math.max(a.x, b.x) + gap ||
            y < Math.min(a.y, b.y) - gap || y > Math.max(a.y, b.y) + gap) continue;
        const dx = b.x - a.x, dy = b.y - a.y;
        const t = Math.max(0, Math.min(1, ((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy)));
        if (Math.abs(z - a.z - (b.z - a.z) * t) > 2) continue;
        if (Math.hypot(x - a.x - dx * t, y - a.y - dy * t) < gap) return true;
      }
    }
    return false;
  };
  const runs: Section[][] = [];
  let run: Section[] = [];
  for (let i = 1; i < path.length; i++) {
    const a = path[i - 1], b = path[i];
    let last = a;
    for (let d = a.distance; d < b.distance; d += 0.65) {
      const next = d + 0.65 >= b.distance ? b : between(a, b, d + 0.65);
      if (blocked(between(a, b, (last.distance + next.distance) / 2))) {
        if (run.length) runs.push(run);
        run = [];
      } else {
        if (!run.length) run.push(last);
        if (last !== a && run.length > 1) run.pop();
        run.push(next);
      }
      last = next;
    }
  }
  if (run.length) runs.push(run);
  return runs;
}

function deck(faces: Faces, path: Section[], width: number, colour: number, clear?: Clearance, spans: Span[] = [], end = colour) {
  const edge = width / 2;
  ledge(faces, path, -edge, edge, -0.85, 0, colour, 'road', end);
  if (width < 6) return; // A taper is part of another road.
  for (const sign of [-1, 1]) {
    for (const run of railRuns(path, sign * (edge + 0.67), spans)) {
      ledge(faces, run, sign * edge, sign * (edge + 0.86), -0.85, 0.16, BRIDGE);
      ledge(faces, run, sign * (edge + 0.48), sign * (edge + 0.86), 0.16, 0.74, 0x98a3ad);
    }
  }
  // Opposite piers on each span, set back from the ends.
  for (let i = 1, next = 13; i < path.length; i++) {
    const a = path[i - 1], b = path[i];
    for (; next <= b.distance; next += 26) {
      const p = between(a, b, next);
      if (p.z < 1.45) continue;
      // Taller piers are thicker, so a road two levels up does not stand on sticks.
      const radius = 0.55 + 0.025 * p.z;
      for (const sign of [-1, 1]) {
        const [x, y] = point(p, sign * (edge - 0.3));
        if (clear && !clear(x, y, p.z)) continue;
        const foot = ring(x, y, radius, 0);
        faces.block(foot, p.z - 0.78, PILLAR);
        faces.contact(foot, 1.2);
        faces.block(ring(x, y, radius + 0.3, p.z - 1.23), 0.46, BRIDGE);
      }
    }
  }
}

function stripe(faces: Faces, path: Section[], kind: number, speed: number, lane: number) {
  const dash = kind === 0 ? DASH : kind === 2 ? LANE_DASH : kind === 7 ? BUS_DASH : null;
  const half = kind === 7 ? 0.24 : kind === 8 ? 0.17 : kind === 5 ? lane / 2 : kind === 0 || kind === 1 ? 0.215 : 0.16;
  const ink = kind === 7 || kind === 8 ? mix(roadColour(speed), INK, kind === 7 ? 0.61 : 0.76)
    : kind === 5 ? mix(roadColour(speed), INK, 0.24) : roadInk(speed);
  const paint = (a: Section, b: Section) => {
    const h = kind === 5 ? 0.014 : 0.032;
    faces.face(ink, [point(a, half, h), point(a, -half, h), point(b, -half, h), point(b, half, h)],
      0, 0, kind === 5 ? -2 : 0);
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
  const spans: (Span & { end: number })[] = [];
  for (let at = 0; at < roads.length;) {
    const [count, kind, width, speed, end] = roads.subarray(at, at + 5);
    at += 5;
    const xy: number[] = [], heights: number[] = [];
    for (let i = 0; i < count; i++, at += 3) {
      xy.push(roads[at], roads[at + 1]);
      heights.push(roads[at + 2]);
    }
    const path = sections(xy, heights, level);
    if (kind) stripe(faces, path, kind - 1, speed, lane);
    else spans.push({ path, width, speed, end });
  }
  // At equal depth the first face wins. Keep full decks over tapers.
  spans.sort((a, b) => b.width - a.width || Math.min(b.speed, b.end) - Math.min(a.speed, a.end));
  for (const { path, width, speed, end } of spans) {
    deck(faces, path, width, roadColour(speed), clear, spans, roadColour(end));
  }
  for (let at = 0; at < junctions.length;) {
    const [count, h, radius, speed, x, y] = junctions.subarray(at, at + 6);
    at += 6;
    const base = h * level - 0.85;
    const colour = roadColour(speed);
    const corners: Vertex[] = [];
    for (let i = 0; i < count; i++, at += 2) corners.push([junctions[at], junctions[at + 1], base]);
    if (count >= 3) faces.block(corners, 0.85, BRIDGE, colour);
    if (radius && count >= 3) faces.block(ring(x, y, radius, base, 20), 0.85, BRIDGE, colour);
  }
  return faces;
}

export function plannedRoad(faces: Faces, line: Points, heights: Points, level: number,
  width: number, sidewalk: boolean, pavement: number, colour: number) {
  const path = sections(line, heights, level);
  if (path.some(p => p.z > 0)) deck(faces, path, width, colour);
  else {
    ledge(faces, path, -width / 2, width / 2, 0, 0.06, colour, 'road');
    if (sidewalk) for (const sign of [-1, 1]) {
      const edge = sign * width / 2;
      ledge(faces, path, edge, edge + sign * pavement, 0, 0.22, 0xdcd6c7, 'slabs');
    }
  }
}
