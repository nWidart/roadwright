import assert from 'node:assert/strict';
import test from 'node:test';
import { network } from './network.mjs';

for (const regional of [false, true]) {
  test(regional ? 'regional shift service' : 'compact town without buses', () => {
    const { runs, start } = network(regional);
    const { calendarLoads, reportedLoads } = runs.wait.firstDay;
    assert.equal(reportedLoads, calendarLoads, "First midnight includes deliveries before reload");
    assert.ok(start.letters.some(letter => letter.points > 1 && letter.help.includes('Observed freight')));
    for (const [plan, run] of Object.entries(runs)) {
      assert.equal(run.days.length, 3);
      assert.deepEqual(run.firstDay, runs.wait.firstDay);
      assert.equal(run.clock, runs.wait.clock);
      assert.equal(run.cash, runs.wait.cash);
      assert.equal(run.days.some(d => d.busVisits > 0), regional);
      assert.equal(run.days.some(d => d.westArrivals > 0 && d.westVisits > 0), regional);
      assert.equal(run.days.some(d => d.line?.funding > 0), regional);
      const staff = run.days.flatMap(d => d.staff);
      assert.ok(staff.some(s => s.shop_staff === 0 && s.taken > 0));
      assert.ok(staff.some(s => s.shop_staff > 0));
      assert.ok(staff.every(s => s.shop_staff <= s.taken));
      assert.ok(run.days.some(d => d.farm.some(note => note.includes('Waiting for workers'))));
      assert.ok(run.days.some(d => d.farm.some(note => note.includes('loads/game hour'))));
      assert.equal(run.green, plan === 'timing' ? start.green + 4 : start.green);
      assert.equal(run.cost > 0, plan === 'bypass');
      assert.ok(run.days.some(d => d.marketVisits > 0));
      assert.ok(run.days.some(d => d.deliveries > 0));
      assert.ok(run.days.some(d => d.freightSeen));
      assert.equal(run.days.some(d => d.busSeen), regional);
      assert.equal(run.days.some(d => d.rides > 0), regional);
      for (const d of run.days) {
        assert.ok(d.onTime <= d.workers && d.workers > 0);
        assert.equal(d.daily.loads, d.calendarLoads);
        assert.equal(d.roadReport.loads, d.daily.loads);
        assert.ok(d.marketArrivals > 0 && d.marketJobs > 0);
        assert.ok(d.busVisits <= d.marketVisits);
        if (plan !== 'wait') {
          const repair = d.daily.repair;
          assert.ok(repair.used <= repair.matched);
          assert.ok(d.dailyComparison.includes(repair.matched + ' repeat commutes'));
        }
      }
    }
  });
}
