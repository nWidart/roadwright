// The player's town, kept in the browser between visits: one town, with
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

/** Where the town is kept. */
const STORE = 'roadwright.town';
/** Set just before a town is opened, until it has run a short while or
 *  the game next keeps a town. If it is still set when the page opens, the
 *  game is taken to have crashed on that town. */
const OPENING = 'roadwright.town.opening';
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

/** Whether the town is no longer to be kept. The simulation has crashed,
 *  and what it would write out is not to be trusted; or the page is going
 *  back to the town that is kept. That town stays as it is. */
let stopped = false;
window.addEventListener('error', (event) => {
  if (event.error instanceof WebAssembly.RuntimeError) stopped = true;
});

function unmark() {
  try {
    storage().removeItem(OPENING);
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
  let kept: string | null;
  try {
    kept = storage().getItem(STORE);
    if (kept === null) return 'none';
    if (storage().getItem(OPENING) !== null) return 'crashed';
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
    storage().setItem(OPENING, '1');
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
  sessionStorage.removeItem(STORE);
  sessionStorage.removeItem(OPENING);
}

/** Forgets the town that is kept, and keeps nothing more from this page,
 *  which is about to go. */
export function forgetTown() {
  stopped = true;
  try {
    storage().removeItem(STORE);
  } catch {
    // The browser keeps nothing for the page: there is nothing to forget.
  }
  unmark();
}

/** Keeps `town` in place of the one kept before. Returns whether it
 *  fitted, or null where the browser keeps nothing for the page. A town
 *  that does not fit leaves the one kept before as it was, mark and all. */
function store(town: Town): boolean | null {
  try {
    storage().setItem(STORE, JSON.stringify({ ...town, game: toText(town.game) }));
  } catch (error) {
    return error instanceof DOMException && error.name === 'SecurityError' ? null : false;
  }
  // The town now kept has run this far without a crash.
  unmark();
  return true;
}

/** Keeps the town that `now` gives at once, in place of the one kept
 *  before. Returns whether it is kept. */
export function keepNow(now: () => Town): boolean {
  return !stopped && store(now()) === true;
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
    return (which === 'regular' ? localStorage : storage()).getItem(STORE) !== null;
  } catch {
    return false;
  }
}

/** How many people live in the town that is kept, or null if none is
 *  kept or what is kept does not say. */
export function keptPeople(): number | null {
  try {
    const people = JSON.parse(storage().getItem(STORE) ?? 'null')?.people;
    return Number.isFinite(people) ? people : null;
  } catch {
    return null;
  }
}
