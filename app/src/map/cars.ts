// The vehicles on the road: passenger cars (4.5 m), delivery vans (6.5 m),
// heavy freight trucks (10.5 m) and buses (10 m).

import { Container, Graphics, Rectangle, Sprite, Texture, type Renderer } from 'pixi.js';
import type { ParkedVehicle } from './parking';
import { Fleet } from './vehicles';
import type { Bounds } from './camera';
import type { Projection } from './projection';
import { CARS, INK } from '../theme';

const CAR_WIDTH = 1.9;
const VAN_LENGTH = 6.5;
const VAN_WIDTH = 2.15;
const TRUCK_LENGTH = 10.5;
const TRUCK_WIDTH = 2.35;

/** Pixels per metre of the vehicle textures. */
const SHARPNESS = 14;
/** Zoom, in pixels per metre, from which vehicles draw with detail. */
export const DETAIL_ZOOM = 2.0;

const VAN_COLORS = [0xf4f7fb, 0xe8f4f8, 0xfff3d6, 0xe3f6e8];
const TRUCK_COLORS = [0xe89b3c, 0xd96b43, 0x7b8ea8, 0xc7a354, 0x5c9ead];

// Pixi rounds the frame down before applying the texture resolution.
// Work in pixels so a 1.9 m car keeps both sides of its outline.
function vehicleTexture(renderer: Renderer, body: Graphics): Texture {
  const target = new Container();
  target.addChild(body);
  body.scale.set(SHARPNESS);
  const { width, height } = target.getLocalBounds();
  const frame = new Rectangle(0, 0, Math.ceil(width), Math.ceil(height));
  const texture = renderer.generateTexture({ target, frame, resolution: 1, antialias: true });
  target.destroy({ children: true });
  return texture;
}

export class Cars {
  readonly layer = new Container();
  private fleets = new Map<Container, Fleet[]>();
  private sprites: Sprite[] = [];
  private readonly models: { length: number; width: number; texture: Texture; colours: number[] }[];

  constructor(
    renderer: Renderer,
    /** Length of a passenger car, m. */
    length: number,
  ) {
    const edge = 0.2;

    // Passenger car
    const car = new Graphics()
      .roundRect(0, 0, length, CAR_WIDTH, 0.65)
      .fill(INK)
      .roundRect(edge, edge, length - 2 * edge, CAR_WIDTH - 2 * edge, 0.5)
      .fill(0xffffff)
      .roundRect(length * 0.56, 0.36, length * 0.17, CAR_WIDTH - 0.72, 0.2)
      .fill({ color: INK, alpha: 0.8 })
      .roundRect(length * 0.14, 0.42, length * 0.1, CAR_WIDTH - 0.84, 0.16)
      .fill({ color: INK, alpha: 0.8 });

    // Delivery van: cargo box + forward cab
    const van = new Graphics()
      .roundRect(0, 0, VAN_LENGTH, VAN_WIDTH, 0.5)
      .fill(INK)
      .roundRect(edge, edge, VAN_LENGTH - 2 * edge, VAN_WIDTH - 2 * edge, 0.35)
      .fill(0xffffff)
      .rect(VAN_LENGTH * 0.7, edge, 0.18, VAN_WIDTH - 2 * edge)
      .fill({ color: INK, alpha: 0.35 })
      .roundRect(VAN_LENGTH * 0.76, 0.36, VAN_LENGTH * 0.14, VAN_WIDTH - 0.72, 0.18)
      .fill({ color: INK, alpha: 0.85 });

    // Heavy freight truck: long trailer + hitch gap + forward cab
    const cabStart = TRUCK_LENGTH * 0.73;
    const trailerEnd = TRUCK_LENGTH * 0.69;
    const truck = new Graphics()
      // Trailer
      .roundRect(0, 0, trailerEnd, TRUCK_WIDTH, 0.35)
      .fill(INK)
      .roundRect(edge, edge, trailerEnd - 2 * edge, TRUCK_WIDTH - 2 * edge, 0.22)
      .fill(0xffffff)
      .rect(0.9, 0.35, trailerEnd - 1.8, 0.16)
      .fill({ color: INK, alpha: 0.18 })
      .rect(0.9, TRUCK_WIDTH - 0.51, trailerEnd - 1.8, 0.16)
      .fill({ color: INK, alpha: 0.18 })
      // Coupling bar
      .rect(trailerEnd - 0.1, TRUCK_WIDTH * 0.36, cabStart - trailerEnd + 0.2, TRUCK_WIDTH * 0.28)
      .fill(INK)
      // Cab
      .roundRect(cabStart, 0.08, TRUCK_LENGTH - cabStart, TRUCK_WIDTH - 0.16, 0.45)
      .fill(INK)
      .roundRect(cabStart + edge, 0.08 + edge, TRUCK_LENGTH - cabStart - 2 * edge, TRUCK_WIDTH - 0.16 - 2 * edge, 0.3)
      .fill(0xeef2f7)
      .roundRect(TRUCK_LENGTH * 0.85, 0.38, TRUCK_LENGTH * 0.1, TRUCK_WIDTH - 0.76, 0.16)
      .fill({ color: INK, alpha: 0.85 });

    const bus = new Graphics()
      .roundRect(0, 0, 10, 2.4, 0.4).fill(INK)
      .roundRect(0.16, 0.16, 9.68, 2.08, 0.3).fill(0x10b6ae)
      .rect(8.7, 0.3, 0.8, 1.8).fill(INK)
      .roundRect(1, 0.48, 7, 1.44, 0.2).fill(0xfffdf5)
      .rect(2, 0.7, 1.2, 1).fill(0x97abb8)
      .rect(5.5, 0.7, 1.2, 1).fill(0x97abb8);
    // Both renderers use the same dimensions and paint for each class.
    this.models = [
      { length, width: CAR_WIDTH, texture: vehicleTexture(renderer, car), colours: CARS },
      { length: VAN_LENGTH, width: VAN_WIDTH, texture: vehicleTexture(renderer, van), colours: VAN_COLORS },
      { length: TRUCK_LENGTH, width: TRUCK_WIDTH, texture: vehicleTexture(renderer, truck), colours: TRUCK_COLORS },
      { length: 10, width: 2.4, texture: vehicleTexture(renderer, bus), colours: [0xffffff] },
    ];
  }

  busAt(ground: [number, number], view: Projection) {
    if (!view.tilted) return;
    return this.fleets.get(this.layer)?.[3]?.busAt(ground, view, this.models[3].length);
  }

  /** Interpolate the whole pose between simulation steps. The camera
   *  follows the same fraction of the step in Sim.marks_at. */
  draw(
    frame: Float32Array,
    count: number,
    floats: number,
    blend: number,
    zoom: number,
    layerAt: (height: number) => Container = () => this.layer,
    view?: Bounds,
    tilted = false,
    levelHeight = 0,
    parked: ParkedVehicle[] = [],
  ) {
    const { sprites } = this;
    const detailed = zoom >= DETAIL_ZOOM;
    const curve = blend * (1 - blend);
    // Positions refer to the front bumper. Include a whole truck at the edge.
    const margin = TRUCK_LENGTH + TRUCK_WIDTH + 5 * levelHeight;
    let used = 0;
    const draw = (x: number, y: number, heading: number, cls: number, paint: number, height: number, grade: number) => {
      const home = layerAt(height);
      const { length, width, texture, colours } = this.models[cls] ?? this.models[0];
      const tint = cls === 3 && !detailed ? 0x00867c : colours[paint % colours.length];
      if (tilted && (detailed || height * levelHeight > 0)) {
        let fleet = this.fleets.get(home);
        if (!fleet) this.fleets.set(home, fleet = []);
        fleet[cls] ??= home.addChild(new Fleet(cls, length, width));
        fleet[cls].vehicle(x, y, heading, tint, height * levelHeight, grade * levelHeight);
        return;
      }
      if (used === sprites.length) {
        const sprite = new Sprite(Texture.WHITE);
        sprite.anchor.set(1, 0.5);
        sprites.push(sprite);
      }
      const sprite = sprites[used++];
      sprite.visible = true;
      if (sprite.parent !== home) home.addChild(sprite);
      const tex = detailed ? texture : Texture.WHITE;
      if (sprite.texture !== tex || sprite.width !== length) {
        sprite.texture = tex;
        sprite.setSize(length, width);
      }
      sprite.position.set(x, y);
      sprite.rotation = heading;
      sprite.tint = tint;
    };
    for (let base = 0; base < count * floats; base += floats) {
      const lastX = frame[base + 2];
      const lastY = frame[base + 3];
      const x = lastX + (frame[base] - lastX) * blend + frame[base + 11] * curve;
      const y = lastY + (frame[base + 1] - lastY) * blend + frame[base + 12] * curve;
      if (view && (x < view.left - margin || x > view.right + margin ||
                   y < view.top - margin || y > view.bottom + margin)) continue;
      const previous = frame[base + 9];
      let turn = frame[base + 4] - previous;
      if (turn > Math.PI) turn -= 2 * Math.PI;
      if (turn < -Math.PI) turn += 2 * Math.PI;
      const heading = previous + turn * blend;
      const paint = frame[base + 6];
      const lastHeight = frame[base + 10];
      const rise = frame[base + 7] - lastHeight;
      const height = lastHeight + rise * blend;
      const cls = frame[base + 8];

      draw(x, y, heading, cls, paint, height, frame[base + 13]);
    }
    for (const car of parked) draw(car.x, car.y, car.heading, car.cls, car.paint, 0, 0);
    for (const fleet of this.fleets.values()) fleet.forEach(group => group.draw());
    for (let i = used; i < sprites.length && sprites[i].visible; i++) sprites[i].visible = false;
  }
}
