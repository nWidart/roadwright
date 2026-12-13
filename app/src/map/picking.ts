import type { Projection } from './projection';

/** Trace a ray from a point on the ground towards the camera. The highest
 *  triangle under the pointer is the one the depth buffer shows. */
export function hitHeight(vertices: ArrayLike<number>, indices: ArrayLike<number>, from: number, to: number,
  x: number, y: number, view: Projection, grade = 0) {
  const dx = view.sin * view.rise / view.squash, dy = view.cos * view.rise / view.squash;
  const z = (at: number) => vertices[at + 2] + grade * vertices[at];
  const u = (at: number) => vertices[at] - z(at) * dx - x;
  const v = (at: number) => vertices[at + 1] - z(at) * dy - y;
  let height = 0;
  for (let i = from; i < to; i += 3) {
    const a = indices[i] * 3, b = indices[i + 1] * 3, c = indices[i + 2] * 3;
    const ax = u(a), ay = v(a), bx = u(b), by = v(b), cx = u(c), cy = v(c);
    const wa = bx * cy - by * cx, wb = cx * ay - cy * ax, wc = ax * by - ay * bx;
    if (Math.min(wa, wb, wc) < 0 && Math.max(wa, wb, wc) > 0) continue;
    const total = wa + wb + wc;
    if (total) height = Math.max(height,
      (wa * z(a) + wb * z(b) + wc * z(c)) / total);
  }
  return height;
}

/** The points of the convex hull round `points`, in order. */
export function hull(points: [number, number][]): [number, number][] {
  const sorted = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const cross = (o: number[], a: number[], b: number[]) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = (from: [number, number][]) => {
    const kept: [number, number][] = [];
    for (const point of from) {
      while (kept.length >= 2 && cross(kept[kept.length - 2], kept[kept.length - 1], point) <= 0) kept.pop();
      kept.push(point);
    }
    kept.pop();
    return kept;
  };
  return [...half(sorted), ...half([...sorted].reverse())];
}
