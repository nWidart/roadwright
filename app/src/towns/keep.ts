import { newLink } from './cloud-account';
import { nameOf, read, townFile, type Town } from './file';
import { change, checkpoint, connect, FIRST, migrate, newKey, pack, unpack, type Database, type Save } from './storage';

export type { Town, Camera, MapName } from './file';

export const sandbox = new URLSearchParams(location.search).has('sandbox');
const storage = () => sandbox ? sessionStorage : localStorage;

let db: Database | undefined;
let active = FIRST;
let previous: Save | undefined;
let temporary: string | null = null;
export let activeName = '';
let stopped = false;

export async function prepare() {
  if (sandbox) {
    try {
      temporary = sessionStorage.getItem(FIRST);
      activeName = nameOf(temporary);
    } catch { /* The tab cannot keep a sandbox. */ }
  }
  try {
    const database = await connect();
    await migrate(database, localStorage);
    const tx = database.transaction(['meta', 'towns']);
    active = await tx.objectStore('meta').get('active') ?? FIRST;
    previous = await tx.objectStore('towns').get(active);
    if (!sandbox) activeName = previous?.name ?? '';
    db = database;
  } catch { /* Leave existing towns alone. The player can still export. */ }
}

export const database = () => db;
export const currentSave = () => previous;

export function available() {
  return !!db;
}

function version() {
  return { key: active, revision: previous?.revision };
}

function marker() {
  return (sandbox ? FIRST : active) + '.opening';
}

window.addEventListener('error', event => {
  if (event.error instanceof WebAssembly.RuntimeError) stopped = true;
});

function unmark() {
  try {
    storage().removeItem(marker());
  } catch { /* Storage is disabled. */ }
}

/** Opens the town that is kept, with `load` to make a game of its bytes.
 *  Gives 'none' if no town is kept, 'failed' if the one kept cannot be
 *  opened, and 'crashed' if it is marked as having crashed the game when
 *  it was last opened: `tryAgain` opens that one all the same. A town that
 *  is not opened stays where it is until another is kept in its place. */
export async function openTown<Game>(
  load: (game: Uint8Array) => Game,
): Promise<{ town: Town; game: Game } | 'none' | 'failed' | 'crashed'> {
  if (!townKept()) return 'none';
  try {
    if (storage().getItem(marker()) !== null) return 'crashed';
  } catch {
    return 'none';
  }
  let town: Town;
  try {
    town = sandbox ? read(temporary!) : await unpack(previous!);
  } catch {
    return 'failed';
  }
  let marked = true;
  try {
    storage().setItem(marker(), '1');
  } catch {
    // No room for the mark: the town is opened without it.
    marked = false;
  }
  try {
    return { town, game: load(town.game) };
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) {
      // A crash, not a town that `load` turned down: nothing may run in
      // the simulation after it. The page loads again, and finds the mark.
      // Without the mark it would crash again each time, so it stops here.
      if (marked) location.reload();
      throw error;
    }
    unmark();
    return 'failed';
  }
}

/** Says that the town opened has run a short while: it opens the next
 *  time too. */
export function openedWell() {
  if (!stopped) unmark();
}

/** Opens the town that was taken for one that crashed the game: takes its
 *  mark away and loads the page again. The game on the page is not kept
 *  as it goes. */
export function tryAgain() {
  stopped = true;
  unmark();
  location.reload();
}

/** Starting a fresh sandbox clears only this tab's previous sandbox. */
export function clearSandbox() {
  sessionStorage.removeItem(FIRST);
  sessionStorage.removeItem(FIRST + '.opening');
}

// A manual save and a timer can overlap while a snapshot compresses.
// Compare each write against the last committed version from this page.
let writes = Promise.resolve();
function queue(run: () => Promise<void>) {
  const result = writes.then(run);
  writes = result.catch(() => {});
  return result;
}

// The explicit save has already committed. Skip the pagehide checkpoint.
export function returnToMenu() {
  stopped = true;
  location.replace(location.pathname);
}

export async function forgetTown() {
  if (sandbox) clearSandbox();
  else if (db) {
    await queue(async () => {
      await change(db!, version(), { forget: true });
      stopped = true;
    });
  }
  stopped = true;
  unmark();
}

async function write(town: Town, name?: string) {
  if (stopped) throw new Error('stopped');
  if (sandbox) {
    if (sessionStorage.getItem(FIRST) !== temporary) throw new Error('changed');
    const value = townFile(town, activeName);
    sessionStorage.setItem(FIRST, value);
    temporary = value;
  } else {
    const save = await pack(active, town, name ?? activeName);
    if (!previous) save.link = newLink();
    await change(db!, version(), { save });
    previous = save;
    activeName = save.name;
  }
  unmark();
}

export async function keepNow(now: () => Town, name?: string) {
  try {
    if (stopped) return false;
    const town = now();
    if (sandbox) await write(town);
    else await queue(() => write(town, name));
    return true;
  } catch {
    return false;
  }
}

export function keepTown(now: () => Town | null, kept: (fitted: boolean) => void) {
  const keep = () => {
    const town = stopped ? null : now();
    if (town) void keepNow(() => town).then(kept);
  };
  setInterval(() => {
    if (!document.hidden) keep();
  }, 30_000);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) keep();
  });
  window.addEventListener('pagehide', () => {
    if (sandbox) return keep();
    if (stopped || !db) return;
    const town = now();
    if (town) {
      unmark();
      void checkpoint(db, version(), town, activeName, previous ? undefined : newLink()).catch(() => kept(false));
    }
  });
  window.addEventListener('pageshow', event => {
    if (!event.persisted || stopped || now() === null) return;
    stopped = true;
    location.reload();
  });
}

export function townKept(which: 'current' | 'regular' = 'current'): boolean {
  return sandbox && which === 'current' ? temporary !== null : !!previous;
}

export function keptPeople(): number | null {
  try {
    const people = sandbox ? JSON.parse(temporary ?? 'null')?.people : previous?.people;
    return Number.isFinite(people) && (sandbox || previous?.raw === undefined) ? people : null;
  } catch {
    return null;
  }
}

export interface Slot extends Save {
  current: boolean;
}

export async function slots(): Promise<Slot[]> {
  const saves = await db!.getAll('towns');
  return saves.map(save => ({ ...save, current: save.key === active, name: save.name || 'My town' }))
    .sort((a, b) => a.name.localeCompare(b.name));
}

export function addTown(town: Town, name: string, adopt = false, source: 'new' | 'restore' = 'new') {
  return queue(async () => {
    const add = await pack(newKey(), town, name);
    if (source !== 'restore') add.link = newLink();
    await change(db!, version(), { add, adopt });
    if (adopt) {
      active = add.key;
      previous = add;
      activeName = name;
    }
  });
}

export function removeTown(slot: Slot) {
  return queue(async () => {
    await change(db!, version(), { remove: slot });
    localStorage.removeItem(slot.key + '.opening');
  });
}

// Commit the departing town and the new selection together.
function leave(now: (() => Town) | null, destination: { open: Slot } | { add: Save; adopt: true }) {
  return queue(async () => {
    const save = now ? await pack(active, now(), activeName) : undefined;
    if (save && !previous) save.link = newLink();
    if ('add' in destination) destination.add.link = newLink();
    await change(db!, version(), { save, ...destination });
    if (save) unmark();
    stopped = true;
    location.replace('?play');
  });
}

export async function startPlaytest(town: Town, name: string, now: (() => Town) | null) {
  await leave(now, { add: await pack(newKey(), town, name), adopt: true });
}

export function switchTown(slot: Slot, now: (() => Town) | null) {
  return leave(now, { open: slot });
}
