// Play the seed 2 opening through the last risky tile purchase. The
// preview fixture stops just before it so the browser can make the choice.
import assert from "node:assert/strict";
import { builder } from "./layout.mjs";

export function recover(Sim, day, occupied, reload, preview = false) {
  let s = Sim.generated(2);
  const log = { roads: 0, buildings: 0, refusedSites: 0 };
  const rows = [];
  function road(...line) {
    builder(s, 2, log).road(...line);
    rows.push(line);
  }
  function place(model, lines) {
    for (const [x, y, a, b] of lines) {
      const length = Math.hypot(a - x, b - y);
      const dx = (a - x) / length, dy = (b - y) / length;
      for (let i = 25; i < length - 15; i += 6) {
        for (const side of [-16, 16]) {
          if (s.build_place(x + dx * i + dy * side, y + dy * i - dx * side, model)) {
            s.build_end();
            return;
          }
        }
      }
    }
    assert.fail("Cannot site model " + model);
  }
  function finish() {
    for (const m of [10, 11, 12, 9, 0, 1, 2, 3, 4, 5, 6, 7, 8, 13, 14, 15]) {
      while (s.deck_counts()[m]) place(m, rows);
    }
  }
  function wait(until) {
    for (let d = 0; d < 12 && !until(); d++) {
      for (let i = 0; i < day; i++) s.step();
    }
    assert.ok(until(), "Stalled at " + s.clock());
  }
  function reopen() {
    if (!reload) return;
    const bytes = s.save();
    s.free();
    s = Sim.load(bytes);
    s.set_generated_play(true);
    assert.deepEqual(s.save(), bytes);
  }
  try {
    s.set_generated_play(true);
    assert.ok(s.deck_enabled() && !s.free_build());
    for (let l = 1; l <= 2; l++) {
      builder(s, 2, log).develop(l);
      wait(() => s.city_level() === l + 1);
    }
    assert.ok(s.unlock_tile(-1, 0));
    assert.ok(s.unlock_tile(0, 1));
    road(-320, 800, -700, 800);
    road(100, 1040, 100, 1450);
    rows.push([-320, 400, 400, 400], [-320, 1040, 600, 1040], [-320, 800, 600, 800]);
    place(1, [[100, 1280, 100, 1450]]);
    finish();
    wait(() => s.city_level() === 4);
    if (preview) return s.save();
    const { warning } = JSON.parse(s.tile_preview(-1, 1));
    assert.equal(warning.model, "Copper mine");
    assert.deepEqual(warning.next, [-1, -1]);
    assert.ok(s.unlock_tile(-1, 1));
    if (occupied) {
      road(-700, 800, -700, 1450);
      place(0, [[-700, 1290, -700, 1450]]);
    }
    reopen();
    const relief = JSON.parse(s.land_relief());
    assert.deepEqual(relief.next, warning.next);
    const buildings = s.buildings();
    const roads = s.roads();
    if (occupied) {
      const [, x, y, size] = s.tile_info();
      const built = new Set();
      for (let i = 0; i < buildings.length; i += 6) {
        const col = Math.round((buildings[i] - x) / size);
        const row = Math.round((buildings[i + 1] - y) / size);
        built.add([col, row].join());
      }
      for (const tile of [[-1, 0], [0, 1], [-1, 1]]) {
        assert.ok(built.has(tile.join()), "No building on " + tile);
        assert.equal(s.exchange_tile(...tile, ...relief.next), false);
      }
      assert.ok(s.advance_land(...relief.next));
    } else {
      assert.ok(s.exchange_tile(-1, 1, ...relief.next));
      assert.ok(s.undo());
      assert.ok(s.redo());
    }
    assert.deepEqual(s.buildings(), buildings);
    assert.deepEqual(s.roads(), roads);
    reopen();
    if (occupied) assert.equal(JSON.parse(s.land_guide()).model, "Copper mine");
    assert.equal(s.advance_land(...relief.next), false);
    assert.equal(s.tile_info()[5], 0);
    wait(() => s.budget() >= 2200);
    // Take the west shore around the lake. A straight bridge is too long.
    road(-700, 800, -840, 800);
    road(-840, 800, -840, -695);
    road(-840, -695, -650, -695);
    finish();
    wait(() => s.city_level() === 5);
    assert.equal(s.tile_info()[5], occupied ? 0 : 1);
    return s.clock();
  } finally {
    s.free();
  }
}
