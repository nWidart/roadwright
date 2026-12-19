import { openDB, type DBSchema, type IDBPDatabase } from 'idb';
import { NAME_LIMIT, nameOf, read, type Town } from './file.ts';

export const FIRST = 'roadwright.town';
export const newKey = () => 'roadwright.save.' + crypto.getRandomValues(new Uint32Array(1))[0];

export interface Link {
  owner: string;
  id: string;
  revision?: string;
}

export interface Save extends Town {
  link?: Link;
  key: string;
  revision: string;
  name: string;
  gzip: boolean;
  raw?: string;
}

export interface Version {
  key: string;
  revision?: string;
}

interface TownDB extends DBSchema {
  towns: { key: string; value: Save };
  meta: { key: 'active'; value: string };
  pending: { key: number; value: { expected: Version; town: Town; name: string; link?: Link } };
}
export type Database = IDBPDatabase<TownDB>;

function transform(bytes: Uint8Array, stream: CompressionStream | DecompressionStream) {
  const input = new Blob([bytes.slice()]).stream();
  return new Response(input.pipeThrough(stream)).arrayBuffer();
}

export async function pack(key: string, town: Town, name: string): Promise<Save> {
  const compressed = typeof CompressionStream === 'undefined' ? null :
    new Uint8Array(await transform(town.game, new CompressionStream('gzip')));
  const game = compressed && compressed.length < town.game.length ? compressed : town.game;
  return { ...town, key, name, revision: crypto.getRandomValues(new Uint32Array(4)).join('-'), game, gzip: game === compressed };
}

export async function unpack(save: Save): Promise<Town> {
  if (save.raw !== undefined) throw new Error('Unreadable save');
  const { map, camera, people, scenario } = save;
  const game = save.gzip ? new Uint8Array(await transform(save.game, new DecompressionStream('gzip'))) : save.game;
  const town: Town = { map, camera, people, game };
  if (scenario !== undefined) town.scenario = scenario;
  if (save.designs) town.designs = save.designs;
  if (save.boarding) town.boarding = save.boarding;
  return town;
}

export async function connect() {
  const db = await openDB<TownDB>('roadwright', 1, {
    upgrade(db) {
      db.createObjectStore('towns', { keyPath: 'key' });
      db.createObjectStore('meta');
      db.createObjectStore('pending', { autoIncrement: true });
    },
  });
  db.onversionchange = () => db.close();
  // Finish saves left by closing tabs. Compression must happen outside the
  // transaction. Check the revision again inside it before replacing a town.
  for (const id of await db.getAllKeys('pending')) {
    const pending = await db.get('pending', id);
    if (!pending) continue;
    const { expected, town, name, link } = pending;
    await change(db, expected, { save: { ...await pack(expected.key, town, name), link }, pending: id });
  }
  return db;
}

// Queue the whole write before returning from pagehide. There may be no
// further callbacks in this page, even to finish compressing the game.
export function checkpoint(db: Database, expected: Version, town: Town, name: string, link?: Link) {
  const tx = db.transaction('pending', 'readwrite');
  const added = tx.store.add({ expected, town, name, link });
  tx.commit?.();
  return Promise.all([added, tx.done]);
}

interface Change {
  save?: Save;
  add?: Save;
  adopt?: boolean;
  open?: Version;
  remove?: Version;
  forget?: boolean;
  pending?: number;
}

export async function change(db: Database, expected: Version, changes: Change) {
  const tx = db.transaction(['towns', 'meta', 'pending'], 'readwrite');
  const towns = tx.objectStore('towns');
  const meta = tx.objectStore('meta');
  const { save, add, adopt, open, remove, pending } = changes;
  try {
    const active = await meta.get('active') ?? FIRST;
    const matches = async (version: Version) => (await towns.get(version.key))?.revision === version.revision;
    const current = active === expected.key && await matches(expected);
    if (pending !== undefined) await tx.objectStore('pending').delete(pending);
    if (!current && pending === undefined) throw new Error('changed');
    if (open && !await matches(open)) throw new Error('changed');
    if (remove) {
      if (remove.key === active) throw new Error('changed');
      if (!await matches(remove)) throw new Error('changed');
      await towns.delete(remove.key);
    }
    if (changes.forget) await towns.delete(active);
    if (save && current) {
      const link = (await towns.get(active))?.link;
      await towns.put(link ? { ...save, link } : save);
    }
    // Another tab can add a copy without changing the active revision.
    if (save && add && adopt) {
      const title = add.name.toLowerCase();
      for (let cursor = await towns.openCursor(); cursor; cursor = await cursor.continue()) {
        if ((cursor.value.name || 'My town').toLowerCase() === title) throw new Error('changed');
      }
    }
    if (add) await towns.add(add);
    if (adopt && add) await meta.put(add.key, 'active');
    if (open) await meta.put(open.key, 'active');
    await tx.done;
  } catch (error) {
    try { tx.abort(); } catch { /* Already aborted. */ }
    await tx.done.catch(() => {});
    throw error;
  }
}

// A tab can close after the commit but before the old key is removed.
function sameTown(a: Save, b: Save) {
  return a.name === b.name && a.map === b.map && a.people === b.people && a.raw === b.raw &&
    JSON.stringify(a.camera) === JSON.stringify(b.camera) && a.gzip === b.gzip &&
    a.game.length === b.game.length && a.game.every((byte, i) => byte === b.game[i]);
}

// Keep the originals until the transaction commits. Leave any legacy
// value that another tab changed during the move alone.
export async function migrate(db: Database, storage: Storage) {
  const active = storage.getItem('roadwright.active');
  const keys = Object.keys(storage).filter(key => key === FIRST || /^roadwright\.save\.\d+$/.test(key));
  if (!keys.length && !active) return;
  const entries = await Promise.all(keys.map(async key => {
    const value = storage.getItem(key)!;
    const name = nameOf(value);
    let town: Town;
    try {
      town = read(value);
    } catch {
      const save = await pack(key, { map: 0, camera: null, people: 0, game: new Uint8Array() }, name);
      return { value, save: { ...save, raw: value } };
    }
    return { value, save: await pack(key, town, name) };
  }));
  const tx = db.transaction(['towns', 'meta'], 'readwrite');
  const towns = tx.objectStore('towns');
  const meta = tx.objectStore('meta');
  const moved = [];
  try {
    const empty = await towns.count() === 0;
    for (const entry of entries) {
      const { save, value } = entry;
      if (storage.getItem(save.key) !== value) continue;
      const existing = await towns.get(save.key);
      if (!existing) await towns.add(save);
      else if (!sameTown(existing, save)) {
        // An older tab may have saved after this town was moved.
        await towns.add({ ...save, key: newKey(), name: (save.name || 'My town').slice(0, NAME_LIMIT - 12) + ' (recovered)' });
      }
      moved.push(entry);
    }
    if (empty && active && keys.includes(active) && !await meta.get('active')) await meta.put(active, 'active');
    await tx.done;
  } catch (error) {
    try { tx.abort(); } catch { /* Already aborted. */ }
    await tx.done.catch(() => {});
    throw error;
  }
  for (const { save, value } of moved) {
    if (storage.getItem(save.key) === value) storage.removeItem(save.key);
  }
  if (active && storage.getItem('roadwright.active') === active && !storage.getItem(active)) {
    storage.removeItem('roadwright.active');
  }
}

// A network response must not re-link a town after the player disconnects it.
export async function setLink(db: Database, expected: Save, link?: Link) {
  const tx = db.transaction('towns', 'readwrite');
  const stored = await tx.store.get(expected.key);
  if (!stored || stored.revision !== expected.revision || stored.link?.id !== expected.link?.id) {
    throw new Error('changed');
  }
  await tx.store.put({ ...stored, link });
  await tx.done;
}
