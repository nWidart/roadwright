// The player's town, kept in the browser between visits: one town, with
// the map it is on and where the camera was. It is kept now and then while
// the game runs, and when the page is hidden or closed. The game works the
// same, with no town to come back to, where the browser keeps nothing.
//
// Local storage is used because it writes at once, which a page that is
// closing needs. It holds text, so the bytes of the game go in as base64.

/** Where the town is kept. */
const STORE = 'roadwright.town';
/** Set from when a town is opened until the game next keeps a town. If it
 *  is still set when the page opens, the game crashed on that town. */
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

/** Whether the simulation has crashed. What it would write out then is
 *  not to be trusted, so the town as last kept stays. */
let crashed = false;
window.addEventListener('error', (event) => {
  if (event.error instanceof WebAssembly.RuntimeError) crashed = true;
});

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
 *  Gives 'none' if no town is kept, and 'failed' if the one kept cannot be
 *  opened, or crashed the game when it was last opened. A town that fails
 *  stays where it is until another is kept in its place. */
export function openTown<Game>(load: (game: Uint8Array) => Game): { town: Town; game: Game } | 'none' | 'failed' {
  let kept: string | null;
  try {
    kept = localStorage.getItem(STORE);
    if (kept === null) return 'none';
    if (localStorage.getItem(OPENING) !== null) return 'failed';
  } catch {
    return 'none';
  }
  try {
    localStorage.setItem(OPENING, '1');
  } catch {
    // No room for the mark: the town is opened without it.
  }
  try {
    const town = read(kept);
    return { town, game: load(town.game) };
  } catch {
    return 'failed';
  }
}

/** Keeps `town` in place of the one kept before. Returns whether it
 *  fitted, or null where the browser keeps nothing for the page. A town
 *  that does not fit leaves the one kept before as it was. */
function store(town: Town): boolean | null {
  try {
    // The game has run this far without a crash.
    localStorage.removeItem(OPENING);
    localStorage.setItem(STORE, JSON.stringify({ ...town, game: toText(town.game) }));
    return true;
  } catch (error) {
    return error instanceof DOMException && error.name === 'SecurityError' ? null : false;
  }
}

/** Keeps the town every now and then, and when the page is hidden or
 *  closed. `now` gives the town as it is, or null while it is not to be
 *  kept. `kept` hears each time whether it fitted in the browser's
 *  storage. Returns a way to keep the town at once. */
export function keepTown(now: () => Town | null, kept: (fitted: boolean) => void): () => void {
  const keep = () => {
    const town = crashed ? null : now();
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
  return keep;
}

/** How many people live in the town that is kept, or null if none is. */
export function keptPeople(): number | null {
  try {
    const kept = localStorage.getItem(STORE);
    return kept === null ? null : Number(JSON.parse(kept).people) || 0;
  } catch {
    return null;
  }
}
