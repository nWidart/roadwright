// Screen for impossible mine access. The evenly spaced outline averages recover the centre
// and mean radius because the three angular frequencies are 2, 3 and 5. Maximum radius
// is 1.39 times the mean. Use 1.4 and an extra metre to cover rounding. A mine centre
// must be within 120 m plus half its largest dimension (at most 26 m).
export function terrainScreen(Sim) {
  let risky = [],
    fixed = [];
  for (let seed = 1; seed <= 100; seed++) {
    let g = Sim.made_up(seed);
    let [, ox, oy, size] = g.tile_info(),
      t = g.terrain(),
      mountains = [];
    for (let i = 0; i < t.length;) {
      let [k, , n] = t.slice(i, i + 3);
      let pts = t.slice(i + 3, i + 3 + n * 2);
      if (k === 1) {
        let x = pts.filter((_, j) => !(j % 2)),
          y = pts.filter((_, j) => j % 2);
        let avg = (a) => a.reduce((p, q) => p + q, 0) / n;
        let cx = avg(x),
          cy = avg(y);
        let radius = avg(
          Array.from(x, (xx, j) => Math.hypot(xx - cx, y[j] - cy)),
        );
        mountains.push([cx, cy, radius]);
      }
      i += 3 + n * 2;
    }
    function margin(x, y) {
      return Math.min(
        ...mountains.map(
          ([cx, cy, r]) =>
            Math.hypot(
              Math.max(0, Math.abs(cx - ox - x * size) - size / 2),
              Math.max(0, Math.abs(cy - oy - y * size) - size / 2),
            ) -
            1.4 * r -
            1,
        ),
      );
    }
    let start = margin(0, 0),
      dirs = Array.from(g.unlockable_tiles());
    let around = [];
    for (let k = 0; k < dirs.length; k += 2)
      around.push(margin(dirs[k], dirs[k + 1]));
    // Check a fixed sequence separately from any three distant neighbours.
    let examples = [
      [0, 0],
      [-1, 0],
      [0, 1],
      [-1, 1],
    ].map(([x, y]) => margin(x, y));
    if (Math.min(...examples) > 146) fixed.push(seed);
    if (start > 146 && around.filter((d) => d > 146).length >= 3)
      risky.push(seed);
    g.free();
  }
  return { fixed, risky };
}
