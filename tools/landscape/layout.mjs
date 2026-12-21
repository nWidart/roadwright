export function builder(s, seed, log) {
  const lines = [];
  function road(x, y, a, b) {
    s.set_road_lanes(1, 1);
    s.road_click(x, y, 4, false, true, 30 / 3.6);
    let ok = s.road_click(a, b, 4, false, true, 30 / 3.6);
    const reason = ok ? "" : s.preview_note();
    s.road_stop();
    if (ok) {
      lines.push([x, y, a, b]);
      log.roads++;
    } else throw Error("Road refused at " + [x, y, a, b] + ": " + reason);
  }
  function place(m, rows) {
    for (const [x, y, a, b] of rows) {
      let length = Math.hypot(a - x, b - y),
        dx = (a - x) / length,
        dy = (b - y) / length;
      for (let i = 18; i < length - 10; i += 5) {
        for (let j of [16, -16]) {
          let px = x + i * dx - dy * j,
            py = y + i * dy + dx * j;
          // Leave space for the second crossing.
          if (seed === 2 && Math.abs(px - 400) < 52) continue;

          if (s.build_place(px, py, m)) {
            s.build_end();
            log.buildings++;
            return true;
          }
          log.refusedSites++;
        }
      }
    }
    return false;
  }
  function opening(dx, dy) {
    for (let [m, x] of [
      [0, -140],
      [0, -105],
      [0, -70],
      [0, -35],
      [0, 0],
      [3, 80],
      [3, 118],
      [6, 160],
      [9, 215],
    ]) {
      if (seed === 2 && m === 9) continue;
      if (!s.build_place(x + dx, dy + (m === 9 ? -20 : 16), m))
        throw Error("Opening placement failed " + [m, x] + s.build_note());
      s.build_end();
      log.buildings++;
    }
  }
  function develop(l) {
    if (seed === 2) {
      if (l === 1) {
        road(-320, 800, 600, 800);
        road(100, 800, 100, 1040);
        road(-320, 1040, 600, 1040);
        opening(55, 1040);
      }
      if (l === 2) {
        road(-320, 800, -320, 400);
        road(-320, 400, 400, 400);
      }
      if (l === 3) {
        log.tiles++;
        if (!s.unlock_tile(1, 0)) throw Error("East tile unavailable");
        road(600, 800, 1440, 800);
      }
      if (l === 4) {
        log.tiles++;
        if (!s.unlock_tile(1, 1)) throw Error("Mine tile unavailable");
        road(1440, 800, 1440, 1800);
      }
      if (l === 5) road(-320, 920, 600, 920);
      if (l === 6) {
        road(100, 1040, 100, 1160);
        road(-320, 1160, 600, 1160);
      }
      if (l === 7) {
        road(600, 800, 600, 1160);
      }
      if (l === 10) {
        road(600, 1160, 1440, 1160);
        road(600, 920, 1440, 920);
        road(600, 1040, 1440, 1040);
      }
      // Spread later batches across the new streets, one row per level.
      if (l >= 10) lines.unshift(lines.pop());
    } else {
      if (l === 1) {
        road(-175, 0, 450, 0);
        road(45, 0, 45, 145);
        opening(0, 0);
      }
      if (l === 2) {
        road(-175, 0, -470, 0);
        road(-160, 145, 450, 145);
      }
      if (l === 3) {
        road(45, 145, 45, 290);
        road(-180, 290, 450, 290);
      }
      if (l === 4) {
        log.tiles++;
        if (!s.unlock_tile(0, 1)) throw Error("Tile unavailable");
        road(-470, 0, -470, 490);
        road(-470, 490, -330, 490);
        road(45, 290, 45, 435);
        road(-195, 435, 450, 435);
      }
      if (l === 5) {
        road(45, 0, 45, -145);
        road(-130, -145, 450, -145);
      }
      if (l === 6) {
        road(-470, -360, -470, 0);
        road(-470, -360, -110, -360);
      }
      if (l === 7) {
        road(45, 435, 45, 580);
        road(-180, 580, 450, 580);
      }
      if (l === 8) {
        road(45, 580, 45, 725);
        road(-180, 725, 450, 725);
      }
    }
    for (let m of [10, 11, 12, 9, 0, 1, 2, 3, 4, 5, 6, 7, 8, 13, 14, 15]) {
      let count = s.deck_counts()[m];
      for (let i = 0; i < count; i++) {
        if (
          !place(
            m,
            lines.filter(([x, y, a, b]) => m >= 9 || y === b),
          )
        ) {
          throw Error("Missing model " + m);
        }
      }
    }
  }
  return { develop, road };
}
