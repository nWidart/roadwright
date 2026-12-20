import town from 'virtual:alderhaven';
import { path } from './paths.js';
import { drawTraffic } from './traffic.js';

const roads = town.roads.map(([speed, width, points]) => ({ speed, width, ...path(points) }));
const heights = [7, 12, 22, 10, 14, 9, 24, 44, 12, 15, 12, 14, 8, 7, 10, 14];

// Repeat the same windows, street lights and car colours through a camera move.
function random(seed) {
  return () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
}

function layer(id, width, height) {
  const canvas = document.getElementById(id);
  const ratio = Math.min(devicePixelRatio, 2, 2200 / width);
  const w = Math.round(width * ratio), h = Math.round(height * ratio);
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  const ctx = canvas.getContext('2d');
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  ctx.clearRect(0, 0, width, height);
  ctx.lineCap = ctx.lineJoin = 'round';
  return ctx;
}

function polygon(ctx, points, color) {
  ctx.fillStyle = color;
  ctx.beginPath();
  for (const [x, y] of points) ctx.lineTo(x, y);
  ctx.closePath();
  ctx.fill();
}

function stroke(ctx, a, b, color, size) {
  ctx.strokeStyle = color;
  ctx.lineWidth = size;
  ctx.beginPath();
  ctx.moveTo(a[0], a[1]);
  ctx.lineTo(b[0], b[1]);
  ctx.stroke();
}

function light(ctx, x, y, radius, color) {
  const glow = ctx.createRadialGradient(x, y, 0, x, y, radius);
  glow.addColorStop(0, color);
  glow.addColorStop(1, 'transparent');
  ctx.fillStyle = glow;
  ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
}

function rectangle(x, y, angle, dx, dy) {
  const c = Math.cos(angle), s = Math.sin(angle);
  return [
    [x - dx*c - dy*s, y - dx*s + dy*c], [x + dx*c - dy*s, y + dx*s + dy*c],
    [x + dx*c + dy*s, y + dx*s - dy*c], [x - dx*c + dy*s, y - dx*s - dy*c],
  ];
}

function segments(points, { project, width, height }) {
  const lines = [];
  let a = project(points[0], points[1]);
  for (let i = 2; i < points.length; i += 2) {
    const b = project(points[i], points[i + 1]);
    if (a[2] > 0 && b[2] > 0 && Math.min(a[0], b[0]) < width + 85 && Math.min(a[1], b[1]) < height + 85 &&
      Math.max(a[1], b[1]) > -85 && Math.max(a[0], b[0]) > -85) {
      lines.push([a, b, (a[2] + b[2]) / 2]);
    }
    a = b;
  }
  return lines;
}

function landscape(ctx, lens) {
  const { project, visible, width, height, scale } = lens;
  ctx.fillStyle = '#10344d';
  ctx.fillRect(0, 0, width, height);
  const fields = ['#1943526b', '#12354199', '#091d3760', '#2450445c', '#193d5e60', '#25495763'];
  for (let i = 0; i < 1450; i++) {
    const rand = random(3137 * i + 2);
    const x = (rand() - .5) * 7800, y = (rand() - .5) * 7800, size = 23 + rand() * 190;
    const point = project(x, y);
    if (!visible(point, size * point[2] * 2) || point[2] > scale * 4) continue;
    const corners = rectangle(x, y, 0, size, size * (.2 + .65 * rand()));
    polygon(ctx, corners.map(([a, b]) => project(a, b)), fields[Math.floor(rand() * fields.length)]);
  }
  for (const [riverWidth, points] of town.water) {
    if (!riverWidth) {
      const lake = [];
      for (let i = 0; i < points.length; i += 2) lake.push(project(points[i], points[i + 1]));
      if (lake.every(point => point[2] > 0)) polygon(ctx, lake, '#1579ad');
      continue;
    }
    const river = segments(points, lens);
    for (const [border, color] of [[17, '#22576a'], [6, '#49a1b5'], [4, '#31abcf'], [-5, '#208ecb']]) {
      for (const [a, b, size] of river) stroke(ctx, a, b, color, Math.max(1, (riverWidth + border) * size));
    }
  }
  const glow = ctx.createLinearGradient(0, 0, 0, height);
  glow.addColorStop(0, '#2c4667');
  glow.addColorStop(1, '#0e1e4100');
  ctx.fillStyle = glow;
  ctx.fillRect(0, 0, width, height);
}

function windows(ctx, left, right, tall, height, rand) {
  const wide = right[0] - left[0];
  const count = Math.max(1, Math.floor(wide / Math.max(2, left[2] * 4)));
  const levels = Math.max(1, Math.floor(height / 5));
  for (let row = 0; row < levels; row++) {
    for (let col = 0; col < count; col++) {
      const u = (col + .54) / count;
      const brightness = rand();
      if (brightness < .23) continue;
      const y = left[1] * (1 - u) + right[1] * u + tall * ((row + .45) / levels);
      ctx.fillStyle = brightness < .52 ? '#6da9c9' : brightness < .8 ? '#ffc579' : '#ffeb99';
      ctx.fillRect(left[0] + wide * u - wide / count * .25, y, Math.max(.7, wide / count * .5), Math.max(.7, tall / levels * .38));
    }
  }
}

function buildings(ctx, lens) {
  const { project, visible } = lens;
  const plots = town.plots.filter(([x, y]) => {
    const p = project(x, y);
    return visible(p, 60 * p[2]);
  }).sort((a, b) => project(a[0], a[1])[3] - project(b[0], b[1])[3]);

  for (const [x, y, angle, model, width, depth] of plots) {
    const rand = random(Math.round(x * 1571 + y * 8287));
    const height = (heights[model] ?? 15) * (.78 + rand() * .7);
    const d = depth * (.3 + rand() * .09), l = width * (.27 + rand() * .125);
    const roofs = model <= 1 ? ['#de785a', '#b75d57', '#dc845a'] : ['#58749c', '#8b8dad', '#7096b0', '#477f9f', '#92b0bc'];
    const color = roofs[Math.floor(rand() * roofs.length)];
    const corners = rectangle(x, y, angle, d, l);
    const base = corners.map(([a, b]) => project(a, b));
    const top = corners.map(([a, b]) => project(a, b, height));
    polygon(ctx, corners.map(([a, b]) => project(a + 3, b + 6)), '#0d1e39');
    for (let i = 0; i < 4; i++) {
      const j = (i + 1) % 4;
      if (base[i][0] > base[j][0]) continue;
      polygon(ctx, [base[i], base[j], top[j], top[i]], base[j][1] > base[i][1] ? '#344974' : '#233156');
      const tall = base[i][1] - top[i][1];
      if (top[j][0] - top[i][0] > 2 && tall > 2) windows(ctx, top[i], top[j], tall, height, rand);
    }
    polygon(ctx, top, color);
    if (model > 1 && base[0][2] > .22) {
      const ledge = rectangle(x, y, angle, d * .53, l * .57);
      polygon(ctx, ledge.map(([a, b]) => project(a, b, height)), '#344974');
      polygon(ctx, ledge.map(([a, b]) => project(a, b, height + 1.8)), '#587091');
    }
    if (base[0][2] > .38) {
      const door = project(x + Math.cos(angle) * (d + 3), y + Math.sin(angle) * (d + 3), 1);
      light(ctx, door[0], door[1], door[2] * 6, '#f8a95caa');
    }
  }
}

function pavement(ctx, streets) {
  // Paint all edges before filling carriageways so joins stay open.
  for (const { road, lines, bright } of streets) {
    for (const [a, b, size] of lines) {
      stroke(ctx, a, b, bright ? '#ffa13533' : '#f6ae5924', road.width * size * 1.6 + 2);
    }
  }
  for (const layer of ['edge', 'kerb', 'surface']) {
    for (const { road, lines, bright } of streets) {
      for (const [a, b, size] of lines) {
        const width = road.width * size;
        if (layer === 'edge') stroke(ctx, a, b, '#08132f', width + Math.max(1.3, 2 * size));
        if (layer === 'kerb') {
          const color = bright ? '#ffc458' : road.speed >= 50 ? '#f0ab6d' : '#7a92ab';
          stroke(ctx, a, b, color, Math.max(bright ? 1.5 : 1, width + .6 * size));
        }
        if (layer === 'surface') {
          const color = bright ? '#805062' : road.speed >= 50 ? '#465373' : '#344868';
          stroke(ctx, a, b, color, Math.max(.3, width * (bright ? .57 : .8)));
          if (width > 3.1) {
            ctx.setLineDash([2.4 * size, 3.8 * size]);
            stroke(ctx, a, b, '#ffecb6ab', Math.max(.45, .16 * size));
            ctx.setLineDash([]);
          }
        }
      }
    }
  }
}

function addLightsAndCars(ctx, lens, road, traffic) {
  const { speed, width, points, sample, length } = road;
  const fast = speed > 80;
  const rand = random(Math.abs(Math.round(points[0] * 9113 + points[1] * 3237)));
  for (let t = 0; t < length; t += fast ? 16 : 31) {
    const side = rand() < .5 ? 1 : -1;
    const [x, y] = sample(t, side * (width / 2 + 1));
    const point = lens.project(x, y);
    if (!lens.visible(point)) continue;
    const [u, v, size] = point;
    const tall = size * (lens.span < 380 ? 4 : 1.6);
    if (lens.span < 380) stroke(ctx, point, [u, v - tall], '#203357', 1.2);
    light(ctx, u, v - tall, Math.max(2, size * (fast ? 8 : 6)), fast ? '#ffaf3caa' : '#ffb35b66');
    ctx.fillStyle = fast ? '#fff5b4' : '#ffd89c';
    ctx.fillRect(u - size * .23, v - tall, Math.max(.8, size * .55), Math.max(.8, size * .55));
  }
  const count = Math.floor(length / (fast ? 21 : speed === 50 ? 41 : 64) + rand());
  const paints = ['#f58059', '#fff4cc', '#91c9ef', '#ffda4b', '#c4e6d3'];
  for (let i = 0; i < count; i++) {
    const direction = fast || points.length > 10 || rand() < .5 ? 1 : -1;
    traffic.push({
      road, offset: (i + .2 + rand() * .65) * length / count,
      rate: direction * (speed / 3.6) * (rand() * .45 + .65),
      paint: paints[Math.floor(rand() * paints.length)],
      lane: (fast && rand() < .5 ? -1 : direction) * width * .23,
    });
  }
}

// The east-west deck crosses above the other motorway.
function overpass(ctx, lens) {
  if (lens.span < 520) return;
  for (const y of [149.4, 167.4]) {
    const a = lens.project(-20, y), b = lens.project(77, y);
    const size = (a[2] + b[2]) / 2;
    stroke(ctx, a, b, '#09162d', 11 * size);
    stroke(ctx, a, b, '#ffc458', 7.4 * size);
    stroke(ctx, a, b, '#805062', 4 * size);
  }
}

// Only redraw streets and buildings when the viewpoint changes. Traffic runs
// on a transparent layer between them so a car can pass behind a building.
export function drawTown(lens) {
  const { width, height } = lens;
  const ground = layer('ground', width, height);
  const blocks = layer('blocks', width, height);
  const flow = layer('flow', width, height);
  landscape(ground, lens);
  const streets = [];
  for (const road of roads) {
    const lines = segments(road.points, lens);
    if (!lines.length) continue;
    const ramp = road.speed === 50 && road.width < 10 && road.points.length > 8;
    streets.push({ road, lines, bright: ramp || road.speed === 120 });
  }
  pavement(ground, streets.filter(({ road }) => road.speed !== 120));
  pavement(ground, streets.filter(({ road }) => road.speed === 120));
  overpass(ground, lens);
  const traffic = [];
  for (const { road } of streets) addLightsAndCars(ground, lens, road, traffic);
  buildings(blocks, lens);
  return time => drawTraffic(flow, lens, traffic, time);
}
