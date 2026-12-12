import assert from 'node:assert/strict';
import test from 'node:test';
import { tileBorder } from '../src/progress/tile-border.ts';

test('buying neighbouring tiles removes both sides of each shared border', () => {
  const tiles = new Set(['0,0']);
  const edges = (x, y) => tileBorder(tiles, x, y);
  assert.equal(edges(0, 0).length, 4);
  tiles.add('-1,0');
  tiles.add('0,1');
  assert.deepEqual(edges(0, 0), [[0, 0, 1, 0], [1, 0, 1, 1]]);
  assert.equal(edges(-1, 0).some(([x, , endX]) => x === 1 && endX === 1), false);
  assert.equal(edges(0, 1).some(([, y, , endY]) => y === 0 && endY === 0), false);
});
