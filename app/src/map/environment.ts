import { Sprite, Texture } from 'pixi.js';
import { model_key, type Sim } from '../pkg/sim_wasm.js';
import { tuningFiles } from '../tuning';
import type { Bounds } from './camera';
import { AIR_CAP, NOISE_CAP, field, spread } from './environment-field';
import type { Layer } from './overlay-bands';

const SIZE = 384;
const empty = new Float32Array();
const models = tuningFiles.buildings.models;

export function potential(model: number) {
  return models[model_key(model) as keyof typeof models];
}

type Proposal = { x: number; y: number; model: number; moving?: [number, number] };

class Surface {
  baseAir = new Float32Array(SIZE * SIZE);
  baseNoise = new Float32Array(SIZE * SIZE);
  air = new Float32Array(SIZE * SIZE);
  noise = new Float32Array(SIZE * SIZE);
  pixels = new ImageData(SIZE, SIZE);
  canvas = document.createElement('canvas');
  texture: Texture;

  constructor() {
    this.canvas.width = this.canvas.height = SIZE;
    this.texture = Texture.from(this.canvas);
  }

  paint(mode: 'air' | 'noise' | 'both') {
    const { data } = this.pixels;
    for (let i = 0; i < this.air.length; i++) {
      const air = mode === 'noise' ? 0 : this.air[i];
      const noise = mode === 'air' ? 0 : this.noise[i];
      const total = air + noise;
      if (!total) {
        data[i * 4 + 3] = 0;
        continue;
      }
      // Air goes from amber to red, noise from lilac to violet.
      const warm = air / total;
      const level = Math.min(1, air / AIR_CAP + noise / NOISE_CAP);
      data[i * 4] = 195 - 81 * level + warm * (60 + 81 * level);
      data[i * 4 + 1] = (133 + 54 * warm) * (1 - level) + 22;
      data[i * 4 + 2] = 255 - warm * 215;
      data[i * 4 + 3] = 176 * Math.sqrt(level);
    }
    this.canvas.getContext('2d')!.putImageData(this.pixels, 0, 0);
    this.texture.source.update();
  }
}

/** A padded patch of ground moves with the map. Only resample when the
 * camera leaves it, the sources change, or the proposal moves. */
export class Environment {
  layer = new Sprite();
  proposal?: Proposal;
  private surface?: Surface;
  private sources: Float32Array = empty;
  private roads: Float32Array = empty;
  private hasAir = false;
  private hasNoise = false;
  private edit = -1;
  private time = -1;
  private step = 0;
  private key = '';
  private background = '';

  constructor(private sim: Sim) {
    this.layer.visible = false;
  }

  private read() {
    const edit = this.sim.edit_revision(), time = this.sim.time();
    if (edit === this.edit && time === this.time) return;
    this.edit = edit;
    this.time = time;
    this.sources = this.sim.environment_sources();
    this.hasAir = this.sources.some((v, i) => i % 6 === 2 && v > 0);
    this.hasNoise = this.sources.some((v, i) => i % 6 === 4 && v > 0);
    this.roads = empty;
    this.background = this.key = '';
  }

  hasSources(mode: 'air' | 'noise') {
    return mode === 'air' ? this.hasAir : this.hasNoise || this.roads.length > 0;
  }

  detail([x, y]: [number, number]) {
    if (this.edit !== this.sim.edit_revision() || Math.abs(this.time - this.sim.time()) >= 2) this.read();
    for (let i = 0; i < this.sources.length; i += 6) {
      if (this.sources[i] !== Math.fround(x) || this.sources[i + 1] !== Math.fround(y)) continue;
      const [, , air, reach, noise, radius] = this.sources.subarray(i, i + 6);
      return [reach && `Air ${Math.round(air * 100)}% · ${Math.round(reach)} m`,
        radius && `Noise ${Math.round(noise * 100)}% · ${Math.round(radius)} m`].filter(Boolean).join(' / ');
    }
  }

  refresh(overlay: Layer | 'none', filter: number, bounds: Bounds, frames: number) {
    const p = this.proposal;
    const selected = overlay === 'air' || overlay === 'noise';
    if ((!p && (!selected || filter >= 0)) || !this.sim.generated_play()) {
      this.layer.visible = false;
      this.background = this.key = '';
      return;
    }
    const mode = selected ? overlay : 'both';
    if (!this.layer.visible || frames % 60 === 0 || this.edit !== this.sim.edit_revision()) this.read();
    if (mode !== 'air' && this.roads === empty) this.roads = this.sim.environment_roads();
    const span = Math.max(bounds.right - bounds.left, bounds.bottom - bounds.top);
    const layer = this.layer;
    if (bounds.left < layer.x || bounds.top < layer.y || bounds.right > layer.x + SIZE * this.step ||
        bounds.bottom > layer.y + SIZE * this.step || span < SIZE * this.step * 0.6) {
      this.step = span * 1.25 / SIZE;
      layer.position.set((bounds.left + bounds.right - SIZE * this.step) / 2,
        (bounds.top + bounds.bottom - SIZE * this.step) / 2);
      layer.scale.set(this.step);
      this.background = this.key = '';
    }
    const key = p ? [mode, p.model, p.x, p.y, p.moving].join('/') : mode;
    if (this.key === key) return;
    this.key = key;
    const surface = this.surface ??= new Surface();
    const { air, noise } = surface;
    const background = mode + '/' + p?.moving;
    if (this.background !== background) {
      field(surface.baseAir, surface.baseNoise, SIZE, layer.x, layer.y, this.step, this.sources,
        mode === 'air' ? empty : this.roads, p?.moving);
      this.background = background;
    }
    air.set(surface.baseAir);
    noise.set(surface.baseNoise);
    if (p) {
      const spec = potential(p.model);
      if (spec) {
        const x = (p.x - layer.x) / this.step - 0.5, y = (p.y - layer.y) / this.step - 0.5;
        spread(air, SIZE, x, y, spec.air[0], spec.air[1] / this.step, AIR_CAP);
        spread(noise, SIZE, x, y, spec.noise[0], spec.noise[1] / this.step, NOISE_CAP);
      }
    }
    surface.paint(mode);
    layer.texture = surface.texture;
    layer.visible = true;
  }
}
