import { Container, Graphics, Text, type TextOptions } from 'pixi.js';

/** Keep the number and its backing circle upright and the same size on
 *  screen while the point they mark follows the ground. */
export function mapBadge(map: Container, options: TextOptions) {
  const badge = new Container();
  const circle = badge.addChild(new Graphics());
  const label = badge.addChild(new Text({ ...options, anchor: 0.5 }));
  upright(map, badge);
  return { badge, circle, label };
}

export function upright(map: Container, badge: Container) {
  badge.onRender = () => {
    const pixel = 1 / map.scale.x;
    badge.rotation = -map.rotation;
    badge.scale.set(pixel, pixel / map.parent!.scale.y);
  };
}
