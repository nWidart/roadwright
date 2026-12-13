// The vehicles on the road: passenger cars (4.5 m), delivery vans (6.5 m),
// heavy freight trucks (10.5 m) and buses (10 m).

import { Container, Graphics, Rectangle, Sprite, Texture, type Renderer } from 'pixi.js';
import type { Bounds } from './camera';
import { CARS, INK } from '../theme';

const CAR_WIDTH = 1.9;
const VAN_LENGTH = 6.5;
const VAN_WIDTH = 2.15;
const TRUCK_LENGTH = 10.5;
const TRUCK_WIDTH = 2.35;

/** Pixels per metre of the vehicle textures. */
const SHARPNESS = 14;
/** Zoom, in pixels per metre, from which vehicles draw with detail. */
const DETAIL_ZOOM = 2.0;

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
  private sprites: Sprite[] = [];
  private carTex: Texture;
  private vanTex: Texture;
  private truckTex: Texture;
  private busTex: Texture;

  constructor(
    renderer: Renderer,
    /** Length of a passenger car, m. */
    private length: number,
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
    this.carTex = vehicleTexture(renderer, car);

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
    this.vanTex = vehicleTexture(renderer, van);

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
    this.truckTex = vehicleTexture(renderer, truck);

    const bus = new Graphics()
      .roundRect(0, 0, 10, 2.4, 0.4).fill(INK)
      .roundRect(0.16, 0.16, 9.68, 2.08, 0.3).fill(0x10b6ae)
      .rect(8.7, 0.3, 0.8, 1.8).fill(INK)
      .roundRect(1, 0.48, 7, 1.44, 0.2).fill(0xfffdf5)
      .rect(2, 0.7, 1.2, 1).fill(0x97abb8)
      .rect(5.5, 0.7, 1.2, 1).fill(0x97abb8);
    this.busTex = vehicleTexture(renderer, bus);
  }

  /** Draws `count` vehicles from `frame` (9 floats per vehicle: x, y, prevX,
   *  prevY, heading, pace, paintId, height, vehicleClass). */
  draw(
    frame: Float32Array,
    count: number,
    floats: number,
    blend: number,
    zoom: number,
    layerAt: (height: number) => Container = () => this.layer,
    view?: Bounds,
  ) {
    const { sprites } = this;
    const detailed = zoom >= DETAIL_ZOOM;
    // Positions refer to the front bumper. Include a whole truck at the edge.
    const margin = TRUCK_LENGTH + TRUCK_WIDTH;
    let used = 0;
    for (let base = 0; base < count * floats; base += floats) {
      const lastX = frame[base + 2];
      const lastY = frame[base + 3];
      const x = lastX + (frame[base] - lastX) * blend;
      const y = lastY + (frame[base + 1] - lastY) * blend;
      if (view && (x < view.left - margin || x > view.right + margin ||
                   y < view.top - margin || y > view.bottom + margin)) continue;
      if (used === sprites.length) {
        const sprite = new Sprite(Texture.WHITE);
        sprite.anchor.set(1, 0.5);
        sprites.push(sprite);
      }
      const sprite = sprites[used++];
      sprite.visible = true;
      const heading = frame[base + 4];
      const paint = frame[base + 6];
      const height = frame[base + 7];
      const cls = floats >= 9 ? Math.round(frame[base + 8]) : 0;

      const home = layerAt(height);
      if (sprite.parent !== home) home.addChild(sprite);

      const len = cls === 3 ? 10 : cls === 2 ? TRUCK_LENGTH : cls === 1 ? VAN_LENGTH : this.length;
      const wid = cls === 3 ? 2.4 : cls === 2 ? TRUCK_WIDTH : cls === 1 ? VAN_WIDTH : CAR_WIDTH;
      const tex = detailed ? (cls === 3 ? this.busTex : cls === 2 ? this.truckTex : cls === 1 ? this.vanTex : this.carTex) : Texture.WHITE;
      if (sprite.texture !== tex || sprite.width !== len) {
        sprite.texture = tex;
        sprite.setSize(len, wid);
      }
      sprite.position.set(x, y);
      sprite.rotation = heading;
      if (cls === 3) {
        sprite.tint = detailed ? 0xffffff : 0x00867c;
      } else if (cls === 2) {
        sprite.tint = TRUCK_COLORS[paint % TRUCK_COLORS.length];
      } else if (cls === 1) {
        sprite.tint = VAN_COLORS[paint % VAN_COLORS.length];
      } else {
        sprite.tint = CARS[paint % CARS.length];
      }
    }
    for (let i = used; i < sprites.length && sprites[i].visible; i++) sprites[i].visible = false;
  }
}
