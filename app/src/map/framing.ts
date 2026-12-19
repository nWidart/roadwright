import type { Bounds } from './camera';

/** Leave 100 m around streets and at least 20 m around outlying lots. */
export const MARGIN = 100;
export function townFrame(roads: Bounds, lots: Bounds[]) {
  const frame = { ...roads };
  const inset = roads.left > roads.right ? 0 : MARGIN - 20;
  for (const lot of lots) {
    frame.left = Math.min(frame.left, lot.left + inset);
    frame.top = Math.min(frame.top, lot.top + inset);
    frame.right = Math.max(frame.right, lot.right - inset);
    frame.bottom = Math.max(frame.bottom, lot.bottom - inset);
  }
  return frame;
}

/** Shortest pan that clears the panel without pushing the ring off the map. */
export function reveal(x: number, y: number, panel: Bounds, width: number, top: number, bottom: number): [number, number] {
  const gap = 24;
  const left = panel.left - gap, right = panel.right + gap;
  const above = panel.top - gap, below = panel.bottom + gap;
  if (x <= left || x >= right || y <= above || y >= below) return [0, 0];
  const moves: [number, number][] = [];
  if (left >= gap) moves.push([left - x, 0]);
  if (right <= width - gap) moves.push([right - x, 0]);
  if (above >= top + gap) moves.push([0, above - y]);
  if (below <= bottom - gap) moves.push([0, below - y]);
  return moves.sort((a, b) => Math.hypot(...a) - Math.hypot(...b))[0] ?? [0, 0];
}
