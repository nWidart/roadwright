// Fixed viewpoints on the same Alderhaven map. Distances are in metres.
export const views = {
  Street: { x: 818, y: -635, span: 220, angle: .46, tilt: .74, depth: 1.04 },
  Junction: { x: 28, y: 158, span: 665, angle: -.56, tilt: .74, depth: 1.04 },
  Region: { x: -750, y: 290, span: 3620, angle: -.58, tilt: .65, depth: 1.63 },
};

export const unit = n => Math.max(0, Math.min(n, 1));

// Pull back when crossing between two close-ups so the connecting roads stay visible.
export function between(from, to, elapsed) {
  const t = elapsed * elapsed * (3 - 2 * elapsed);
  const crossing = Math.max(to.span, from.span) < 1100 && Math.abs(to.x - from.x) > 300;
  const span = from.span * (to.span / from.span) ** t;
  const pan = crossing || Math.abs(to.span - from.span) < 1 ? t : (span - from.span) / (to.span - from.span);
  return {
    x: from.x + (to.x - from.x) * pan,
    y: from.y + (to.y - from.y) * pan,
    span: span + (crossing ? 430 * Math.sin(Math.PI * t) ** 2 : 0),
    angle: from.angle + (to.angle - from.angle) * t,
    tilt: from.tilt + (to.tilt - from.tilt) * t,
    depth: from.depth + (to.depth - from.depth) * t,
  };
}

export function camera(view, width, height) {
  const { span, angle, tilt } = view;
  const narrow = width <= 660;
  const distance = span * (narrow ? 1.8 : view.depth);
  const scale = width * (narrow ? 1.54 : 1) / span;
  const region = unit((span - 850) / 2350);
  // Place the main junction below the headline on phones and beside it on desktop.
  const left = width * (narrow ? .56 : .70 - region * .01);
  const top = height * (narrow ? .68 + .019 * region : .55 + .01 * region);
  const cos = Math.cos(angle), sin = Math.sin(angle);

  function project(x, y, elevation = 0) {
    x -= view.x;
    y -= view.y;
    const across = x * cos - y * sin, depth = x * sin + y * cos;
    const size = scale / (1 - depth / distance);
    return [left + across * size, top + (depth * tilt - elevation) * size, size, depth];
  }

  function visible([x, y, size], margin = 0) {
    return size > 0 && x > -margin && y > -margin && x < width + margin && y < height + margin;
  }

  return { project, visible, span, scale, region, width, height };
}
