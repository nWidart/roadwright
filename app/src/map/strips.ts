// Distances and offsets in metres along a road or river.
import type { Faces, Vertex } from './solids';
import type { Points } from './draw';
import { INK, mix } from '../theme';

export interface Section {
  x: number; y: number; z: number;
  nx: number; ny: number;
  distance: number;
}

// Meet on the bisector. Limit the join at a very sharp corner.
export function bisect(a: Section, nx: number, ny: number) {
  const scale = 1 / Math.max(0.5, 1 + nx * a.nx + ny * a.ny);
  a.nx = (nx + a.nx) * scale;
  a.ny = (ny + a.ny) * scale;
}

export function sections(line: Points, heights?: Points, level = 0) {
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
      } else bisect(prev, nx, ny);
    }
    path.push({ x, y, z, nx, ny, distance });
  }
  return path;
}

export function point(p: Section, offset: number, up = 0): Vertex {
  return [p.x + offset * p.nx, p.y + offset * p.ny, Math.max(0, p.z + up)];
}

export function between(a: Section, b: Section, distance: number): Section {
  const t = (distance - a.distance) / (b.distance - a.distance);
  const lerp = (x: number, y: number) => x + (y - x) * t;
  return { x: lerp(a.x, b.x), y: lerp(a.y, b.y), z: lerp(a.z, b.z),
    nx: lerp(a.nx, b.nx), ny: lerp(a.ny, b.ny), distance };
}

/** A continuous ledge with vertical sides and a cap only at each end. */
export function ledge(faces: Faces, path: Section[], inner: number, outer: number,
  bottom: number, top: number, colour: number, finish: 'plain' | 'slabs' | 'road' = 'plain', end = colour) {
  const wall = mix(colour, INK, 0.42);
  // Light the long sides from the north west, like the walls of buildings,
  // so that a kerb or a deck shows a bright face and a shaded one.
  const lit = (nx: number, ny: number) => mix(colour, INK, 0.38 + 0.14 * (nx + ny));
  const out = Math.sign(outer - inner);
  for (let i = 1; i < path.length; i++) {
    const a = path[i - 1], b = path[i];
    const corners = (p: Section) => [point(p, inner, bottom), point(p, inner, top),
      point(p, outer, top), point(p, outer, bottom)];
    const l = corners(a), r = corners(b);
    if (i === 1) faces.face(wall, l);
    if (i === path.length - 1) faces.face(wall, r);
    const length = b.distance - a.distance || 1;
    const nx = -(b.y - a.y) / length * out, ny = (b.x - a.x) / length * out;
    faces.face(lit(-nx, -ny), [l[0], r[0], r[1], l[1]]);
    faces.face(lit(nx, ny), [l[3], r[3], r[2], l[2]]);
    const joints = Math.max(1, Math.round((b.distance - a.distance) / 2.4));
    const topFace = [l[1], r[1], r[2], l[2]];
    if (finish === 'road') {
      // Sweeps are sampled at most a metre apart. Keep the same faces,
      // material coordinates and rail clearance through a colour change.
      const surface = colour === end ? colour : mix(colour, end, (a.distance + b.distance) / (2 * path.at(-1)!.distance));
      faces.face(surface, topFace, b.distance, outer - inner, -2 - (outer - inner), a.distance);
    } else faces.face(colour, topFace, joints, 1, finish === 'slabs' ? -1 : 0);
  }
}
