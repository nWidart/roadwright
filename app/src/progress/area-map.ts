import type { Settlement } from './region';
import type { TownMap } from '../map/scene';

type Point = [number, number];
export interface Area {
  id: number;
  parent: number;
  name: string;
  market: number;
  cells: Set<number>;
}
interface Plot {
  pos: Point;
  kind: 'home' | 'shop' | 'industry' | 'office';
  places: number;
  taken: number;
  noise: number;
  air: number;
  open: boolean;
}
export interface Report {
  plan: string | null;
  focus?: Point | null;
  arrivals: [Point, Point][] | null;
  region: Settlement[];
  areas: Area[];
  plots: Plot[];
  commutes: [Point, Point][];
  visits: [Point, Point][];
  busVisits: [Point, Point][] | null;
}

// Keep the plan in metres. Only the overlay is transformed as the camera moves.
const cell = 25;
const stride = 100000;
const key = (x: number, y: number) => y * stride + x;
function pair(n: number): Point {
  const y = Math.round(n / stride);
  return [n - y * stride, y];
}
export function readPlan(data: string): Report {
  return JSON.parse(data, (k, v) => (k === 'cells' ? new Set(v.map(([x, y]: Point) => key(x, y))) : v));
}
export function writePlan(areas: Area[]) {
  return JSON.stringify(areas, (k, v) => (k === 'cells' ? Array.from(v as Set<number>, pair) : v));
}
export function contains(a: Area, [x, y]: Point) {
  return a.cells.has(key(Math.floor(x / cell), Math.floor(y / cell)));
}

export const tools = { Small: 50, Medium: 150, Large: 300, Box: 0 };
const palette = ['#1555a4', '#832782', '#915000', '#006248', '#a33635'];
export const areaColour = (id: number) => palette[(id - 1) % palette.length];

function boundary(cells: Set<number>) {
  const fill = new Path2D(),
    edge = new Path2D();
  let x = 0,
    y = 0;
  for (const n of cells) {
    const [i, j] = pair(n),
      l = i * cell,
      t = j * cell,
      r = l + cell,
      b = t + cell;
    fill.rect(l, t, cell, cell);
    if (!cells.has(n - 1)) {
      edge.moveTo(l, t);
      edge.lineTo(l, b);
    }
    if (!cells.has(n + 1)) {
      edge.moveTo(r, t);
      edge.lineTo(r, b);
    }
    if (!cells.has(n - stride)) {
      edge.moveTo(l, t);
      edge.lineTo(r, t);
    }
    if (!cells.has(n + stride)) {
      edge.moveTo(l, b);
      edge.lineTo(r, b);
    }
    x += l + cell / 2;
    y += t + cell / 2;
  }
  return { fill, edge, x: x / cells.size, y: y / cells.size };
}

export function areaMap(
  canvas: HTMLCanvasElement,
  { view, scene, sim }: TownMap,
  report: () => Report,
  select: (area: Area) => void,
  change: (hint?: string) => void,
) {
  const ctx = canvas.getContext('2d')!;
  const saved = view.camera();
  let minimum = 0.1;
  const cache = new WeakMap<Area, ReturnType<typeof boundary>>();
  const brush = { size: 'Medium' as keyof typeof tools, erase: false, pan: false };
  let active: Area | undefined, draft: Area | undefined;
  const excluded = new Set<number>();
  let parent: Area | undefined;
  let before: Set<number> | undefined;
  const undo: Set<number>[] = [];
  let cursor: Point | undefined, previous: Point | undefined, origin: Point | undefined;
  let pan: Point | undefined,
    moved = false;
  const project = (x: number, y: number) => {
    const [u, v] = view.projection.project(x, y);
    return { x: scene.map.x + view.zoom() * u, y: scene.map.y * view.projection.squash + view.zoom() * v };
  };
  function centre() {
    const panel = canvas.parentElement!.querySelector('aside')!.getBoundingClientRect();
    const narrow = matchMedia('(max-width: 760px)').matches;
    return { x: (narrow ? canvas.clientWidth : panel.left) / 2, y: (narrow ? panel.top : canvas.clientHeight) / 2 };
  }
  function fit(area?: Area) {
    let { left, top, right, bottom } = scene.bounds();
    if (area) {
      left = top = Infinity;
      right = bottom = -Infinity;
      for (const n of area.cells) {
        const [x, y] = pair(n);
        left = Math.min(left, x * cell);
        top = Math.min(top, y * cell);
        right = Math.max(right, (x + 1) * cell);
        bottom = Math.max(bottom, (y + 1) * cell);
      }
    }
    if (left > right) {
      const [, x, y, size] = sim.tile_info();
      left = x - size / 2;
      right = x + size / 2;
      top = y - size / 2;
      bottom = y + size / 2;
    }
    const p = centre(),
      projection = view.projection;
    const c = Math.abs(projection.cos),
      s = Math.abs(projection.sin);
    const w = right - left + 170,
      h = bottom - top + 170;
    const zoom = Math.min(1.25, (1.8 * p.x) / (w * c + h * s), (1.8 * p.y) / ((w * s + h * c) * projection.squash));
    minimum = Math.min(0.1, zoom * 0.75);
    view.moveCamera(project((left + right) / 2, (top + bottom) / 2), p, zoom, minimum);
    paint();
  }
  function paint() {
    const { clientWidth: w, clientHeight: h } = canvas;
    const dpr = Math.min(2, devicePixelRatio);
    const { cos, sin, squash } = view.projection;
    const s = view.zoom();
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    ctx.save();
    ctx.translate(scene.map.x, scene.map.y * squash);
    ctx.transform(cos * s, sin * s * squash, -sin * s, cos * s * squash, 0, 0);
    const shapes = report().areas.filter((a) => a.id !== draft?.id);
    if (draft) shapes.push(draft);
    const labels = [];
    for (const a of shapes) {
      if (!a.cells.size) continue;
      const shape = cache.get(a) ?? boundary(a.cells);
      cache.set(a, shape);
      const colour = areaColour(a.id);
      ctx.fillStyle = colour + (a === active ? '41' : '22');
      ctx.fill(shape.fill);
      ctx.strokeStyle = colour;
      ctx.lineWidth = (a === active ? 3 : 2) / s;
      ctx.lineCap = 'round';
      ctx.setLineDash(a.parent ? [5 / s, 4 / s] : []);
      ctx.stroke(shape.edge);
      labels.push({ colour, name: a.name, ...project(shape.x, shape.y), active: a === active });
    }
    ctx.setLineDash([]);
    if (draft && !brush.pan && cursor) {
      const radius = tools[brush.size];
      ctx.beginPath();
      if (radius) ctx.arc(...cursor, radius, 0, Math.PI * 2);
      else if (origin) ctx.rect(...origin, cursor[0] - origin[0], cursor[1] - origin[1]);
      ctx.fillStyle = brush.erase ? '#ff776650' : '#fffdf539';
      ctx.fill();
      ctx.strokeStyle = '#fffdf5';
      ctx.lineWidth = 4 / s;
      ctx.stroke();
      ctx.strokeStyle = brush.erase ? '#a33635' : '#2b3350';
      ctx.lineWidth = 2 / s;
      ctx.stroke();
    }
    ctx.restore();
    const used: DOMRect[] = [];
    for (const p of report().plots)
      if (p.open) {
        const { x, y } = project(...p.pos);
        used.push(new DOMRect(x - 7, y - 7, 14, 14));
        ctx.beginPath();
        ctx.arc(x, y, 5, 0, Math.PI * 2);
        ctx.fillStyle = '#ffd84d';
        ctx.fill();
        ctx.strokeStyle = '#2b3350';
        ctx.lineWidth = 2;
        ctx.stroke();
      }
    const focus = report().focus;
    if (focus && !draft) {
      const { x, y } = project(...focus);
      used.push(new DOMRect(x - 13, y - 13, 26, 26));
      ctx.beginPath();
      ctx.arc(x, y, 11, 0, Math.PI * 2);
      ctx.strokeStyle = '#fff';
      ctx.lineWidth = 6;
      ctx.stroke();
      ctx.strokeStyle = '#1555a4';
      ctx.lineWidth = 3;
      ctx.stroke();
    }
    ctx.font = 'bold 13px system-ui';
    ctx.textAlign = 'center';
    for (const { x, y, colour, name, active } of labels.reverse().sort((a, b) => +b.active - +a.active)) {
      if (draft && active) continue;
      const width = ctx.measureText(name).width + 18;
      // Shift the label a row if it would hide a market or another name.
      const tag = [0, -30, 30]
        .map((dy) => new DOMRect(x - width / 2, y + dy - 13, width, 26))
        .find((box) => !used.some((t) =>
          t.left < box.right && t.right > box.left && t.top < box.bottom + 2 && t.bottom > box.top - 2
        ));
      if (!tag) continue;
      used.push(tag);
      ctx.fillStyle = '#fffdf5ed';
      ctx.strokeStyle = colour;
      ctx.lineWidth = active ? 2 : 1;
      ctx.beginPath();
      ctx.roundRect(tag.x, tag.y, width, 26, 6);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = colour;
      ctx.fillText(name, x, tag.y + 18);
    }
  }

  function toolHint() {
    if (brush.pan) return 'Drag to move the map';
    const radius = tools[brush.size];
    if (radius) return radius * 2 + ' m across';
    if (!origin || !previous) return 'Drag a box on the ground';
    const distance = (a: number, b: number) => (Math.abs(Math.floor(a / cell) - Math.floor(b / cell)) + 1) * cell;
    return `${distance(origin[0], previous[0])} × ${distance(origin[1], previous[1])} m`;
  }

  function stroke(p: Point) {
    if (!draft || !before || !origin) return;
    const radius = tools[brush.size];
    const [x, y] = radius ? (previous ?? p) : origin;
    const dx = p[0] - x,
      dy = p[1] - y;
    const startX = Math.floor((Math.min(x, p[0]) - radius) / cell),
      endX = Math.floor((Math.max(x, p[0]) + radius) / cell);
    const startY = Math.floor((Math.min(y, p[1]) - radius) / cell),
      endY = Math.floor((Math.max(y, p[1]) + radius) / cell);
    if ((endX - startX + 1) * (endY - startY + 1) > 150000) return change('Zoom in or paint a smaller area.');
    if (!radius) draft.cells = new Set(before);
    for (let i = startX; i <= endX; i++)
      for (let j = startY; j <= endY; j++) {
        const n = key(i, j);
        if (excluded.has(n) || (parent && !parent.cells.has(n))) continue;
        // Sweep a circle between pointer events, even during a fast drag.
        const u = (i + 0.5) * cell - x,
          v = (j + 0.5) * cell - y;
        const t = Math.max(0, Math.min(1, (u * dx + v * dy) / (dx * dx + dy * dy || 1)));
        if (radius && (u - t * dx) ** 2 + (v - t * dy) ** 2 > radius ** 2) continue;
        if (brush.erase) draft.cells.delete(n);
        else draft.cells.add(n);
      }
    previous = p;
    cache.delete(draft);
    change();
  }
  function begin(p: Point) {
    if (!draft) return;
    before = new Set(draft.cells);
    origin = p;
    previous = undefined;
    stroke(p);
  }
  function finish(cancel = false) {
    origin = previous = pan = undefined;
    if (draft && before) {
      if (cancel) draft.cells = before;
      else if (draft.cells.size !== before.size) {
        undo.push(before);
        if (undo.length > 20) undo.shift();
      }
      cache.delete(draft);
      const blocked = parent ? 'Paint inside this town, outside other districts.' : 'Paint outside other towns.';
      change(!cancel && !draft.cells.size && !brush.erase ? blocked : '');
    }
    before = undefined;
    paint();
  }
  function zoom(factor: number, p = centre()) {
    view.moveCamera(p, p, view.zoom() * factor, minimum);
    cursor = undefined;
    paint();
  }
  canvas.oncontextmenu = (e) => e.preventDefault();
  canvas.onwheel = (e) => {
    e.preventDefault();
    if (!before) zoom(Math.exp(-Math.max(-1, Math.min(1, e.deltaY * 0.002))), { x: e.clientX, y: e.clientY });
  };
  const ground = (e: PointerEvent) => view.toMap({ x: e.clientX, y: e.clientY });
  canvas.onpointerdown = (e) => {
    if (!e.isPrimary) return;
    canvas.setPointerCapture(e.pointerId);
    moved = false;
    if (!draft || e.button !== 0 || brush.pan) pan = [e.clientX, e.clientY];
    else begin(ground(e));
    paint();
  };
  canvas.onpointermove = (e) => {
    if (!e.isPrimary) return;
    if (pan) {
      const dx = e.clientX - pan[0],
        dy = e.clientY - pan[1];
      if (!moved && Math.hypot(dx, dy) < 3) return;
      moved = true;
      view.panCamera(dx, dy);
      pan = [e.clientX, e.clientY];
    }
    cursor = pan ? undefined : ground(e);
    if (before && cursor) stroke(cursor);
    paint();
  };
  canvas.onpointerup = (e) => {
    if (!e.isPrimary) return;
    const p = ground(e);
    if (!draft && !moved && e.button === 0) {
      const hits = report().areas.filter((a) => contains(a, p));
      const hit = hits.find((a) => a.parent) ?? hits[0];
      if (hit) select(hit);
    }
    if (before) stroke(p);
    finish();
  };
  canvas.onpointercancel = (e) => {
    if (e.isPrimary) finish(true);
  };
  canvas.onpointerleave = () => {
    cursor = undefined;
    paint();
  };
  canvas.onkeydown = (e) => {
    if (!draft) return;
    const p = centre();
    const { x, y } = cursor ? project(...cursor) : p;
    const step = e.shiftKey ? 3 : 20;
    if (e.key === 'Enter' || e.key === ' ') {
      if (before) finish();
      else {
        begin(cursor ?? view.toMap(p));
        if (brush.size !== 'Box') finish();
      }
    } else if (e.key.startsWith('Arrow')) {
      cursor = view.toMap({
        x: x + step * (+(e.key === 'ArrowRight') - +(e.key === 'ArrowLeft')),
        y: y + step * (+(e.key === 'ArrowDown') - +(e.key === 'ArrowUp')),
      });
      if (before) stroke(cursor);
    } else return;
    e.preventDefault();
    paint();
  };
  const resize = new ResizeObserver(() => {
    const dpr = Math.min(2, devicePixelRatio);
    canvas.width = Math.round(canvas.clientWidth * dpr);
    canvas.height = Math.round(canvas.clientHeight * dpr);
    fit();
  });
  resize.observe(canvas);
  return {
    brush,
    toolHint,
    zoom,
    fit,
    showOpportunity(point: Point) {
      view.moveCamera(project(...point), centre(), 1.25, minimum);
      paint();
    },
    paint,
    close() {
      resize.disconnect();
      view.restoreCamera(saved);
    },
    show(a?: Area, editing = false) {
      active = a;
      draft = editing ? a : undefined;
      parent = report().areas.find((p) => p.id === draft?.parent);
      brush.erase = brush.pan = false;
      brush.size = a?.parent ? 'Small' : 'Medium';
      excluded.clear();
      for (const other of report().areas) {
        if (draft && other.id !== draft.id && (other.parent === draft.parent || other.parent === draft.id)) {
          for (const n of other.cells) excluded.add(n);
        }
      }
      undo.length = 0;
      before = cursor = origin = previous = pan = undefined;
      canvas.style.cursor = draft ? 'crosshair' : 'grab';
      paint();
    },
    canUndo: () => undo.length > 0,
    undo() {
      if (!draft || !undo.length) return;
      draft.cells = undo.pop()!;
      cache.delete(draft);
      change();
      paint();
    },
  };
}
