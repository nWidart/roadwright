import test from 'node:test';
import assert from 'node:assert/strict';
import { adjustment, restore, rewards } from './incentives.mjs';

test('each trial changes one income stream', () => {
  for (const [plan, amount] of [['control', 0], ['grants', -150], ['pay', 5]]) {
    assert.equal(adjustment(plan, 6, 600, 55), amount);
    assert.equal(adjustment(plan, 5, 600, 49), 0);
  }
});

for (const issue of ['noise', 'delivery']) {
  test(issue + ' requires service and survives retries and reload', () => {
    let ledger = {};
    const event = { site: '80,17', issue, day: 1, episode: 1, product: 'steel',
      evidence: issue === 'noise' ? 'quiet with service' : 'received steel' };
    const claim = changes => restore(ledger, { ...event, ...changes }, 75);
    for (const evidence of ['demolition', 'undo', 'border', 'received food', 'quiet without service'])
      assert.equal(claim({ evidence }), 0);
    assert.equal(claim({}), 75);
    ledger = JSON.parse(JSON.stringify(ledger));
    assert.equal(claim({ area: 'changed', writer: 2, day: 8 }), 0);
    assert.equal(claim({ episode: 2, day: 3 }), 0);
    assert.equal(claim({ episode: 2, day: 5 }), 0);
    assert.equal(claim({ episode: 3, day: 6 }), 75);
    assert.equal(claim({ site: '81,17' }), 75);
    assert.equal(claim({ issue: issue === 'noise' ? 'delivery' : 'noise',
      evidence: issue === 'noise' ? 'received steel' : 'quiet with service' }), 75);
  });
}

test('cooldown alone still allows deliberate repeat faults', () => {
  for (const issue of ['delivery', 'noise']) {
    assert.deepEqual([0, 75, 100].map(amount => rewards(issue, amount).total), [0, 150, 200]);
  }
});
