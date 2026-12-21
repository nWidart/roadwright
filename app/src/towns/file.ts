/** The map a town is on: the first hamlet, or the one made up from a seed. */
export type MapName = 'hamlet' | number;

/** The simulation also checks the saved scenario and building deck. */
export function generatedPlay(map: MapName, sandbox: boolean): boolean {
  return !sandbox && typeof map === 'number';
}

/** The place on the map in the middle of the window, m, and how far the
 *  map is zoomed, px per m. */
export interface Camera {
  x: number;
  y: number;
  zoom: number;
}

export interface Town {
  preview?: string;
  /** Cosmetic choices in the same order as the buildings in the save. */
  designs?: number[];
  /** Line and fleet number pairs, including buses waiting at a terminus. */
  boarding?: number[];
  map: MapName;
  scenario?: string;
  /** Null while the map is fitted to the window. */
  camera: Camera | null;
  people: number;
  /** The game, as the simulation writes it out. */
  game: Uint8Array;
}

export const NAME_LIMIT = 48;

export function nameOf(value: string | null): string {
  try {
    const name = JSON.parse(value ?? 'null')?.name;
    if (typeof name === 'string') return name.trim().slice(0, NAME_LIMIT);
  } catch { /* A damaged town can still be downloaded. */ }
  return '';
}

export function townFile(town: Town, name: string) {
  return JSON.stringify({
    map: town.map, camera: town.camera, people: town.people, name: name || undefined,
    designs: town.designs, boarding: town.boarding, game: toText(town.game),
  });
}

function toText(bytes: Uint8Array): string {
  let text = '';
  // A piece at a time: a call takes only so many arguments.
  for (let at = 0; at < bytes.length; at += 0x8000) {
    text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  }
  return btoa(text);
}

/** Read a JSON export or a town from the old browser storage. */
export function read(kept: string): Town {
  const { map, camera, people, game, designs, boarding } = JSON.parse(kept);
  if (map !== 'hamlet' && !(Number.isInteger(map) && map >= 0 && map <= 0xffffffff)) throw new Error('no map');
  const placed = camera && [camera.x, camera.y, camera.zoom].every(Number.isFinite) && camera.zoom > 0;
  return {
    map,
    ...(Array.isArray(designs) && designs.every(Number.isSafeInteger) ? { designs } : {}),
    ...(Array.isArray(boarding) && boarding.every(Number.isSafeInteger) ? { boarding } : {}),
    camera: placed ? { x: camera.x, y: camera.y, zoom: camera.zoom } : null,
    people: Number(people) || 0,
    game: Uint8Array.from(atob(game), (letter) => letter.charCodeAt(0)),
  };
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
