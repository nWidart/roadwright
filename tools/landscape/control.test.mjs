import test from "node:test";
import assert from "node:assert/strict";
import { control, screen, lateTown } from "./replay.mjs";

test("geometry only", () => {
  const { fixed, risky } = screen();
  assert.deepEqual(fixed, [2, 17, 35, 38, 58]);
  assert.equal(risky.length, 27);
});

test("unchanged five-way control", () => {
  const { start, runs, opening, roundabout } = control();
  assert.match(roundabout, /building is in the way/);
  assert.equal(start.level, 8);
  assert.equal(start.people, 244);
  assert.equal(start.cash, 4643);
  assert.equal(opening[0].firstRoad, 0);
  assert.equal(opening[0].firstWork, 14.4);
  assert.equal(opening[0].journeys, 20);
  assert.equal(opening[0].shoppers, 6);
  assert.equal(opening[0].deliveries, 5);
  assert.ok(opening.some((day) => day.recurring));
  assert.equal(opening[1].grants, 600);
  assert.equal(opening[0].operating, 124);
  for (const run of Object.values(runs)) {
    assert.deepEqual(run.start, start);
    assert.equal(run.days.length, 3);
    assert.equal(run.days[1].workers, 212);
    assert.ok(
      run.days.every(
        (day) => day.journeys >= day.workArrivals && day.workArrivals > 0,
      ),
    );
  }
  assert.deepEqual(
    Object.values(runs).map((r) => [
      r.promotion.clock,
      r.days[1].onTime,
      r.days[2].peak,
    ]),
    [
      ["Day 13, 14:50", 181, 162.5],
      ["Day 13, 14:50", 189, 101.7],
      ["Day 13, 14:40", 181, 125],
      ["Day 13, 15:00", 182, 124.7],
      ["Day 15, 16:50", 174, 311.1],
    ],
  );
  for (const run of Object.values(runs)) {
    for (const { roadReport } of run.days) {
      const { repair, original, peak } = roadReport;
      assert.deepEqual(original, runs.wait.days[0].roadReport.original);
      assert.equal(repair.matched + repair.missing, 212);
      assert.ok(repair.used <= repair.matched);
      assert.ok(peak.samples >= 2 && peak.queue >= 2);
    }
  }
  assert.equal(runs.wait.days[1].roadReport.repair.used, 0);
  assert.ok(runs.lights.days[1].roadReport.repair.used > 0);
  assert.equal(runs.crossing.cost, 290);
  assert.deepEqual(runs.wait.beforePromotion, { readings: 88, below: 85 });
  assert.equal(runs.wait.days[2].onTime, 182);
  assert.equal(runs.crossing.days[2].onTime, 181);
});

test("a short deadline preserves the stalled town", () => {
  const result = lateTown(1);
  assert.equal(result.timeout, true);
  assert.equal(result.opening.length, 1);
  assert.equal(result.seed, 2);
});

test("seed 2 reconstruction keeps both five-day histories", () => {
  const { start, runs } = lateTown();
  assert.equal(start.level, 16);
  assert.equal(start.people, 549);
  assert.equal(start.assignments, 473);
  assert.equal(runs.crossing.cost, 640);
  for (const run of Object.values(runs)) {
    assert.deepEqual(run.start, start);
    assert.equal(run.days.length, 5);
    assert.equal(run.promotion.seconds, 25.7);
    assert.equal(run.days[2].workers, 473);
  }
  assert.equal(runs.wait.days[2].onTime, 431);
  assert.equal(runs.crossing.days[2].onTime, 439);
});
