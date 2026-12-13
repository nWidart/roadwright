// Both flat paint and solid decks use the same material. World coordinates
// keep the aggregate still when the camera moves. Distances along and
// across a strip let the wear and the gutter follow a curved road.
export const asphaltShader = `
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

  // Premultiplied paint over the colour of the road.
  vec4 asphalt(vec2 world, vec3 strip, vec3 surface, float zoom) {
    float fade = smoothstep(1.7, 5.5, zoom);
    float detail = smoothstep(5., 13., zoom);
    float width = -strip.z - 2.;
    float along = strip.x;
    float across = strip.y;
    float edge = min(across, width - across);
    float stone = hash(floor(world * 7.3));
    float speck = hash(floor(world * 13. + 2.));
    float grain = (stone - 0.5) * 0.06 + (speck - 0.5) * 0.08;
    float shade = 0.038 + 0.065 * (mottling(world * 0.55) - 0.5)
      + detail * (grain + 0.075 * step(0.986, stone));
    vec3 ink = vec3(0.14, 0.17, 0.24);
    if (width > 6.) {
      float lane = width / floor(width / 3.5 + 0.5);
      float centre = abs(mod(across, lane) - lane * 0.5);
      float track = abs(centre - 0.79);
      float wear = mottling(vec2(along * 0.14, across * 4.));
      shade += (0.035 + 0.063 * wear) * (1. - smoothstep(0.04, 0.44, track));
      shade += 0.10 * (1. - smoothstep(0., 0.55, edge));
      // Only streets and broad avenues have utility covers.
      bool highway = surface.r < 0.5;
      #ifdef DECK
        highway = true;
      #endif
      if (highway) {
        // Reflectors just inside the edge stripe.
        float stud = abs(mod(along, 12.) - 6.);
        if (stud < 0.19 && abs(edge - 0.87) < 0.18)
          shade = mix(shade, stud < 0.11 ? -0.75 : 0.58, detail);
      } else {
        // A narrow gutter, with a cast iron grate on alternate sides.
        shade += 0.085 * (1. - smoothstep(0.27, 0.32, edge));
        float drain = abs(mod(along + (across < width * 0.5 ? 0. : 17.), 34.) - 14.);
        if (edge < 0.6 && drain < 0.6) {
          float iron = 0.50;
          if (edge > 0.1 && edge < 0.51 && drain < 0.49 && fract(drain * 6.) > 0.40) iron = 0.92;
          shade = mix(shade, iron, detail);
        }
        // A utility cover in a repaired square, away from the lane divider.
        vec2 cover = vec2(mod(along, 67.) - 32., across - 1.72);
        if (max(abs(cover.x), abs(cover.y)) < 0.73) {
          shade += 0.075 * detail;
          float d = length(cover);
          if (d < 0.47) {
            float metal = d > 0.39 || d < 0.05 ? 0.74 : 0.42 + 0.15 * step(0.52, fract(cover.y * 7.));
            shade = mix(shade, metal, detail);
          }
        }
      }
    }
    float alpha = min(1., abs(shade) * fade);
    return vec4((shade < 0. ? vec3(1.) : ink) * alpha, alpha);
  }
`;
