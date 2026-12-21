export const noiseShader = `
  float hash(vec2 p) {
    vec3 a = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
    a += dot(a, a.yzx + 33.33);
    return fract((a.x + a.y) * a.z);
  }

  float mottling(vec2 p) {
    vec2 i = floor(p);
    vec2 f = smoothstep(vec2(0.), vec2(1.), fract(p));
    return mix(mix(hash(i), hash(i + vec2(1,0)), f.x),
               mix(hash(i + vec2(0,1)), hash(i + vec2(1,1)), f.x), f.y);
  }
`;

// Value noise shows the squares of its grid. Two layers, turned against
// each other, hide them on ground seen close up.
export const softNoiseShader = `
  ${noiseShader}

  float soft(vec2 p) {
    return 0.5 * (mottling(p) + mottling(mat2(0.8, -0.6, 0.6, 0.8) * p + 17.3));
  }
`;
