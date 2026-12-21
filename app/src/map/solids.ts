import { Buffer, BufferUsage, Container, Geometry, GlProgram, Graphics, Mesh, Shader, State } from 'pixi.js';
import { asphaltShader } from './asphalt';
import { Faces } from './faces';
import { hitHeight } from './picking';
import type { Projection } from './projection';
import { SOLID_SHADOW } from '../theme';

export { Faces, type Vertex } from './faces';

// The ground uses Pixi's normal transform. Its two row lengths give the
// scale across and down the screen, and hence the height of a vertical metre.
// Along any one viewing ray, the highest surface is nearest the viewer.
const vertex = `
  in vec3 aPosition;
  #ifdef VEHICLE
    in vec4 aPose;
    in vec3 aTint;
    in vec2 aRoad;
  #endif
  uniform mediump float uShadow;
  in vec3 aPaint;
  in vec3 aWindows;
  in vec3 aLight;
  uniform mat3 uProjectionMatrix;
  uniform mat3 uWorldTransformMatrix;
  uniform mat3 uTransformMatrix;
  out vec3 paint;
  out vec3 windows;
  out vec3 light;
  out float height;
  out float zoom;
  #ifdef COATED
    out highp vec2 world;
  #endif
  void main() {
    mat3 m = uWorldTransformMatrix * uTransformMatrix;
    zoom = length(vec2(m[0].x, m[1].x));
    float down = length(vec2(m[0].y, m[1].y));
    vec2 p = aPosition.xy;
    float z = aPosition.z;
    paint = aPaint;
    light = aLight;
    height = z;
    #ifdef COATED
      world = p;
    #endif
    #ifdef VEHICLE
      z += max(0.0, aRoad.x + p.x * aRoad.y);
      p = aPose.xy + mat2(aPose.z, aPose.w, -aPose.w, aPose.z) * p;
      if (aPaint.r > 0.6 && aPaint.g > 0.6 && aPaint.b > 0.6) paint *= aTint;
    #endif
    #ifdef COVER
      // Grow each plant from its base over one pixel per metre of zoom.
      float start = abs(aWindows.z);
      float growth = smoothstep(start, start + 1.0, zoom);
      if (uShadow > 0.0 && aWindows.z < 0.0) growth = 0.0;
      p = mix(aWindows.xy, p, growth);
      z *= growth;
    #endif
    p += uShadow * z * vec2(0.61, 0.35);
    vec3 screen = m * vec3(p, 1.0);
    screen.y -= (1.0 - uShadow) * z * sqrt(max(0.0, zoom * zoom - down * down));
    float depth = mix(-z / 512.0, 0.9, uShadow);
    // A contact shade lies over the cast shadows and under everything
    // standing on the ground.
    if (aLight.x < -0.5) depth = 0.85;
    #ifdef ASPHALT
      // Coat overlapping tapers just once, behind all cast shadows.
      depth = 0.96;
    #endif
    #ifdef GHOST
      // Even a refused plan must show through a building in its way.
      depth -= 0.5;
    #endif
    gl_Position = vec4((uProjectionMatrix * screen).xy, depth, 1.0);
    #ifdef COVER
      windows = vec3(0.);
    #else
      windows = aWindows;
    #endif
  }
`;

// One rectangle per wall even for a tower. Fade the window grid at a
// distance so small windows don't flicker during a turn.
// Walls darken a little towards the ground and lighten a little high up.
// Walls in the sun lean warm and walls in the shade lean cool. Roofs and
// other level faces keep their even colour.
const fragment = `
  precision highp float;
  uniform mediump float uShadow;
  const vec3 shadow = vec3(${SOLID_SHADOW.join(', ')});
  // A refused or proposed plan shows through what is behind it.
  const float ghostFade = 0.68;
  in vec3 paint;
  in vec3 windows;
  in vec3 light;
  in float height;
  in float zoom;
  #ifdef COATED
    in highp vec2 world;
    ${asphaltShader}
  #endif
  void main() {
    if (light.x < -0.5) {
      // The contact shade fades out quickly from the wall.
      float strength = 0.38 * light.z * sqrt(light.z);
      #ifdef GHOST
        strength *= ghostFade;
      #endif
      gl_FragColor = vec4(shadow, 1.0) * strength;
      return;
    }
    if (uShadow > 0.0) {
      gl_FragColor = vec4(shadow, 0.22);
      return;
    }
    vec3 colour = paint;
    #ifdef ASPHALT
      gl_FragColor = asphalt(world, windows, paint, zoom);
      return;
    #endif
    #if defined(DECK) || defined(GHOST)
      if (windows.z <= -2.) {
        vec4 coat = asphalt(world, windows, paint, zoom);
        colour = coat.rgb + paint * (1. - coat.a);
      }
    #endif
    if (windows.z > -1.5 && windows.z < -0.5) {
      // Expansion joints in the sidewalk and the lighter curb along it.
      float joint = abs(fract(windows.x + 0.5) - 0.5);
      if (windows.y < 0.13) colour += vec3(0.075);
      if (joint < 0.013 || abs(windows.y - 0.13) < 0.014)
        colour *= 1.0 - 0.26 * smoothstep(2.0, 6.0, zoom);
    } else if (windows.z > 0.0) {
      vec2 p = abs(fract(windows.xy) - 0.5);
      bool glass = windows.z > 1.5;
      vec2 size = glass ? vec2(0.44, 0.37) : vec2(0.23, 0.24);
      vec3 pane = glass ? vec3(0.26, 0.49, 0.68) : vec3(0.23, 0.32, 0.42);
      if (p.x < size.x && p.y < size.y) {
        if (fract(windows.y) > 0.6) pane += vec3(0.17, 0.21, 0.23);
        colour = mix(colour, pane * (0.55 + paint.g * 0.5), smoothstep(0.6, 2.8, zoom));
      }
    }
    if (light.x > 0.0) {
      #ifdef VEHICLE
        float tone = mix(0.93, 1.0, smoothstep(0.0, 1.2, height));
      #else
        float tone = mix(0.86, 1.03, smoothstep(0.0, 6.0, height)) + 0.03 * smoothstep(8.0, 30.0, height);
      #endif
      vec3 tint = light.y > 0.0 ? vec3(1.03, 1.0, 0.95) : vec3(0.97, 0.99, 1.03);
      colour *= mix(vec3(1.0), tone * mix(vec3(1.0), tint, abs(light.y)), light.x);
    }
    #ifdef GHOST
      gl_FragColor = vec4(colour * ghostFade, ghostFade);
    #else
      gl_FragColor = vec4(colour, 1.0);
    #endif
  }
`;

/** Geometry only changes on an edit. Turning the camera moves the existing
 *  vertices on the GPU, with depth testing shared across all solid layers. */
export class Solids extends Container {
  protected geometry?: Geometry;
  private ground?: Geometry;
  private shaders: Shader[];
  constructor(kind: 'static' | 'vehicle' | 'ghost' | 'asphalt' | 'deck' | 'cover' = 'static') {
    super();
    // Asphalt, decks and ghosts can carry a coat of road surface.
    const coated = kind === 'asphalt' || kind === 'deck' || kind === 'ghost' ? '#define COATED\n' : '';
    const flags = (kind === 'static' ? '' : '#define ' + kind.toUpperCase() + '\n') + coated;
    const glProgram = GlProgram.from({ vertex: flags + vertex, fragment: flags + fragment });
    // The shadow uses the same mesh projected onto the ground. All shadows
    // have the same depth so that overlapping faces darken the ground once.
    this.shaders = (kind === 'ghost' || kind === 'asphalt' ? [0] : [1, 0]).map(value => new Shader({
      glProgram, resources: { lighting: { uShadow: { type: 'f32', value } } },
    }));
  }
  private vertices = new Float32Array();
  private indices = new Uint32Array();

  replace(faces: Faces) {
    for (const mesh of this.removeChildren()) mesh.destroy();
    this.geometry?.destroy(true);
    // The contact shade shares its vertices with the solids.
    this.ground?.indexBuffer.destroy();
    this.ground?.destroy();
    this.geometry = this.ground = undefined;
    this.vertices = new Float32Array(faces.vertices);
    this.indices = new Uint32Array(faces.indices);
    if (!this.indices.length) return;
    const buffer = (data: number[] | Float32Array) =>
      new Buffer({ data: data instanceof Float32Array ? data : new Float32Array(data), usage: BufferUsage.VERTEX });
    const attributes = {
      aPosition: { buffer: buffer(this.vertices), format: 'float32x3' },
      aPaint: { buffer: buffer(faces.paint), format: 'float32x3' },
      aWindows: { buffer: buffer(faces.windows), format: 'float32x3' },
      aLight: { buffer: buffer(faces.light), format: 'float32x3' },
    } as const;
    const geometry = new Geometry({ attributes, indexBuffer: this.indices });
    const state = new State();
    state.depthTest = true;
    this.geometry = geometry;
    const shader = this.shaders.at(-1)!;
    if (this.shaders.length > 1) this.addChild(new Mesh({ geometry, shader: this.shaders[0], state, eventMode: 'none' }));
    if (faces.shade.length) {
      // Contact shades darken whatever ground is under them, cast shadows
      // included, and never hide what is drawn after them.
      const ground = new State();
      ground.depthTest = true;
      ground.depthMask = false;
      this.ground = new Geometry({ attributes, indexBuffer: new Uint32Array(faces.shade) });
      this.addChild(new Mesh({ geometry: this.ground, shader, state: ground, eventMode: 'none' }));
    }
    this.addChild(new Mesh({ geometry, shader, state, eventMode: 'none' }));
  }

  get end() { return this.indices.length; }

  heightAt(from: number, to: number, x: number, y: number, view: Projection, grade = 0) {
    return hitHeight(this.vertices, this.indices, from, to, x, y, view, grade);
  }
}

/** Apply placement feedback to a fresh copy of the proposed geometry. */
export class Ghost extends Solids {
  constructor() {
    super('ghost');
    this.visible = false;
  }

  private plotKey?: string;
  private plotHeight = 0;

  // Build once in the plot's own coordinates. Along a curve only the
  // transform changes. A different footprint or placement tint needs new paint.
  showPlot(key: string, x: number, y: number, facing: number, colour: number,
    draw: (ground: Graphics, faces: Faces) => void) {
    if (this.plotKey !== key) {
      const ground = new Graphics();
      const faces = new Faces();
      draw(ground, faces);
      this.show(faces, colour);
      this.addChildAt(ground, 0);
      this.plotKey = key;
      this.plotHeight = 0;
      for (let i = 2; i < faces.vertices.length; i += 3) {
        this.plotHeight = Math.max(this.plotHeight, faces.vertices[i]);
      }
    }
    this.position.set(x, y);
    this.rotation = facing;
    this.visible = true;
    return this.plotHeight;
  }

  show(faces: Faces, colour: number, strength = 0.48) {
    this.plotKey = undefined;
    this.position.set(0, 0);
    this.rotation = 0;
    const tint = [colour >> 16, (colour >> 8) & 255, colour & 255];
    for (let i = 0; i < faces.paint.length; i++) {
      faces.paint[i] = faces.paint[i] * (1 - strength) + tint[i % 3] * strength / 255;
    }
    this.replace(faces);
    this.visible = true;
  }
}
