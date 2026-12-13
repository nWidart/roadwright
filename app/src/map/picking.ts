import type { Projection } from './projection';

/** Trace a ray from a point on the ground towards the camera. The highest
 *  triangle under the pointer is the one the depth buffer shows. */
export function hitHeight(vertices: ArrayLike<number>, indices: ArrayLike<number>, from: number, to: number,
  x: number, y: number, view: Projection) {
  const dx = view.sin * view.rise / view.squash, dy = view.cos * view.rise / view.squash;
  const u = (at: number) => vertices[at] - vertices[at + 2] * dx - x;
  const v = (at: number) => vertices[at + 1] - vertices[at + 2] * dy - y;
  let height = 0;
  for (let i = from; i < to; i += 3) {
    const a = indices[i] * 3, b = indices[i + 1] * 3, c = indices[i + 2] * 3;
    const ax = u(a), ay = v(a), bx = u(b), by = v(b), cx = u(c), cy = v(c);
    const wa = bx * cy - by * cx, wb = cx * ay - cy * ax, wc = ax * by - ay * bx;
    if (Math.min(wa, wb, wc) < 0 && Math.max(wa, wb, wc) > 0) continue;
    const total = wa + wb + wc;
    if (total) height = Math.max(height,
      (wa * vertices[a + 2] + wb * vertices[b + 2] + wc * vertices[c + 2]) / total);
  }
  return height;
}
