import test from 'node:test';
import assert from 'node:assert/strict';
import { snapshot, pending, obsolete } from '../src/towns/cloud-save.ts';
import { pack } from '../src/towns/storage.ts';
import { readFile } from '../src/towns/file.ts';

const town = { game: new Uint8Array([22,0,0,0,...Array(600).fill(5)]), people: 6, map: 45, camera: null, boarding: [2,3], designs:[1] };
const slot = await pack('roadwright.town', town, 'Liège');
const link = { owner: 'one', id: 'a', revision: slot.revision };

test('only back up changes to towns linked to this account', () => {
  assert.equal(pending(slot, 'one'), false);
  assert.equal(pending({...slot, link}, 'one'), false);
  const changed = {...slot, revision:'next', link};
  assert.equal(pending(changed, 'two'), false);
  assert.equal(pending(changed, 'one'), true);
  assert.equal(pending({...changed, raw:'broken'}, 'one'), false);
});

test('a compressed save becomes a portable export without losing cosmetic choices', async () => {
  const {metadata, body} = await snapshot(slot, 'test');
  assert.equal(metadata.format, 22);
  assert.equal(metadata.build, 'test');
  assert.deepEqual(readFile(await body.text()), {town, name:'Liège'});
});

test('retain three backups of this local copy and never prune another device or newer format', () => {
  const rows = ['a','b','a','a','b','a','a'].map((id,i)=>({id,format:i===5?23:22,path:String(i)}));
  assert.deepEqual(obsolete(rows, 'a', 22), ['6']);
});
