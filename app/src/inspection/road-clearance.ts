import type { View } from '../map/camera';
import { eachLine } from '../map/draw';
import type { Scene } from '../map/scene';
import { pavement, type Sim } from '../pkg/sim_wasm.js';

interface Span { x: number; y: number; endX: number; endY: number; radius: number }

/** Project once per edit or camera turn. Pan and zoom move the note
 *  against these spans without rebuilding the town on every pointer move. */
export function roadClearance(sim: Sim, scene: Scene, view: View) {
  const sidewalk = pavement();
  let strips: Float32Array | undefined;
  let projection = view.projection;
  let spans: Span[] = [];
  let rise = 0;
  function project(line: Float32Array, width: number, into: Span[], heights?: Float32Array, stride = 2) {
    if (line.length < 2 * stride) return;
    // Decks carry a level after each x,y pair. Plans supply a separate list.
    function point(i: number) {
      const [x, y] = projection.project(line[i], line[i + 1]);
      const level = stride === 3 ? line[i + 2] : heights?.[i / 2] ?? 0;
      return [x, y - rise * level];
    }
    let [x, y] = point(0);
    for (let i = stride; i < line.length; i += stride) {
      const [endX, endY] = point(i);
      into.push({ x, y, endX, endY, radius: width / 2 + sidewalk });
      x = endX;
      y = endY;
    }
  }

  return () => {
    if (!view.projection.tilted || !sim.road_drawing()) return;
    const lift = scene.elevation * view.projection.rise;
    if (strips !== scene.strips || projection !== view.projection || rise !== lift) {
      rise = lift;
      const ground = scene.strips;
      strips = ground;
      projection = view.projection;
      spans = [];
      eachLine(ground, 3, (from, to, at) => project(ground.subarray(from, to), ground[at + 2], spans));
      const raised = scene.raised;
      for (let at = 0; rise && at < raised.length;) {
        const end = at + 5 + raised[at] * 3;
        if (!raised[at + 1]) project(raised.subarray(at + 5, end), raised[at + 2], spans, undefined, 3);
        at = end;
      }
    }
    const plan: Span[] = [];
    project(sim.preview_line(), sim.road_tool_width(), plan, sim.preview_heights());
    const { map } = scene;
    const zoom = map.scale.x;
    return (left: number, top: number, width: number, height: number) => {
      const cx = (left + width / 2 - map.x) / zoom;
      const cy = (top + height / 2 - map.y * projection.squash) / zoom;
      // Test the box axes and the road normal. The corners of the bounding
      // box of a long diagonal street can be quite far from the street.
      function overlaps({ x, y, endX, endY, radius }: Span) {
        const w = width / (2 * zoom) + radius;
        const h = height / (2 * zoom) + radius * projection.squash;
        if (cx + w < Math.min(x, endX) || cx - w > Math.max(x, endX) ||
            cy + h < Math.min(y, endY) || cy - h > Math.max(y, endY)) return false;
        const dx = endX - x, dy = endY - y;
        return Math.abs((cx - x) * dy - (cy - y) * dx) <= w * Math.abs(dy) + h * Math.abs(dx);
      }
      return plan.some(overlaps) || spans.some(overlaps);
    };
  };
}
