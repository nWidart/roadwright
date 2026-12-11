// The numbers the game is tuned by, from the files of `tuning/` at the top
// of the project: one for each page of the admin panel. The simulation was
// built with the files as they were then; handing it the files as they are
// now means a change to one shows at the next page load, with no new build
// of the simulation. See `sim/src/tuning.rs`.

import buildings from '../../tuning/buildings.json';
import levels from '../../tuning/levels.json';
import freight from '../../tuning/freight.json';
import { set_tuning } from './pkg/sim_wasm.js';

/** The files, by the page of the admin panel that changes them. */
export const tuningFiles = { buildings, levels, freight };
export type Files = typeof tuningFiles;
export type Page = keyof Files;

export const PAGES = Object.keys(tuningFiles) as Page[];

/** Tunes the simulation by `file`, the file of `page`. Says what is wrong
 *  with it, or nothing if it fits. */
export function tune(page: Page, file: unknown): string {
  return set_tuning(page, JSON.stringify(file));
}

/** Tunes the simulation by every file as it is now. A file that does not
 *  fit is left out, and the game keeps the numbers it was built with. */
export function tuneAll() {
  for (const page of PAGES) {
    const wrong = tune(page, tuningFiles[page]);
    if (wrong) console.error(`tuning/${page}.json does not fit: ${wrong}`);
  }
}
