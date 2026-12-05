// The cars: one sprite each, painted in a colour that stays with the car.

import { Container, Graphics, Sprite, Texture, type Renderer } from 'pixi.js';
import { CARS, INK } from './theme';

/** Drawn width of a car, m. */
const CAR_WIDTH = 1.9;
/** Pixels per metre of the picture of a car. */
const SHARPNESS = 14;
/** Zoom, in pixels per metre, from which cars are drawn with their windows.
 *  Further out a car is a few pixels and a plain block reads better. */
const DETAIL_ZOOM = 2.5;

export class Cars {
  readonly layer = new Container();
  private sprites: Sprite[] = [];
  private detailed: Texture;

  constructor(
    renderer: Renderer,
    /** Length of a car, m. */
    private length: number,
  ) {
    const width = CAR_WIDTH;
    const edge = 0.2;
    const car = new Graphics()
      .roundRect(0, 0, length, width, 0.65)
      .fill(INK)
      .roundRect(edge, edge, length - 2 * edge, width - 2 * edge, 0.5)
      .fill(0xffffff)
      // Windscreen, towards the front, and the smaller back window.
      .roundRect(length * 0.56, 0.36, length * 0.17, width - 0.72, 0.2)
      .fill({ color: INK, alpha: 0.8 })
      .roundRect(length * 0.14, 0.42, length * 0.1, width - 0.84, 0.16)
      .fill({ color: INK, alpha: 0.8 });
    this.detailed = renderer.generateTexture({ target: car, resolution: SHARPNESS, antialias: true });
    car.destroy();
  }

  /** Draws `count` cars from `frame`, which has `floats` values for each:
   *  x, y, the x, y of the step before, heading, pace, a number to pick
   *  the paint by and how high it is. Each is drawn `blend` of the way from
   *  the step before, in the layer that `layerAt` gives for its height. */
  draw(
    frame: Float32Array,
    count: number,
    floats: number,
    blend: number,
    zoom: number,
    layerAt: (height: number) => Container = () => this.layer,
  ) {
    const { sprites, layer } = this;
    while (sprites.length < count) {
      const car = new Sprite(Texture.WHITE);
      // The simulation tracks the front bumper, so pin the sprite there.
      car.anchor.set(1, 0.5);
      layer.addChild(car);
      sprites.push(car);
    }
    const texture = zoom >= DETAIL_ZOOM ? this.detailed : Texture.WHITE;
    sprites.forEach((car, index) => {
      car.visible = index < count;
      if (!car.visible) return;
      const [x, y, lastX, lastY, heading, , paint, height] = frame.subarray(index * floats);
      const home = layerAt(height);
      if (car.parent !== home) home.addChild(car);
      if (car.texture !== texture) {
        car.texture = texture;
        car.setSize(this.length, CAR_WIDTH);
      }
      car.position.set(lastX + (x - lastX) * blend, lastY + (y - lastY) * blend);
      car.rotation = heading;
      car.tint = CARS[paint % CARS.length];
    });
  }
}
