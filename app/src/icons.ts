// Pictures for the buttons of the options strip: each road as a short
// stretch of itself seen from above, and each building as it is drawn on the
// map.

import { Container, Graphics, Rectangle, type Renderer } from 'pixi.js';
import { drawBuildings, type Model } from './map/buildings';
import { INK, SHOULDER_SHADE, hex, roadColour } from './theme';

const SVG = 'http://www.w3.org/2000/svg';
/** The side of an icon, in the units of its drawing. */
const SIDE = 32;
/** How wide a lane is in a road icon. */
const LANE = 4.6;

export function svgElement(name: string, attributes: Record<string, string | number>): SVGElement {
  const element = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, String(value));
  return element;
}

/** An icon drawn in SVG, `SIDE` square. */
export function svgIcon(...parts: SVGElement[]): SVGSVGElement {
  const svg = svgElement('svg', { viewBox: `0 0 ${SIDE} ${SIDE}`, 'aria-hidden': 'true' }) as SVGSVGElement;
  svg.append(...parts);
  return svg;
}

/** An icon from SVG shapes, each a tag and its attributes. */
export const shapeIcon = (...shapes: [string, Record<string, string | number>][]) =>
  svgIcon(...shapes.map(([tag, attributes]) => svgElement(tag, attributes)));

/** A road running from the bottom of the icon to the top, in its colour on
 *  the map: wider with more lanes, and an arrow along each lane the way
 *  traffic drives it, on the right. `speed` is in km/h. */
export function roadIcon(forward: number, backward: number, speed: number): SVGSVGElement {
  const lanes = forward + backward;
  const left = (SIDE - Math.max(2, lanes) * LANE) / 2;
  const right = SIDE - left;
  const surface = roadColour(speed / 3.6);
  const ink = hex(INK);
  const parts = [
    svgElement('rect', { x: left, y: 0, width: right - left, height: SIDE, fill: hex(surface), stroke: 'none' }),
    svgElement('path', { d: `M${left} 0V${SIDE}M${right} 0V${SIDE}`, stroke: ink, 'stroke-width': 1.6 }),
  ];
  if (lanes === 1) {
    parts.push(svgElement('rect', {
      x: left, y: 0, width: LANE, height: SIDE, fill: ink, 'fill-opacity': SHOULDER_SHADE, stroke: 'none',
    }));
  }
  for (let lane = 1; lane < lanes; lane++) {
    const x = left + lane * LANE;
    // A solid line between the two ways, dashes between lanes going the
    // same way.
    const between = lane === backward;
    parts.push(
      svgElement('path', {
        d: `M${x} 0V${SIDE}`,
        stroke: ink,
        'stroke-width': between ? 1 : 0.8,
        'stroke-opacity': between ? 0.6 : 0.4,
        'stroke-dasharray': between ? 'none' : '3 2.5',
        'stroke-linecap': 'butt',
      }),
    );
  }
  for (let lane = 0; lane < lanes; lane++) {
    const x = right - (lanes - lane - 0.5) * LANE;
    // The lanes on the left come back down.
    const way = lane < backward ? -1 : 1;
    const y = (along: number) => SIDE / 2 - way * along;
    const points = [
      [-0.7, -7],
      [-0.7, 2.5],
      [-1.9, 2.5],
      [0, 7],
      [1.9, 2.5],
      [0.7, 2.5],
      [0.7, -7],
    ].map(([across, along]) => `${x + across},${y(along)}`);
    parts.push(svgElement('polygon', { points: points.join(' '), fill: ink, 'fill-opacity': 0.7, stroke: 'none' }));
  }
  return svgIcon(...parts);
}

/** Each model of building drawn once, as on the map, the road below it. The
 *  smallest are drawn a little smaller than the rest, to give a sense of
 *  size. */
export function buildingIcons(renderer: Renderer, catalogue: Model[], pavement: number): HTMLCanvasElement[] {
  return catalogue.map(({ width, depth }, model) => {
    const drives = new Graphics();
    const layer = new Graphics();
    drawBuildings(drives, layer, new Float32Array([0, 0, Math.PI / 2, model, width, depth]), catalogue, pavement);
    const scene = new Container();
    scene.addChild(drives, layer);
    const half = Math.max(width, depth, 14) / 2 + 1.5;
    const canvas = renderer.extract.canvas({
      target: scene,
      frame: new Rectangle(-half, -half, 2 * half, 2 * half),
      resolution: (4 * SIDE) / (2 * half),
      clearColor: [0, 0, 0, 0],
      antialias: true,
    }) as HTMLCanvasElement;
    canvas.setAttribute('aria-hidden', 'true');
    scene.destroy({ children: true });
    return canvas;
  });
}

/** A line icon in the ink of its button, from SVG path data. */
export function lineIcon(path: string, fill = 'none'): SVGSVGElement {
  // A style, not an attribute, so that the fill can be a CSS variable.
  return svgIcon(svgElement('path', { d: path, style: `fill: ${fill}` }));
}

/** The four kinds of building: Residential, Commercial, Office, Production. */
export const KIND_ICONS = [
  { color: 'var(--homes)', path: 'M5 15 16 6l11 9v12H5z M13 27v-7h6v7' },
  { color: 'var(--leisure)', path: 'M4 13h24l-2-6H6z M6 13v14h20V13 M12 27v-7h8v7' },
  { color: 'var(--work)', path: 'M8 27V6h16v21z M12 10h2v2h-2z M18 10h2v2h-2z M12 15h2v2h-2z M18 15h2v2h-2z M12 20h2v2h-2z M18 20h2v2h-2z' },
  { color: '#d9753b', path: 'M4 27V14l7 4v-4l7 4v-4l7 4V6h3v21z' },
];
