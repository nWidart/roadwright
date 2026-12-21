// Fertile fields, where farms may stand: rich, lush green ground with a
// soft, uneven edge, drawn by the graphics card.

import { Geometry, GlProgram, Mesh, Shader } from 'pixi.js';
import { softNoiseShader } from './noise';

/** How far the edge of a field fades out across, m. */
export const FEATHER = 7;

/** A fan from the middle of each outline, which the simulation samples
 *  round its middle, and a band round it that fades out. Each corner
 *  stores how far it is beyond the outline, in widths of the band:
 *  below 0 inside, 0 on the outline, 1 at the outer edge of the band. */
export function fieldGeometry(fields: number[][]) {
  const positions: number[] = [], edges: number[] = [], indices: number[] = [];
  for (const points of fields) {
    const count = points.length / 2;
    let [x, y] = [0, 0];
    for (let i = 0; i < points.length; i += 2) {
      x += points[i] / count;
      y += points[i + 1] / count;
    }
    let radius = 0;
    for (let i = 0; i < points.length; i += 2) radius += Math.hypot(points[i] - x, points[i + 1] - y) / count;
    const centre = positions.length / 2;
    positions.push(x, y);
    edges.push(-radius / FEATHER);
    for (let i = 0; i < count; i++) {
      const [px, py] = [points[2 * i], points[2 * i + 1]];
      // Out across the outline, half way between the pieces on either side.
      const [before, after] = [(i + count - 1) % count, (i + 1) % count];
      let [nx, ny] = [points[2 * after + 1] - points[2 * before + 1], points[2 * before] - points[2 * after]];
      const length = Math.hypot(nx, ny) || 1;
      [nx, ny] = [nx / length, ny / length];
      if (nx * (px - x) + ny * (py - y) < 0) [nx, ny] = [-nx, -ny];
      positions.push(px, py, px + nx * FEATHER, py + ny * FEATHER);
      edges.push(0, 1);
    }
    for (let i = 0; i < count; i++) {
      const [a, b] = [centre + 1 + 2 * i, centre + 1 + 2 * ((i + 1) % count)];
      indices.push(centre, a, b, a, a + 1, b, b, a + 1, b + 1);
    }
  }
  return { positions, edges, indices };
}

const vertex = `
  in vec2 aPosition;
  in float aEdge;
  uniform mat3 uProjectionMatrix;
  uniform mat3 uWorldTransformMatrix;
  uniform mat3 uTransformMatrix;
  out highp vec2 world;
  out float edge;
  out float zoom;
  void main() {
    mat3 m = uWorldTransformMatrix * uTransformMatrix;
    zoom = length(vec2(m[0].x, m[1].x));
    world = aPosition;
    edge = aEdge;
    gl_Position = vec4((uProjectionMatrix * m * vec3(aPosition, 1.)).xy, 0., 1.);
  }
`;

// Deep green clumps of lush grass, and specks of flowers close up. The
// edge wavers with the noise, so it reads as grown, not cut.
const fragment = `
  precision highp float;
  in highp vec2 world;
  in float edge;
  in float zoom;
  ${softNoiseShader}

  void main() {
    vec2 p = world;
    float waver = 0.65 * mottling(p / 11.) + 0.35 * mottling(p / 3.7 + 5.);
    float away = edge + 0.9 * (waver - 0.5);
    float alpha = 1. - smoothstep(-0.1, 0.55, away);
    if (alpha <= 0.) discard;
    float broad = mix(0.5, soft(p / 37. + 3.), 0.45 + 0.55 * smoothstep(0.5, 2., zoom));
    vec3 colour = mix(vec3(0.42, 0.66, 0.34), vec3(0.51, 0.74, 0.38), broad);
    float clumps = smoothstep(0.4, 1.4, zoom);
    colour *= 1. + clumps * 0.09 * (soft(p / 4.4 + 11.) - 0.5);
    float close = smoothstep(4., 9., zoom);
    if (close > 0.) {
      colour *= 1. + close * 0.1 * (soft(p * 1.3) - 0.5);
      float speck = hash(floor(p * 1.6));
      vec2 inCell = fract(p * 1.6) - 0.5;
      float dot = close * (1. - smoothstep(0.12, 0.2, length(inCell))) * step(0.965, speck);
      vec3 flower = speck > 0.983 ? vec3(1., 0.98, 0.89) : vec3(1., 0.86, 0.41);
      colour = mix(colour, flower, dot * 0.75);
    }
    gl_FragColor = vec4(colour * alpha, alpha);
  }
`;

/** One mesh for all the fields of a map. They never change. */
export function fieldSurface(fields: number[][]) {
  const { positions, edges, indices } = fieldGeometry(fields);
  if (!indices.length) return;
  const geometry = new Geometry({
    attributes: {
      aPosition: { buffer: new Float32Array(positions), format: 'float32x2' },
      aEdge: { buffer: new Float32Array(edges), format: 'float32' },
    },
    indexBuffer: new Uint32Array(indices),
  });
  const shader = new Shader({ glProgram: GlProgram.from({ vertex, fragment }) });
  return new Mesh({ geometry, shader, eventMode: 'none' });
}
