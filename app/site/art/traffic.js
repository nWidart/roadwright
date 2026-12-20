import { unit } from './camera.js';
import { path } from './paths.js';
import trips from './routes.json';

// Three illustrated journeys across the region, traced on the demo map.
const journeys = trips.map((points, index) => ({
  ...path(points),
  offset: [1750, 980, 2400][index],
  color: ['#ffd53d', '#ff8858', '#ffce46'][index],
}));

function highlights(ctx, { project, width, region }, time) {
  const size = Math.max(.8, Math.min(1.8, width / 720));
  ctx.save();
  ctx.lineCap = ctx.lineJoin = 'round';
  for (const { length, sample, points, offset, color } of journeys) {
    const tail = 520, end = (time * 108 + offset) % (length + tail);
    ctx.beginPath();
    for (let i = 0; i < points.length; i += 2) {
      const [x, y] = project(points[i], points[i + 1]);
      ctx.lineTo(x, y);
    }
    ctx.strokeStyle = color;
    ctx.globalAlpha = .6 * region;
    ctx.lineWidth = 1.2 * size;
    ctx.stroke();
    ctx.lineWidth = 2.65 * size;
    for (let i = 1; i <= 16; i++) {
      const t = end - tail + i * tail / 16;
      if (t < 0 || t > length) continue;
      const [x, y] = sample(t);
      const [lastX, lastY] = sample(Math.max(0, t - tail / 16));
      const [u, v] = project(lastX, lastY);
      const [a, b] = project(x, y);
      ctx.globalAlpha = .86 * region * i / 16;
      ctx.beginPath();
      ctx.moveTo(u, v);
      ctx.lineTo(a, b);
      ctx.stroke();
    }
    if (end > length) continue;
    const [x, y] = sample(end);
    const [u, v] = project(x, y);
    const r = 13 * size, halo = ctx.createRadialGradient(u, v, 0, u, v, r);
    halo.addColorStop(0, '#fff7cd');
    halo.addColorStop(.25, color);
    halo.addColorStop(1, '#ffb10000');
    ctx.globalAlpha = region * unit(Math.min(end, length - end) / 85);
    ctx.fillStyle = halo;
    ctx.fillRect(u - r, v - r, 2 * r, 2 * r);
  }
  ctx.restore();
}

function vehicle(ctx, size, paint, rate) {
  const length = Math.max(2.5, size * 4.5), width = Math.max(1.2, 1.9 * size);
  if (size > .8) {
    ctx.fillStyle = '#0c2036';
    ctx.fillRect(-length / 2 + 1, -width / 2 + 1, length, width);
    ctx.fillStyle = paint;
    ctx.fillRect(-length / 2, -width / 2, length, width);
    ctx.fillStyle = '#0b2b47';
    ctx.fillRect(-length * .26, -width * .41, length * .46, width * .82);
  } else {
    ctx.fillStyle = rate > 0 ? '#fff6bf' : '#ff7457';
    ctx.fillRect(-length / 2, -width / 2, length, width);
  }
  ctx.fillStyle = '#fffdd5';
  ctx.fillRect(length * .42, -width * .48, Math.max(1, size * .5), width * .91);
  ctx.fillStyle = '#ff5a37';
  ctx.fillRect(-length / 2, -width * .48, Math.max(.7, size * .38), width * .85);
}

export function drawTraffic(ctx, lens, traffic, time) {
  const { project, visible, width, height, region } = lens;
  ctx.clearRect(0, 0, width, height);
  if (region) highlights(ctx, lens, time);
  for (const { road, offset, rate, paint, lane } of traffic) {
    const { length, sample } = road;
    const t = ((offset + time * rate) % length + length) % length;
    const [x, y, dx, dy] = sample(t, lane);
    // The north-south carriageway passes under the centre of the cloverleaf.
    if (Math.abs(y - 158) < 17 && Math.abs(x - 28) < 18 && Math.abs(dx) < Math.abs(dy)) continue;
    const position = project(x, y);
    if (!visible(position)) continue;
    const [u, v, size] = position;
    const [aheadX, aheadY] = project(x + Math.sign(rate) * dx, y + Math.sign(rate) * dy);
    ctx.save();
    ctx.globalAlpha = unit(Math.min(t, length - t) / Math.min(length * .18, 5));
    ctx.translate(u, v);
    ctx.rotate(Math.atan2(aheadY - v, aheadX - u));
    vehicle(ctx, size, paint, rate);
    ctx.restore();
  }
}
