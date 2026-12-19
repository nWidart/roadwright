import 'fake-indexeddb/auto';
import assert from 'node:assert/strict';
import test from 'node:test';
import { deleteDB } from 'idb';
import { connect, migrate, pack, unpack, change, checkpoint } from '../src/towns/storage.ts';

const town = { map: 42, camera: null, people: 10, game: new Uint8Array(50000).fill(42) };
const key = 'roadwright.save.7';
const legacy = JSON.stringify({ ...town, game: Buffer.from(town.game).toString('base64'), name: 'West' });

function legacyStorage(data) {
  return Object.assign(Object.create({
    getItem(k) { return this[k] ?? null; },
    removeItem(k) { delete this[k]; },
  }), data);
}

test('binary saves compress large towns and restore every byte', async () => {
  const save = await pack(key, town, 'West');
  assert(save.game instanceof Uint8Array && save.game.length < 500);
  assert.deepEqual(await unpack(save), town);
});

test('migration keeps the active key, damaged saves and unrelated settings, and retries after failure', async () => {
  const data = { 'roadwright.town': 'broken', [key]: legacy, 'roadwright.active': key, 'roadwright-muted': '1' };
  const storage = legacyStorage(data);
  const closed = await connect();
  closed.close();
  await assert.rejects(migrate(closed, storage));
  assert.deepEqual({ ...storage }, data);
  const db = await connect();
  await migrate(db, storage);
  assert.deepEqual({ ...storage }, { 'roadwright-muted': '1' });
  assert.equal(await db.get('meta', 'active'), key);
  assert.equal((await db.get('towns', 'roadwright.town')).raw, 'broken');
  const west = await db.get('towns', key);
  assert.deepEqual(await unpack(west), town);
  storage[key] = legacy;
  await migrate(db, storage);
  assert.equal((await db.get('towns', key)).revision, west.revision);
  assert.equal(storage[key], undefined);
  assert.equal(await db.count('towns'), 2);
  db.close();
  await deleteDB('roadwright');
});

test('closing saves recover once and stale tabs cannot replace newer progress', async () => {
  const db = await connect();
  const first = await pack(key, town, 'West');
  await change(db, { key: 'roadwright.town' }, { add: first, adopt: true });
  const expected = { key, revision: first.revision };
  const next = { ...town, people: 11 };
  await checkpoint(db, expected, next, 'West');
  db.close();
  const reopened = await connect();
  const saved = await reopened.get('towns', key);
  assert.deepEqual(await unpack(saved), next);
  assert.equal(await reopened.count('pending'), 0);
  await assert.rejects(change(reopened, expected, { save: first }), /changed/);
  await checkpoint(reopened, expected, town, 'West');
  reopened.close();
  const again = await connect();
  assert.equal((await again.get('towns', key)).people, 11);
  again.close();
  await deleteDB('roadwright');
});

test('a late legacy save does not replace newer IndexedDB progress', async () => {
  const db = await connect();
  const newer = await pack(key, { ...town, people: 12 }, 'West');
  await change(db, { key: 'roadwright.town' }, { add: newer, adopt: true });
  const storage = legacyStorage({ [key]: legacy });
  await migrate(db, storage);
  assert.equal((await db.get('towns', key)).people, 12);
  assert.equal(storage[key], undefined);
  const copies = (await db.getAll('towns')).filter(save => save.key !== key);
  assert.equal(copies.length, 1);
  assert.deepEqual(await unpack(copies[0]), town);
  db.close();
  await deleteDB('roadwright');
});

test('a failed copy rolls back the outgoing save and selection together', async () => {
  const db = await connect();
  const first = await pack(key, town, 'West');
  await change(db, { key: 'roadwright.town' }, { add: first, adopt: true });
  const next = await pack(key, { ...town, people: 23 }, 'West');
  await assert.rejects(change(db, first, { save: next, add: first, adopt: true }));
  assert.equal((await db.get('towns', key)).revision, first.revision);
  assert.equal(await db.get('meta', 'active'), key);
  db.close();
  await deleteDB('roadwright');
});

test('building designs and docked buses survive named saves and file exports without changing the game bytes', async () => {
  const { townFile, readFile } = await import('../src/towns/file.ts');
  const styled = { ...town, designs: [710, -22, 111], boarding: [2, 0, 3, 1] };
  const saved = await unpack(await pack(key, styled, 'West'));
  assert.deepEqual(saved, styled);
  assert.deepEqual(readFile(townFile(saved, 'West')).town, styled);
  assert.deepEqual(readFile(legacy).town, town);
});

test('backups follow autosaves but never transfer to a new slot or acknowledge newer changes', async () => {
  const db = await connect();
  const original = await pack('roadwright.town', town, 'West');
  await db.put('towns',original);
  const link = {owner:'me',id:'local-copy',revision:original.revision};
  const {setLink} = await import('../src/towns/storage.ts');
  await setLink(db,original,link);
  const newer = await pack(original.key,town,'West');
  await change(db,original,{save:newer});
  assert.deepEqual((await db.get('towns',original.key)).link,link);
  await assert.rejects(setLink(db,original,undefined));
  assert.equal((await db.get('towns',original.key)).link.revision,original.revision);
  await setLink(db,{...newer,link},undefined);
  assert.equal((await db.get('towns',original.key)).link,undefined);
  db.close();
  await deleteDB('roadwright');
});

test('a first save recovered after pagehide stays linked to its original account', async () => {
  const db = await connect();
  const link = { owner: 'first', id: 'town' };
  const key = 'roadwright.town';
  await checkpoint(db, { key }, town, 'West', link);
  db.close();
  const reopened = await connect();
  const recovered = await reopened.get('towns', key);
  assert.deepEqual(recovered.link, link);
  await change(reopened, recovered, { save: await pack(key, town, 'West') });
  assert.deepEqual((await reopened.get('towns', key)).link, link);
  reopened.close();
  await deleteDB('roadwright');
});

test('a concurrent copy cannot take the practice name while the dialog is open', async () => {
  const db = await connect();
  const first = await pack(key, town, 'West');
  await change(db, { key: 'roadwright.town' }, { add: first, adopt: true });
  const other = await pack('other', town, 'WEST PRACTICE');
  await change(db, first, { add: other });
  const save = await pack(key, { ...town, people: 12 }, 'West');
  const add = await pack('practice', town, 'West practice');
  await assert.rejects(change(db, first, { save, add, adopt: true }), /changed/);
  assert.equal((await db.get('towns', key)).revision, first.revision);
  assert.equal(await db.get('meta', 'active'), key);
  assert.equal(await db.count('towns'), 2);
  db.close();
  await deleteDB('roadwright');
});
