// Towns for the browser check of the letters, as the browser keeps a
// town. The first hamlet as it starts writes no letter, and a town that
// does takes days to get there. So the simulation runs here, outside the
// browser, where a day takes a moment: the same game that the page plays,
// by the same rules, stopped a little short of its news. The page opens
// the town and plays on to the news itself.
import { readFileSync } from 'node:fs';

const pkg = new URL('../src/pkg/', import.meta.url);
/** How many steps short of its news a town is left: some seconds of play. */
const SHORT = 200;
/** The most days a town is given to get to its news. */
const MOST_DAYS = 20;
/** How far apart the pins of the full town are at the least, m: wider
 *  than a pin at the zoom of the check. */
const PINS_APART = 15;
/** The numbers `Sim.buildings` gives for each building. */
const PER_BUILDING = 6;
/** Lanes like those of `maps::hamlet_with_lanes`, straight: a main street
 *  from west to east in three pieces, a lane north from its first junction
 *  and a lane south from its second. A new hamlet has no roads. */
export const LANES = [[[20, 560], [140, 500]], [[275, 470], [140, 500]], [[400, 500], [275, 470]], [[210, 335], [140, 500]], [[305, 600], [275, 470]]];
/** A point on each lane of `LANES` that ends at the main street, close to
 *  where it does. With no sign, a lane from the right of the main street
 *  would go first there (art. 12.3.1). */
const STEMS = [[148, 482], [280, 490]];

/** Three towns, each as the text that the page keeps in the browser.
 *
 *  - `before`: nobody has written yet, and someone is about to. `said` is
 *    their letter.
 *  - `nearly`: that letter is open and a little short of its answer.
 *    `quick` is how many quick drives it counts so far, and `thanked` is
 *    the thank-you. `home` is where on the map its writer lives, `homeName`
 *    what their home is called, and `pin` where the slow stretch of their
 *    way is, m.
 *  - `full`: a town with more homes and other places of work, left alone
 *    until as many letters are open as can be. `fullHome` and `fullPin`
 *    are the home and the pin of the oldest of them. No two of its pins
 *    stand on one spot and no two of its writers share a home, so that the
 *    check can point at one pin and pull down one home.
 *
 *  With them come the rules of the game that the check tells of, read
 *  from the game and not copied: `drives`, the quick drives in a row that
 *  answer a letter, `pays`, the money an answer pays, and
 *  `most`, the most letters that are open at once. */
export async function letterTowns() {
  const wasm = await import(new URL('sim_wasm.js', pkg));
  wasm.initSync({ module: readFileSync(new URL('sim_wasm_bg.wasm', pkg)) });
  const most = (MOST_DAYS * 240) / wasm.step_seconds();
  const names = Array.from({ length: wasm.model_count() }, (_, model) => wasm.model_name(model));
  const model = (name) => {
    const found = names.indexOf(name);
    if (found < 0) throw new Error(`no building is called ${name}`);
    return found;
  };
  /** Each building: where it is, m, and the name of its model. */
  const buildings = (sim) => {
    const values = sim.buildings();
    return Array.from({ length: values.length / PER_BUILDING }, (_, at) => {
      const [x, y, , kind] = values.subarray(at * PER_BUILDING);
      return { x, y, name: names[kind] };
    });
  };
  /** Where the home of the letter at `place` in the list is, and where
   *  its pin is, m. */
  const where = (sim, place = 0) => {
    const values = sim.letters().subarray(place * wasm.floats_per_letter());
    return { home: Array.from(values.subarray(0, 2)), pin: Array.from(values.subarray(4, 6)), quick: values[10] };
  };

  /** The first hamlet with its lanes, everything unlocked, a road of the
   *  player's east from the main street, a yield sign on each lane that
   *  ends at the main street, and `built`, each the place of a building and
   *  the name of its model: the town grows for the jobs, and the early
   *  shift fills its streets. */
  const grown = (built) => {
    const sim = new wasm.Sim();
    // Unlocked, the town has no cards to put up and grows by itself.
    sim.unlock_everything();
    const [reach, speed] = [6, 30 / 3.6];
    for (const [from, to] of [...LANES, [[400, 500], [560, 560]]]) {
      sim.road_click(...from, reach, false, true, speed);
      if (!sim.road_click(...to, reach, false, true, speed)) throw new Error(`no road from ${from} to ${to}`);
      sim.road_stop();
    }
    for (const [x, y] of STEMS) {
      const [node, road] = sim.approach_at(x, y, reach);
      if (road === undefined) throw new Error(`no lane at ${x}, ${y}`);
      sim.set_sign(node, road, 1);
    }
    for (const [x, y, name] of built) {
      if (!sim.build_place(x, y, model(name))) throw new Error(`no room for a ${name} at ${x}, ${y}`);
    }
    sim.build_end();
    return sim;
  };
  /** What a player might do about the letter, in one go: the town stops
   *  growing, every home but the writer's comes down, and the streets are
   *  empty. */
  const quiet = (sim) => {
    const [x, y] = where(sim).home;
    sim.set_deck_enabled(true);
    for (const building of buildings(sim)) {
      if (building.name.endsWith('residential') && (building.x !== x || building.y !== y)) sim.demolish_building(building.x, building.y);
    }
    sim.clear_traffic();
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

  // Four blocks of homes along the main street, and offices by the road.
  const TOWN = [
    ...[[90, 535], [200, 500], [60, 500], [240, 530]].map(([x, y]) => [x, y, 'Large residential']),
    [470, 560, 'Large office'],
    [510, 512, 'Large office'],
  ];
  // Once to learn how long each piece of news takes.
  const first = grown(TOWN);
  const toLetter = until(first, (sim) => sim.letters().length > 0, 'letter');
  const said = first.letter_notes()[0];
  const { home } = where(first);
  const homeName = buildings(first).find((building) => building.x === home[0] && building.y === home[1])?.name;
  quiet(first);
  const toThanks = until(first, (sim) => sim.thanks().length > 0, 'thank-you');
  const thanked = first.thanks_notes()[0];

  // And again, the same to the step, to stop short of each.
  const second = grown(TOWN);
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

  // Build in this order so the three writers live in different homes.
  const third = grown([
    ...[[170, 430], [130, 460], [100, 490], [90, 535], [200, 500], [240, 530]].map(([x, y]) => [x, y, 'Medium residential']),
    [510, 512, 'Large office'],
    [350, 520, 'Large office'],
    [300, 440, 'Large office'],
    [540, 580, 'Large commercial'],
  ]);
  until(third, (sim) => sim.letters().length === wasm.most_letters() * wasm.floats_per_letter(), 'full set of letters');
  const marks = Array.from({ length: wasm.most_letters() }, (_, place) => where(third, place));
  const apart = (which, least) =>
    marks.every((one, at) => marks.slice(at + 1).every((other) => Math.hypot(one[which][0] - other[which][0], one[which][1] - other[which][1]) >= least));
  if (!apart('pin', PINS_APART) || !apart('home', 1)) throw new Error('two letters of the full town share a pin or a home');
  const { home: fullHome, pin: fullPin } = marks[0];
  const rules = { drives: wasm.letter_quick_drives(), pays: wasm.letter_pays(), most: wasm.most_letters() };
  return { before, nearly, full: kept(third), said, thanked, home, homeName, pin, quick, fullHome, fullPin, ...rules };
}
