// The player's town, kept in the browser between visits, with
// the map it is on and where the camera was. It is kept now and then while
// the game runs, and when the page is hidden or closed. The game works the
// same, with no town to come back to, where the browser keeps nothing.
//
// A town that is kept is only ever replaced by another when the player
// says so: the page decides which game is the town to keep.
//
// Local storage is used because it writes at once, which a page that is
// closing needs. It holds text, so the bytes of the game go in as base64.

// The sandbox follows the same save and crash rules in a separate store.
// Read the storage lazily: even getting it can throw in a private window.
export const sandbox = new URLSearchParams(location.search).has('sandbox');
const storage = () => (sandbox ? sessionStorage : localStorage);

// The original save stays in place. Each extra town has its own key and
// crash mark. There is no index to rebuild or rewrite on every autosave.
const FIRST = 'roadwright.town';
const SLOT = 'roadwright.save.';
const ACTIVE = 'roadwright.active';
const isSlot = (key: string) => key === FIRST || (key.startsWith(SLOT) && /^\d+$/.test(key.slice(SLOT.length)));

function currentKey() {
  const key = localStorage.getItem(ACTIVE);
  return key && isSlot(key) ? key : FIRST;
}

// Bind the page to the town it opened. Another tab may switch towns or
// save a newer version while this one is still playing.
let active = FIRST;
let previous: string | null = null;
try {
  active = sandbox ? FIRST : currentKey();
  previous = storage().getItem(active);
} catch { /* Play without storage. */ }

/** How often the town is kept while the game runs, ms. */
const EVERY = 30_000;

/** The map a town is on: the first hamlet, or the one made up from a seed. */
export type MapName = 'hamlet' | number;

/** The place on the map in the middle of the window, m, and how far the
 *  map is zoomed, px per m. */
export interface Camera {
  x: number;
  y: number;
  zoom: number;
}

export interface Town {
  map: MapName;
  /** Null while the map is fitted to the window. */
  camera: Camera | null;
  people: number;
  /** The game, as the simulation writes it out. */
  game: Uint8Array;
}

export const NAME_LIMIT = 48;

function nameOf(value: string | null): string {
  try {
    const name = JSON.parse(value ?? 'null')?.name;
    if (typeof name === 'string') return name.trim().slice(0, NAME_LIMIT);
  } catch { /* A damaged town can still be downloaded. */ }
  return '';
}

export let activeName = nameOf(previous);

export function townFile(town: Town, name: string) {
  return JSON.stringify({ ...town, name: name || undefined, game: toText(town.game) });
}

/** Whether the town is no longer to be kept. The simulation has crashed,
 *  and what it would write out is not to be trusted; or the page is going
 *  back to the town that is kept. That town stays as it is. */
let stopped = false;
window.addEventListener('error', (event) => {
  if (event.error instanceof WebAssembly.RuntimeError) stopped = true;
});

function unmark() {
  try {
    storage().removeItem(active + '.opening');
  } catch {
    // The browser keeps nothing for the page: no mark either.
  }
}

function toText(bytes: Uint8Array): string {
  let text = '';
  // A piece at a time: a call takes only so many arguments.
  for (let at = 0; at < bytes.length; at += 0x8000) {
    text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  }
  return btoa(text);
}

/** The town in `kept`, as `store` wrote it. Throws if it is not one. */
function read(kept: string): Town {
  const { map, camera, people, game } = JSON.parse(kept);
  if (map !== 'hamlet' && !(Number.isInteger(map) && map >= 0 && map <= 0xffffffff)) throw new Error('no map');
  const placed = camera && [camera.x, camera.y, camera.zoom].every(Number.isFinite) && camera.zoom > 0;
  return {
    map,
    camera: placed ? { x: camera.x, y: camera.y, zoom: camera.zoom } : null,
    people: Number(people) || 0,
    game: Uint8Array.from(atob(game), (letter) => letter.charCodeAt(0)),
  };
}

/** Opens the town that is kept, with `load` to make a game of its bytes.
 *  Gives 'none' if no town is kept, 'failed' if the one kept cannot be
 *  opened, and 'crashed' if it is marked as having crashed the game when
 *  it was last opened: `tryAgain` opens that one all the same. A town that
 *  is not opened stays where it is until another is kept in its place. */
export function openTown<Game>(
  load: (game: Uint8Array) => Game,
): { town: Town; game: Game } | 'none' | 'failed' | 'crashed' {
  const kept = previous;
  if (kept === null) return 'none';
  try {
    if (storage().getItem(active + '.opening') !== null) return 'crashed';
  } catch {
    return 'none';
  }
  let town: Town;
  try {
    town = read(kept);
  } catch {
    return 'failed';
  }
  let marked = true;
  try {
    storage().setItem(active + '.opening', '1');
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

/** Forgets the town that is kept, and keeps nothing more from this page,
 *  which is about to go. */
export function forgetTown() {
  stopped = true;
  try {
    if (storage().getItem(active) !== previous) return;
    storage().removeItem(active);
  } catch {
    // The browser keeps nothing for the page: there is nothing to forget.
  }
  unmark();
}

/** Keeps `town` in place of the one kept before. Returns whether it
 *  fitted, or null where the browser keeps nothing for the page. A town
 *  that does not fit leaves the one kept before as it was, mark and all. */
function store(town: Town, name = activeName): boolean | null {
  try {
    if (storage().getItem(active) !== previous || (!sandbox && currentKey() !== active)) return false;
    const value = townFile(town, name);
    storage().setItem(active, value);
    previous = value;
    activeName = name;
  } catch (error) {
    return error instanceof DOMException && error.name === 'SecurityError' ? null : false;
  }
  // The town now kept has run this far without a crash.
  unmark();
  return true;
}

/** Keeps the town that `now` gives at once, in place of the one kept
 *  before. Returns whether it is kept. */
export function keepNow(now: () => Town, name?: string): boolean {
  return !stopped && store(now(), name) === true;
}

/** Keeps the town every now and then, and when the page is hidden or
 *  closed. `now` gives the town as it is, or null while it is not to be
 *  kept. `kept` hears each time whether it fitted in the browser's
 *  storage. */
export function keepTown(now: () => Town | null, kept: (fitted: boolean) => void) {
  const keep = () => {
    const town = stopped ? null : now();
    const fitted = town && store(town);
    if (fitted !== null) kept(fitted);
  };
  setInterval(() => {
    if (!document.hidden) keep();
  }, EVERY);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) keep();
  });
  window.addEventListener('pagehide', keep);
  // A page that the browser brings back whole, as on Back, may hold a town
  // that another has since taken the place of. It loads again, to open the
  // town that is kept now, and does not keep its own as it goes. A game
  // that is not being kept writes over nothing, and stays.
  window.addEventListener('pageshow', (event) => {
    if (!event.persisted || stopped || now() === null) return;
    stopped = true;
    location.reload();
  });
}

/** Whether the browser keeps a town, one that opens or not. */
export function townKept(which: 'current' | 'regular' = 'current'): boolean {
  try {
    if (which === 'regular') return localStorage.getItem(currentKey()) !== null;
    return storage().getItem(active) !== null;
  } catch {
    return false;
  }
}

/** How many people live in the town that is kept, or null if none is
 *  kept or what is kept does not say. */
export function keptPeople(): number | null {
  try {
    const people = JSON.parse(storage().getItem(active) ?? 'null')?.people;
    return Number.isFinite(people) ? people : null;
  } catch {
    return null;
  }
}

/** Files have to be complete. Local recovery is more forgiving of a
 *  missing population or a bad camera in an old save. */
export function readFile(value: string) {
  const { people, camera, game, name } = JSON.parse(value);
  if (!Number.isSafeInteger(people) || people < 0 || !game || typeof game !== 'string') throw new Error();
  if (name !== undefined && (typeof name !== 'string' || name.length > NAME_LIMIT)) throw new Error();
  const town = read(value);
  if ((camera !== null && !town.camera) || toText(town.game) !== game) throw new Error();
  return { town, name: name?.trim() };
}

export interface Slot {
  key: string;
  current: boolean;
  name: string;
  value: string;
}

export function slots(): Slot[] {
  return Object.keys(localStorage).filter(isSlot).map(key => {
    const value = localStorage.getItem(key)!;
    return { key, current: key === active, name: nameOf(value) || 'My town', value };
  }).sort((a, b) => a.name.localeCompare(b.name));
}

/** A copy or import always gets a fresh key. When keeping a linked map,
 *  adopt it only after both writes succeed. */
export function addTown(town: Town, name: string, adopt = false) {
  let key: string;
  do {
    key = SLOT + crypto.getRandomValues(new Uint32Array(1))[0];
  } while (localStorage.getItem(key) !== null);
  const value = townFile(town, name);
  localStorage.setItem(key, value);
  if (!adopt) return;
  try {
    localStorage.setItem(ACTIVE, key);
  } catch (error) {
    localStorage.removeItem(key);
    throw error;
  }
  active = key;
  previous = value;
  activeName = name;
}

/** Save the current game before making a fresh playtest the active town. */
export function startPlaytest(town: Town, name: string, now: (() => Town) | null) {
  if (currentKey() !== active) throw new Error('changed');
  if (now && !keepNow(now)) throw new Error('save');
  addTown(town, name, true);
  // The old page must never autosave over the new copy.
  stopped = true;
  location.replace(location.pathname);
}

/** Only remove the exact save shown in the confirmation. */
export function removeTown(slot: Slot) {
  if (slot.current || slot.key === currentKey() || localStorage.getItem(slot.key) !== slot.value) {
    throw new Error('changed');
  }
  localStorage.removeItem(slot.key);
  localStorage.removeItem(slot.key + '.opening');
}

/** Do not let the departing page save again after choosing another town. */
export function switchTown(slot: Slot, now: (() => Town) | null) {
  if (localStorage.getItem(slot.key) !== slot.value) throw new Error('changed');
  if (now && !keepNow(now)) throw new Error('save');
  localStorage.setItem(ACTIVE, slot.key);
  stopped = true;
  location.replace(location.pathname);
}
