import { Container, Geometry, GlProgram, Mesh, Shader, Texture, TilingSprite } from 'pixi.js';
import { noise } from './draw';
import { softNoiseShader } from './noise';

// Paint the small marks once. Mipmaps blend them into the grass at town scale.
const SIDE = 256;
const SCALE = 4;

// Repeat marks that cross the seam on the opposite edge.
function wrapped(x: number) {
  if (x < 3) return [x, x + SIDE];
  if (x > SIDE - 3) return [x, x - SIDE];
  return [x];
}

function mark(pen: CanvasRenderingContext2D, x: number, y: number, r: number,
  dark: boolean, tuft: boolean, flower: string) {
  pen.save();
  pen.translate(x, y);
  pen.scale(r, r);
  pen.fillStyle = dark ? '#548d433d' : '#f5f69e66';
  pen.beginPath();
  if (tuft) {
    pen.moveTo(-1.3, -0.65);
    pen.lineTo(-0.25, -0.16);
    pen.lineTo(0, -1.32);
    pen.lineTo(0.35, -0.2);
    pen.lineTo(1.25, -0.82);
    pen.lineTo(0.45, 0.2);
    pen.lineTo(-0.55, 0.2);
  } else {
    pen.ellipse(0, 0, 0.9, 0.29, -0.15, 0, Math.PI * 2);
  }
  pen.fill();
  if (flower) {
    pen.fillStyle = flower;
    pen.beginPath();
    pen.arc(0, -0.9, 0.45, 0, Math.PI * 2);
    pen.fill();
  }
  pen.restore();
}

function meadowTexture() {
  const tile = document.createElement('canvas');
  tile.width = tile.height = SIDE * SCALE;
  const pen = tile.getContext('2d')!;
  pen.scale(SCALE, SCALE);

  for (let i = 0; i < 360; i++) {
    const seed = i * 64;
    const cx = noise(seed) * SIDE, cy = noise(seed + 1) * SIDE;
    const flowers = noise(seed + 2) < 0.09;
    const flower = flowers ? (noise(seed + 3) < 0.5 ? '#fffbe3' : '#ffdc69') : '';
    const count = 2 + Math.floor(noise(seed + 3) * 7);
    for (let j = 0; j < count; j++) {
      const k = seed + 4 + j * 5;
      const x = (cx + 14 * noise(k)) % SIDE, y = (cy + 8 * noise(k + 1)) % SIDE;
      const r = 0.4 + noise(k + 2);
      for (const u of wrapped(x)) {
        for (const v of wrapped(y)) {
          mark(pen, u, v, r, noise(k + 3) < 0.5, j === 0 || flowers, flower);
        }
      }
    }
  }
  const texture = Texture.from(tile);
  texture.source.autoGenerateMipmaps = true;
  return texture;
}

let texture: Texture | undefined;

/** Half the side of the ground, m: beyond the outermost tiles of any map. */
export const GRASS_REACH = 32768;
/** Half the side of the grass that the canvas paints, m: enough for the
 *  outermost tiles. */
const CANVAS_REACH = 4096;

/** Half the side of the grass, m, as the graphics card shades it or, without
 *  `shaded`, as the canvas paints it. */
export const grassReach = (shaded: boolean) => shaded ? GRASS_REACH : CANVAS_REACH;

const vertex = `
  in vec2 aPosition;
  uniform mat3 uProjectionMatrix;
  uniform mat3 uWorldTransformMatrix;
  uniform mat3 uTransformMatrix;
  out highp vec2 world;
  out float zoom;
  void main() {
    mat3 m = uWorldTransformMatrix * uTransformMatrix;
    zoom = length(vec2(m[0].x, m[1].x));
    world = aPosition;
    gl_Position = vec4((uProjectionMatrix * m * vec3(aPosition, 1.)).xy, 0., 1.);
  }
`;

// Broad, soft patches of lighter, darker and drier grass, then finer grain
// that fades in only once it is large enough on screen not to shimmer.
// All of it is fixed to the ground, so it keeps still as the camera moves.
export const fragment = `
  precision highp float;
  in highp vec2 world;
  in float zoom;
  ${softNoiseShader}

  void main() {
    vec2 p = world;
    float broad = 0.62 * soft(p / 160.) + 0.38 * soft(p / 47. + 31.);
    vec3 rough = vec3(0.61, 0.79, 0.44);
    vec3 meadow = vec3(0.71, 0.86, 0.51);
    vec3 colour = mix(rough, meadow, mix(0.5, broad, 0.4 + 0.6 * smoothstep(0.5, 2., zoom)));
    float dry = smoothstep(0.58, 0.82, soft(p / 83. + 57.));
    colour = mix(colour, vec3(0.80, 0.85, 0.52), 0.14 * dry);
    float mid = smoothstep(0.5, 1.6, zoom);
    if (mid > 0.) colour *= 1. + mid * 0.08 * (soft(p / 7.5 + 3.) - 0.5);
    float fine = smoothstep(2.5, 6., zoom);
    if (fine > 0.) colour *= 1. + fine * 0.1 * (soft(p * vec2(1.1, 0.8) + 9.) - 0.5);
    float grain = smoothstep(8., 18., zoom);
    if (grain > 0.) colour *= 1. + grain * 0.1 * (soft(p * 3.7) - 0.5);
    gl_FragColor = vec4(colour, 1.);
  }
`;

/** The grass under the whole map. With `shaded`, soft patches and grain
 *  drawn by the graphics card under the painted marks; without, only the
 *  marks, over the patches that the canvas draws itself. */
export function meadow(shaded: boolean) {
  // Cover even the outermost tiles, including maps with no trees.
  const grass = new TilingSprite({ texture: texture ??= meadowTexture(), width: 2 * CANVAS_REACH, height: 2 * CANVAS_REACH });
  grass.position.set(-CANVAS_REACH);
  grass.tileScale.set(1 / SCALE);
  if (!shaded) return grass;
  grass.width = grass.height = 2 * GRASS_REACH;
  grass.position.set(-GRASS_REACH);
  grass.alpha = 0.75;
  const geometry = new Geometry({
    attributes: { aPosition: { buffer: new Float32Array([-GRASS_REACH, -GRASS_REACH, GRASS_REACH, -GRASS_REACH, GRASS_REACH, GRASS_REACH, -GRASS_REACH, GRASS_REACH]), format: 'float32x2' } },
    indexBuffer: new Uint32Array([0, 1, 2, 0, 2, 3]),
  });
  const shader = new Shader({ glProgram: GlProgram.from({ vertex, fragment }) });
  const ground = new Container({ eventMode: 'none' });
  ground.addChild(new Mesh({ geometry, shader, eventMode: 'none' }), grass);
  return ground;
}
