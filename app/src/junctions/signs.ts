import type { Graphics } from 'pixi.js';
import { ring } from '../map/architecture';
import type { Projection } from '../map/projection';
import { Faces, type Vertex } from '../map/solids';
import { BUS_SIGN, INK, LAMPS } from '../theme';

export const STOP_RED = 0xd83a3a;
export const PRIORITY_YELLOW = 0xf2b705;
export const LAMP_KINDS = [LAMPS.red, LAMPS.amber, LAMPS.green, LAMPS.green];
export const PERMITTED = 3, YIELD = 4, STOP = 5, PRIORITY = 6, BUS = 7;
const METAL = 0xa2acb8;
const WHITE = 0xfffef7;

/** Sizes on the map, m, and the least they are drawn on screen, px. */
const LAMP = 1;
const LAMP_PX = 2.5;
const SIGN = 1.5;
const SIGN_PX = 4;

export function mount(kind: number, x: number, y: number, facing: number, z: number) {
  // Hang signals just before the stop line. On bridges the pole stands
  // on the narrow parapet rather than a full sidewalk.
  const along = kind < YIELD ? -0.85 : 0;
  const across = kind >= YIELD && z > 0 ? -1 : 0;
  return { x: x + along * Math.cos(facing) - across * Math.sin(facing),
    y: y + along * Math.sin(facing) + across * Math.cos(facing), z,
    top: z + (kind < YIELD ? 5.8 : 3.1) };
}

export function signposts(controls: Float32Array, level: number, lane: number) {
  const faces = new Faces();
  for (let i = 0; i < controls.length; i += 6) {
    const [kind, u, v, angle, h, index] = controls.subarray(i, i + 6);
    const { x, y, z, top } = mount(kind, u, v, angle, h * level);
    const signal = kind < YIELD;
    const across = signal ? lane / 2 + (z ? 0.6 : 1) : 0;
    const c = Math.cos(angle), s = Math.sin(angle);
    // Each lane adds a section of the same overhead arm. Only the
    // kerb lane has an upright.
    if (!index) {
      const px = x - s * across, py = y + c * across;
      faces.block(ring(px, py, signal ? 0.26 : 0.2, z), 0.46, 0x747e8a);
      faces.block(ring(px, py, signal ? 0.125 : 0.09, z), top - z, METAL);
    }
    if (signal) {
      const p = (a: number, b: number): Vertex => [x - s * a + c * b, y + c * a + s * b, top - 0.12];
      const end = index ? lane : across;
      faces.block([p(-0.15, -0.1), p(end, -0.1), p(end, 0.1), p(-0.15, 0.1)], 0.2, METAL);
    }
  }
  return faces;
}

// The face turns towards the player on its post. Undo the map's tilt
// for its outline so it stays readable even when viewed edge-on.
export function signFace(layer: Graphics, kind: number, at: ReturnType<typeof mount>,
  view: Projection, pixel: number, alpha = 1) {
  const signal = kind < YIELD;
  const r = signal ? Math.max(0.55, 3.2 * pixel) : Math.max(1, 6.5 * pixel);
  const point = (u: number, v: number) => {
    const [dx, dy] = view.ground(u * r, v * r - at.top * view.rise);
    return [at.x + dx, at.y + dy];
  };
  const poly = (path: number[][], colour: number, scale = 1, drop = 0) => {
    layer.poly(path.flatMap(([u, v]) => point(u * scale, v * scale + drop))).fill({ color: colour, alpha });
  };
  const round = (count: number, angle: number) => Array.from({ length: count }, (_, i) => {
    const a = angle + i * Math.PI * 2 / count;
    return [Math.cos(a), Math.sin(a)];
  });
  if (signal) {
    const detailed = r > 6 * pixel;
    const height = detailed ? 2.45 : 1;
    const box = [[-0.8, -height], [0.8, -height], [1, 0.2-height], [1, height-0.2],
      [0.8, height], [-0.8, height], [-1, height-0.2], [-1, 0.2-height]];
    poly(box, 0x12182c, 1.13, 0.1);
    poly(box, INK);
    const lens = round(14, 0);
    if (detailed) for (const y of [-1.52, 0, 1.52]) poly(lens, 0x141c2c, 0.72, y);
    const y = detailed ? (Math.min(kind, 2) - 1) * 1.52 : 0;
    poly(lens, LAMP_KINDS[kind], detailed ? 0.68 : 0.83, y);
    if (kind === PERMITTED) poly(lens, WHITE, 0.32, y);
    return;
  }
  if (kind === BUS) {
    // F17. Keep the dashed lane diagram visible at map scale and
    // stack BUS on the right when the sign is large enough to read.
    const plate = [[-1.23,-0.98], [1.23,-0.98], [1.23,0.98], [-1.23,0.98]];
    poly(plate, INK, 1.08, 0.05);
    poly(plate, WHITE);
    poly(plate, BUS_SIGN, 0.91);
    const stroke = (path: number[]) => {
      for (let i = 0; i < path.length; i += 2) {
        const [x,y] = point(path[i], path[i+1]);
        if (i) layer.lineTo(x,y);
        else layer.moveTo(x,y);
      }
    };
    for (const x of [-0.55, 0.11]) {
      for (const y of [-0.82, -0.15, 0.52]) stroke([x,y,x,y+0.3]);
    }
    layer.stroke({ color: WHITE, alpha, width: 0.13 * r });
    stroke([0.49,-0.33, 0.49,-0.78, 0.83,-0.78, 0.83,-0.56, 0.49,-0.56,
      0.85,-0.56, 0.85,-0.33, 0.49,-0.33]);
    stroke([0.49,-0.21, 0.49,0.21, 0.85,0.21, 0.85,-0.21]);
    stroke([0.85,0.33, 0.49,0.33, 0.49,0.55, 0.85,0.55, 0.85,0.78, 0.49,0.78]);
    layer.stroke({ color: WHITE, alpha, width: 0.09 * r, join: 'round' });
    return;
  }
  const shape = kind === STOP ? round(8, Math.PI / 8) : kind === PRIORITY ? round(4, 0)
    : [[-1.08, -0.68], [1.08, -0.68], [0, 1.17]];
  poly(shape, INK, 1.09, 0.08);
  poly(shape, WHITE, 1.04);
  if (kind === PRIORITY) {
    poly(shape, INK, 0.85);
    poly(shape, PRIORITY_YELLOW, 0.77);
  } else if (kind === YIELD) {
    poly(shape, STOP_RED);
    poly(shape, WHITE, 0.55);
  } else {
    poly(shape, STOP_RED, 0.94);
    if (r < 13 * pixel) return;
    // Small block letters without a text object per stop sign.
    const letters = [
      [3,0, 0,0, 0,2, 3,2, 3,4, 0,4], [4,0, 7,0], [5.5,0, 5.5,4],
      [8,0, 11,0, 11,4, 8,4, 8,0], [12,4, 12,0, 15,0, 15,2, 12,2],
    ];
    for (const path of letters) for (let i = 0; i < path.length; i += 2) {
      const [x,y] = point((path[i] - 7.5) * 0.087, (path[i+1] - 2) * 0.1);
      if (i) layer.lineTo(x,y);
      else layer.moveTo(x,y);
    }
    layer.stroke({ color: WHITE, alpha, width: 0.085 * r, join: 'round', cap: 'round' });
  }
}

/** One light or sign, as `junction_controls` lays it out. */
export function drawControl(layer: Graphics, kind: number, x: number, y: number, facing: number, pixel: number, alpha = 1) {
  const outline = { width: Math.max(0.15, 1.2 * pixel), color: INK, alpha };
  if (kind < YIELD) {
    // A lamp just short of the stop line.
    const size = Math.max(LAMP, LAMP_PX * pixel);
    const [lampX, lampY] = [x - Math.cos(facing) * size * 1.6, y - Math.sin(facing) * size * 1.6];
    layer.circle(lampX, lampY, size).fill({ color: LAMP_KINDS[kind], alpha }).stroke(outline);
    if (kind === PERMITTED) layer.circle(lampX, lampY, size * 0.4).fill({ color: 0xffffff, alpha });
    return;
  }
  const size = Math.max(SIGN, SIGN_PX * pixel);
  if (kind === PRIORITY) {
    // A yellow diamond with a white rim, a corner the way traffic goes.
    const corners = (radius: number) =>
      [0, 1, 2, 3].flatMap((at) => [x + radius * Math.cos(facing + (at * Math.PI) / 2), y + radius * Math.sin(facing + (at * Math.PI) / 2)]);
    layer.poly(corners(size)).fill({ color: 0xffffff, alpha }).stroke(outline);
    layer.poly(corners(size * 0.62)).fill({ color: PRIORITY_YELLOW, alpha });
    return;
  }
  if (kind === STOP) {
    const corners = Array.from({ length: 8 }, (_, at) => {
      const angle = facing + Math.PI / 8 + (at * Math.PI) / 4;
      return [x + size * Math.cos(angle), y + size * Math.sin(angle)];
    }).flat();
    layer.poly(corners).fill({ color: STOP_RED, alpha }).stroke(outline);
  } else {
    // A triangle with its point the way traffic goes.
    const corners = [0, (2 * Math.PI) / 3, (4 * Math.PI) / 3].flatMap((turn) => [
      x + size * Math.cos(facing + turn),
      y + size * Math.sin(facing + turn),
    ]);
    layer.poly(corners).fill({ color: 0xffffff, alpha }).stroke({ ...outline, color: STOP_RED, width: outline.width * 2 });
  }
}
