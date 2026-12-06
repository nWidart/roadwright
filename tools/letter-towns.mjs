// Towns for the browser check of the letters, as the browser keeps a
// town. The first hamlet as it starts writes no letter, and a town that
// does takes days to get there. So the simulation runs here, outside the
// browser, where a day takes a moment: the same game that the page plays,
// by the same rules, stopped a little short of its news. The page opens
// the town and plays on to the news itself.
import { readFileSync } from 'node:fs';

const pkg = new URL('../app/src/pkg/', import.meta.url);
/** How many steps short of its news a town is left: some seconds of play. */
const SHORT = 200;
/** The most days a town is given to get to its news. */
const MOST_DAYS = 20;
/** How far apart the pins of the full town are at the least, m: wider
 *  than a pin at the zoom of the check. */
const PINS_APART = 15;

/** Three towns, each as the text that the page keeps in the browser.
 *
 *  - `before`: nobody has written yet, and someone is about to. `said` is
 *    their letter.
 *  - `nearly`: that letter is open and a little short of its answer.
 *    `quick` is how many quick drives it counts so far, and `thanked` is
 *    the thank-you. `home` is where on the map its writer lives and `pin`
 *    where the slow stretch of their way is, m.
 *  - `full`: a town with one more factory, left alone until as many
 *    letters are open as can be. `fullHome` and `fullPin` are the home
 *    and the pin of the oldest of them. No two of its pins stand on one
 *    spot and no two of its writers share a home, so that the check can
 *    point at one pin and pull down one home.
 *
 *  With them come the rules of the game that the check tells of, read
 *  from the game and not copied: `drives`, the quick drives in a row that
 *  answer a letter, `pays`, the metres of road an answer pays, and
 *  `most`, the most letters that are open at once. */
export async function letterTowns() {
  const wasm = await import(new URL('sim_wasm.js', pkg));
  wasm.initSync({ module: readFileSync(new URL('sim_wasm_bg.wasm', pkg)) });
  const most = (MOST_DAYS * 240) / wasm.step_seconds();
  const places = (sim) => {
    const buildings = sim.buildings();
    return Array.from({ length: buildings.length / 4 }, (_, at) => [buildings[4 * at], buildings[4 * at + 1]]);
  };
  const hamlet = new Set(places(new wasm.Sim()).map(String));
  const factory = Array.from({ length: wasm.model_count() }, (_, model) => wasm.model_name(model)).indexOf('Factory');
  if (factory < 0) throw new Error('no building is called Factory');
  /** Where the home of the letter at `place` in the list is, and where
   *  its pin is, m. */
  const where = (sim, place = 0) => {
    const values = sim.letters().subarray(place * wasm.floats_per_letter());
    return { home: Array.from(values.subarray(0, 2)), pin: Array.from(values.subarray(4, 6)), quick: values[10] };
  };

  /** The first hamlet with a road and factories of the player's at
   *  `factories`: the town grows for the jobs, and the early shift fills
   *  its one street. */
  const grown = (factories = [[430, 534], [470, 526]]) => {
    const sim = new wasm.Sim();
    const [reach, speed] = [6, 30 / 3.6];
    sim.road_click(400, 500, reach, false, false, speed);
    sim.road_click(520, 560, reach, false, false, speed);
    sim.road_stop();
    for (const [x, y] of factories) {
      if (!sim.build_place(x, y, factory)) throw new Error('no room for a factory');
    }
    sim.build_end();
    return sim;
  };
  /** What a player might do about the letter, in one go: everything that
   *  was not in the first hamlet comes down, and the street is quiet. */
  const quiet = (sim) => {
    for (const place of places(sim)) if (!hamlet.has(String(place))) sim.demolish_building(...place);
  };
  /** Runs a town until `news` is true of it, and gives the steps it took. */
  const until = (sim, news, what) => {
    for (let steps = 0; steps <= most; steps++) {
      if (news(sim)) return steps;
      sim.step();
    }
    throw new Error(`no ${what} in ${MOST_DAYS} days`);
  };
  const run = (sim, steps) => {
    for (let step = 0; step < steps; step++) sim.step();
  };
  const kept = (sim) =>
    JSON.stringify({ map: 'hamlet', camera: null, people: sim.progress()[0], game: Buffer.from(sim.save()).toString('base64') });

  // Once to learn how long each piece of news takes.
  const first = grown();
  const toLetter = until(first, (sim) => sim.letters().length > 0, 'letter');
  const said = first.letter_notes()[0];
  const { home } = where(first);
  quiet(first);
  const toThanks = until(first, (sim) => sim.thanks().length > 0, 'thank-you');
  const thanked = first.thanks_notes()[0];

  // And again, the same to the step, to stop short of each.
  const second = grown();
  run(second, toLetter - SHORT);
  if (second.letters().length > 0) throw new Error('a letter too soon');
  const before = kept(second);
  run(second, SHORT);
  const same = second.letters().length > 0 && second.letter_notes()[0] === said;
  quiet(second);
  run(second, toThanks - SHORT);
  if (!same || second.letters().length === 0 || second.thanks().length > 0) throw new Error('the town did not run the same twice');
  const { pin, quick } = where(second);
  const nearly = kept(second);

  const third = grown([[430, 534], [470, 526], [490, 562]]);
  until(third, (sim) => sim.letters().length === wasm.most_letters() * wasm.floats_per_letter(), 'full set of letters');
  const marks = Array.from({ length: wasm.most_letters() }, (_, place) => where(third, place));
  const apart = (which, least) =>
    marks.every((one, at) => marks.slice(at + 1).every((other) => Math.hypot(one[which][0] - other[which][0], one[which][1] - other[which][1]) >= least));
  if (!apart('pin', PINS_APART) || !apart('home', 1)) throw new Error('two letters of the full town share a pin or a home');
  const { home: fullHome, pin: fullPin } = marks[0];
  const rules = { drives: wasm.letter_quick_drives(), pays: wasm.letter_pays(), most: wasm.most_letters() };
  return { before, nearly, full: kept(third), said, thanked, home, pin, quick, fullHome, fullPin, ...rules };
}
