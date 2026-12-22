import { Geometry, GlProgram, Mesh, Shader } from 'pixi.js';
import { noiseShader } from './noise';
import { sections } from './strips';

interface Lake { points: number[] }
interface River extends Lake { width: number }

/** Store metres downstream and across the channel, distance from the
 * centre as a fraction of the radius, and whether there is a current. */
export function waterGeometry(rivers: River[], lakes: Lake[]) {
  const positions: number[] = [], flow: number[] = [], indices: number[] = [];
  for (const { points, width } of rivers) {
    for (const p of sections(points)) {
      const i = positions.length / 2;
      for (const side of [-1, 1]) {
        const offset = side * width / 2;
        positions.push(p.x + p.nx * offset, p.y + p.ny * offset);
        flow.push(p.distance, offset, side, 1);
      }
      if (p.distance > 0) indices.push(i - 2, i - 1, i, i, i - 1, i + 1);
    }
  }
  // The simulation samples each lake outline around its centre.
  for (const { points } of lakes) {
    const centre = positions.length / 2;
    const count = points.length / 2;
    let x = 0, y = 0;
    for (let i = 0; i < points.length; i += 2) {
      x += points[i] / count;
      y += points[i + 1] / count;
    }
    positions.push(x, y, ...points);
    flow.push(x, y, 0, 0);
    for (let i = 0; i < count; i++) {
      flow.push(points[i * 2], points[i * 2 + 1], 1, 0);
      indices.push(centre, centre + i + 1, centre + 1 + (i + 1) % count);
    }
  }
  return { positions, flow, indices };
}

const vertex = `
  in vec2 aPosition;
  in vec4 aFlow;
  uniform mat3 uProjectionMatrix;
  uniform mat3 uWorldTransformMatrix;
  uniform mat3 uTransformMatrix;
  out vec4 flow;
  out float zoom;
  void main() {
    mat3 m = uWorldTransformMatrix * uTransformMatrix;
    zoom = length(vec2(m[0].x, m[1].x));
    gl_Position = vec4((uProjectionMatrix * m * vec3(aPosition, 1.)).xy, 0., 1.);
    flow = aFlow;
  }
`;

export const fragment = `
  precision highp float;
  uniform float uTime;
  in vec4 flow;
  in float zoom;
  ${noiseShader}

  void main() {
    float edge = abs(flow.z);
    float drift = mix(0.13, 1.15, flow.w) * uTime;
    vec2 p = flow.xy - vec2(drift, 0.);
    float deep = mix(0.5, mottling(p * vec2(0.062, 0.13)), smoothstep(0.25, 2., zoom));
    float bank = smoothstep(0.35, 1.07, edge + 0.18 * (deep - 0.5));
    vec3 blue = mix(vec3(0.18, 0.61, 0.82), vec3(0.27, 0.74, 0.89), deep);
    vec3 water = mix(blue, vec3(0.52, 0.89, 0.87), bank);

    // Long swells and smaller, broken reflections ride at different speeds.
    float detail = smoothstep(0.9, 6., zoom);
    if (detail > 0.) {
      vec2 q = p + vec2(0.45 * sin(p.y * 0.82 + uTime * 0.36), deep * 1.7);
      float swell = mottling(q * vec2(0.21, 0.68));
      float ripple = mottling(q * vec2(0.47, 2.4) + vec2(0.14, 0.24) * uTime);
      float crest = ripple * 0.65 + swell * 0.35;
      water += detail * (0.07 * (swell - 0.5) + 0.035 * (ripple - 0.5));
      water += detail * smoothstep(0.78, 0.84, crest) * vec3(0.21, 0.15, 0.09);
      water += detail * smoothstep(0.65, 0.72, crest) * vec3(0.045, 0.04, 0.03);
    }
    float alpha = 1. - smoothstep(0.92, 1., edge);
    gl_FragColor = vec4(water * alpha, alpha);
  }
`;

/** One static mesh for the whole map. Only the clock changes each frame. */
export function waterSurface(rivers: River[], lakes: Lake[]) {
  const { positions, flow, indices } = waterGeometry(rivers, lakes);
  if (!indices.length) return;
  const geometry = new Geometry({
    attributes: {
      aPosition: { buffer: new Float32Array(positions), format: 'float32x2' },
      aFlow: { buffer: new Float32Array(flow), format: 'float32x4' },
    },
    indexBuffer: new Uint32Array(indices),
  });
  const shader = new Shader({
    glProgram: GlProgram.from({ vertex, fragment }),
    resources: { clock: { uTime: { type: 'f32', value: 0 } } },
  });
  return {
    mesh: new Mesh({ geometry, shader, eventMode: 'none' }),
    advance(seconds: number) { shader.resources.clock.uniforms.uTime += seconds; },
  };
}
