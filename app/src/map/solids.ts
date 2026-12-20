import { Container, Geometry, GlProgram, Graphics, Mesh, Shader, State } from 'pixi.js';
import { asphaltShader } from './asphalt';
import { INK, mix } from '../theme';
import { hitHeight } from './picking';
import type { Projection } from './projection';

export type Vertex = [x: number, y: number, z: number];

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
  uniform mat3 uProjectionMatrix;
  uniform mat3 uWorldTransformMatrix;
  uniform mat3 uTransformMatrix;
  out vec3 paint;
  out vec3 windows;
  out float zoom;
  #if defined(ASPHALT) || defined(DECK)
    out highp vec2 world;
  #endif
  void main() {
    mat3 m = uWorldTransformMatrix * uTransformMatrix;
    zoom = length(vec2(m[0].x, m[1].x));
    float down = length(vec2(m[0].y, m[1].y));
    vec2 p = aPosition.xy;
    float z = aPosition.z;
    paint = aPaint;
    #if defined(ASPHALT) || defined(DECK)
      world = p;
    #endif
    #ifdef VEHICLE
      z += max(0.0, aRoad.x + p.x * aRoad.y);
      p = aPose.xy + mat2(aPose.z, aPose.w, -aPose.w, aPose.z) * p;
      if (aPaint.r > 0.6 && aPaint.g > 0.6 && aPaint.b > 0.6) paint *= aTint;
    #endif
    p += uShadow * z * vec2(0.61, 0.35);
    vec3 screen = m * vec3(p, 1.0);
    screen.y -= (1.0 - uShadow) * z * sqrt(max(0.0, zoom * zoom - down * down));
    float depth = mix(-z / 512.0, 0.9, uShadow);
    #ifdef ASPHALT
      // Coat overlapping tapers just once, behind all cast shadows.
      depth = 0.96;
    #endif
    #ifdef GHOST
      // Even a refused plan must show through a building in its way.
      depth -= 0.5;
    #endif
    gl_Position = vec4((uProjectionMatrix * screen).xy, depth, 1.0);
    windows = aWindows;
  }
`;

// One rectangle per wall even for a tower. Fade the window grid at a
// distance so small windows don't flicker during a turn.
const fragment = `
  precision highp float;
  uniform mediump float uShadow;
  in vec3 paint;
  in vec3 windows;
  in float zoom;
  #if defined(ASPHALT) || defined(DECK)
    in highp vec2 world;
    ${asphaltShader}
  #endif
  void main() {
    if (uShadow > 0.0) {
      gl_FragColor = vec4(0.033, 0.045, 0.084, 0.22);
      return;
    }
    vec3 colour = paint;
    #ifdef ASPHALT
      gl_FragColor = asphalt(world, windows, paint, zoom);
      return;
    #endif
    #ifdef DECK
      if (windows.z <= -2.) {
        vec4 coat = asphalt(world, windows, paint, zoom);
        gl_FragColor = vec4(coat.rgb + paint * (1. - coat.a), 1.);
        return;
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
    #ifdef GHOST
      gl_FragColor = vec4(colour * 0.68, 0.68);
    #else
      gl_FragColor = vec4(colour, 1.0);
    #endif
  }
`;

export class Faces {
  vertices: number[] = [];
  indices: number[] = [];
  paint: number[] = [];
  windows: number[] = [];

  face(colour: number, points: Vertex[], columns = 0, rows = 0, style = 0, start = 0) {
    const first = this.vertices.length / 3;
    for (let i = 0; i < points.length; i++) {
      this.vertices.push(...points[i]);
      this.paint.push((colour >> 16) / 255, ((colour >> 8) & 255) / 255, (colour & 255) / 255);
      this.windows.push(i === 1 || i === 2 ? columns : start, i >= 2 ? rows : 0, style);
      if (i >= 2) this.indices.push(first, first + i - 1, first + i);
    }
  }

  /** Connect two clockwise outlines, lit from the north west. */
  sides(base: Vertex[], top: Vertex[], colour: number, floors = 0, glass = false) {
    base.forEach((a, i) => {
      const j = (i + 1) % base.length, b = base[j];
      const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
      const shade = 0.22 + 0.15 * (b[0] - a[0] + a[1] - b[1]) / length;
      this.face(mix(colour, INK, shade), [a, b, top[j], top[i]],
        Math.max(1, Math.round(length / 3.5)), floors, floors ? glass ? 2 : 1 : 0);
    });
  }

  block(base: Vertex[], height: number, colour: number, roof = colour) {
    const top = base.map(([x, y, z]): Vertex => [x, y, z + height]);
    this.sides(base, top, colour);
    this.face(roof, top);
  }
}

/** Geometry only changes on an edit. Turning the camera moves the existing
 *  vertices on the GPU, with depth testing shared across all solid layers. */
export class Solids extends Container {
  protected geometry?: Geometry;
  private shaders: Shader[];
  constructor(kind: 'static' | 'vehicle' | 'ghost' | 'asphalt' | 'deck' = 'static') {
    super();
    const flags = kind === 'static' ? '' : '#define ' + kind.toUpperCase() + '\n';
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
    this.geometry = undefined;
    this.vertices = new Float32Array(faces.vertices);
    this.indices = new Uint32Array(faces.indices);
    if (!this.indices.length) return;
    const geometry = new Geometry({
      attributes: {
        aPosition: { buffer: this.vertices, format: 'float32x3' },
        aPaint: { buffer: new Float32Array(faces.paint), format: 'float32x3' },
        aWindows: { buffer: new Float32Array(faces.windows), format: 'float32x3' },
      },
      indexBuffer: this.indices,
    });
    const state = new State();
    state.depthTest = true;
    this.geometry = geometry;
    for (const shader of this.shaders) this.addChild(new Mesh({ geometry, shader, state, eventMode: 'none' }));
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
