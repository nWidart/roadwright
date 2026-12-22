/** How many looks of a building the phones have. The flat lots and the solid
 *  buildings of orbit.mjs go by the same seeds, so that a home keeps its
 *  shape when the player tilts the map. `lot_look` picks one of them. */
const SEEDS = 8;

/** What `make` gives for each seed: which of the looks each seed has, and
 *  every look once. */
export function looksBySeed(make) {
  const looks = [], seeds = [];
  for (let seed = 0; seed < SEEDS; seed++) {
    const key = JSON.stringify(make(seed));
    const index = looks.indexOf(key);
    seeds.push(index < 0 ? looks.push(key) - 1 : index);
  }
  return { seeds, looks: looks.map(key => JSON.parse(key)) };
}
