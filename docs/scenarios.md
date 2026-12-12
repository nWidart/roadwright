# Desktop scenarios

Choose **Scenarios** next to **Overlays**. The clock stops while you choose.
Each start gives you $6,000 and a town with streets and buildings you can
move, replace or remove. The scenario takes the place of the first level's
two-block drive. The other city goals still apply. Finish Level 1 to win,
then keep playing with the usual rewards.

- **River crossing** (`?scenario=river`). Six residents must have driven
  from home to a job on the other bank. Build a street across the water
  to make a bridge. Moving a home or workplace clears its trip record.
- **Freight district** (`?scenario=freight`). Complete six farm deliveries
  to shops at least 250 m west of the farm. Leave a way for workers to
  reach both farms and get home.
- **Morning peak** (`?scenario=peak`). Get eight office workers in on time
  for shifts on the same day. The count resets at midnight. The offices
  start work between 7:30 and 9:30.

A scenario link starts fresh. As with other map links, building in it
doesn't replace a saved town unless you choose to keep this one instead.
The save includes the challenge and its progress.

## Play checks

Run `cargo test -p sim-wasm scenarios`. The tests use the road tool to
try one bridge and two bridges, two freight roads and a shared route, and
separate commuter routes and a single T-junction. They also move
buildings, undo and redo changes, and reopen games partway through.

With the preview running as described in the README, run
`node tools/browser-check.mjs /path/to/empty-folder scenarios` to check
the picker at three desktop widths and play the river crossing.
