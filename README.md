# Roadwright

A traffic game for the browser. You lay out the roads of a small town and put
up its workplaces and its places to have fun. Homes go up by themselves where
there are jobs to move here for. Every car is a person with a home, a job and
habits, who picks a route from what they remember of the roads.

The name is a working title.

## Layout

- `sim`: the simulation, in Rust. Roads, cars, drivers and the town.
- `wasm`: the bindings that the browser calls.
- `app`: the game in the browser. TypeScript, Vite and PixiJS.
- `tools/browser-check.mjs`: plays the game in headless Chrome, and takes
  screenshots when asked.
- `tuning`: the numbers the game is tuned by, one JSON file for each page
  of the admin panel.

### Finding a feature

Start with the part of the game you want to change. For example, the
Grid tool keeps its clicks in `app/src/tools/grid.ts` and draws the
preview in `app/src/tools/preview.ts`. On the last click, `gridClick` in
`app/src/tools/roads.ts` calls `wasm/src/layouts.rs`. The shape of the
streets is worked out in `sim/src/editor/grid.rs`.

- In `sim/src`, the main files such as `world.rs` and `town.rs` hold
  shared state and run each step. The rules live beside them in folders
  of the same name. Look in `world/give_way.rs` for who waits at a junction
  and `town/trips.rs` for when someone sets off.
- In `wasm/src`, `lib.rs` owns the game and its undo history. Each tool
  or view adds its browser calls in a separate file.
- In `app/src`, `main.ts` starts the game and runs the frame loop.
  `input` handles keys, clicks, drags and pinches. `tools/editor.ts` sends
  each action to the tool in hand. Look in `tools` for roads, buildings
  and brushes, `map` for drawing and the camera, `junctions` for lane and
  light controls, `inspection` for people and buildings, `progress` for
  rewards and statistics and `towns` for saves.
  `game.css` lists the styles in the order they apply.

## You need

- Rust with the `wasm32-unknown-unknown` target.
- `wasm-bindgen` on the command line, the same version as in
  `wasm/Cargo.toml`.
- Node.js.

## Run it

```sh
cd app
npm install
npm run dev
```

The game saves your town in IndexedDB every 30 seconds, when you hide
the tab and when you leave. It reopens the town on your next visit.
The first time you play after the update, it moves older saves from
local storage. It removes the old copies only after the move succeeds.
Keep using the same browser profile and address to see your saves.
With no town to open, it makes up a new map. The numbers of the town name
the map. A link to a map starts a new town on it: `?seed=N` for map N, or
`?map=hamlet` for the first hamlet, the map the browser check plays. A
town on a map from a link is not kept while the browser keeps another: the
game says so once you build in it, with a button to keep it instead.

On desktop, open **Towns** beside **Overlays** to name your town, save a
copy or switch towns. Saving a linked map here gives it its own place.
Copies stay as they are until you open them. Export a town as a JSON file
to keep it outside this browser. Import checks the file and shows the
town before you confirm. It always adds a separate save. The library shows
the size of each saved game after compression. Exported JSON files can
be larger. You can import files up to 64 MiB.

Browser storage still has a limit. If a save fails, export the current
town before leaving. Clearing site data removes all local towns.

On desktop, **Sandbox** beside **Overlays** starts an empty copy of the
map with free roads, unlimited buildings and every tool and tile unlocked.
On a scenario map it starts with the original streets and buildings.
Reloading the tab keeps the sandbox. **Exit sandbox** discards it and
returns to your saved town. Closing the tab also discards the sandbox.

## Highways

Choose **Road** and then **Highways**. The number in the circle is the
speed limit in km/h. The numbers below it are the lanes in each direction.

| Key | Road | Lanes each way | City Level |
| --- | --- | --- | --- |
| 1 | Country road, 90 km/h | 1 | 3 |
| 2 | Expressway, 90 km/h | 2 | 3 |
| 3 | Expressway, 90 km/h | 3 | 4 |
| 4 | Motorway, 120 km/h | 2 | 5 |
| 5 | Motorway, 120 km/h | 3 | 5 |

With **Both sides**, draw down the middle. The two carriageways run in
opposite directions, 18 m apart from centre to centre. Click either road
end or the gap between them to extend an interchange. One undo removes
both sides of the last piece.

Choose **One side** to draw just one carriageway. Flip works as on any
one-way road. You can upgrade or remove each side separately. The country
road always has both directions on a single road.

Hover over an expressway or motorway to see which way traffic goes.
The **Road** and **Junction** tools show directions on all carriageways.
Before a split, a diagonal arrow marks an exit and a double arrow lets
drivers go either way. A bent arrow points out of a lane that ends.

## Motorway interchanges

At City Level 5, open **Layouts** with **I**. Choose **6** for a diamond,
**7** for a cloverleaf, **8** for a partial cloverleaf or **9** for a
trumpet. The diamond and partial cloverleaf serve a local road. The
cloverleaf joins two motorways. The trumpet ends one motorway at another.

Click on open ground, or drag from the centre to turn the layout in 5°
steps. On a straight expressway or motorway, click a carriageway with at least 240 m
of uninterrupted road on each side. The tool follows it and joins the
opposite carriageway if it runs parallel 10 to 32 m away. Each side keeps
its lane count and speed limit through the interchange. With just one
carriageway, it builds the way back. On a pair, point at the other
carriageway to put the trumpet on the other side.

The roads need dry land and space clear of buildings and other roads.
Undo takes the whole interchange away in one step. Each piece can be
extended, changed or removed like any other road.

## Console

Press the key left of 1 (`` ` `` on most keyboards) to open the console,
for testing the game. Type `help` for its commands: `unlock` unlocks every
road and building, `free` turns free build on or off, `budget 1000` adds
1000 dollars, and `restart` starts a new town in place of the one kept.

For a town with traffic already moving, type `playtest 5`, `playtest 10`,
`playtest 18`, `playtest 25` or `playtest 100`. Choose **Start playtest** to open a fresh
copy with normal budgets and missions. The game saves your current town
first. Return to it with **Towns → Open**. If you’re on an unsaved map
from a link, save it in **Towns** before starting the playtest.

| Level | Town | Residents | What to try |
| --- | --- | ---: | --- |
| 5 | Millbrook | 96 | Expand the riverside neighbourhood and connect more industry. |
| 10 | Twin Banks | 275 | Compare the main avenue with the two outer routes. |
| 18 | Westvale | 593 | Follow commuters across three districts and a diamond interchange. |
| 25 | Grand Junction | 951 | Watch traffic leave the motorway at two interchanges and the end ramps. |
| 100 | Alderhaven | 5,663 | Follow the ring road around all 25 tiles. Compare the central cloverleaf with four trumpets, six diamonds and six partial cloverleaves. |

## Admin panel

With `npm run dev` running, open `/admin.html` to tune the game. Each page
changes one file of `tuning`: Buildings changes `buildings.json`, Levels
changes `levels.json`, and Freight changes `freight.json`. The tables under the numbers show what the
change does, such as what each level hands out. Save writes the files, and
the game uses them at its next page load. A change applies to a new game:
start one with `restart` in the console. Only the dev server can save, so
the built game has no admin panel.

To add a page, add its file to `tuning`, read it in `sim/src/tuning.rs`,
and give `app/src/admin` a page for it.

## Check it

```sh
scripts/check.sh
```

This checks the Rust code, builds the game and runs the app's unit tests.
To run just the unit tests after building, use `npm --prefix app test`.

The building report, mission card and light plan get their TypeScript
types from the Rust values sent to the browser. After changing their
fields, run `cargo test -p sim-wasm write_panel_types -- --ignored` and
commit the updated `app/src/panel-types.ts`. If you add a nested type,
include it in `wasm/src/tests/panel_types.rs`. A normal `cargo test`
checks that the file is up to date without writing it. Only tests need
`ts-rs`, so the game builds without it.

CI also opens the first hamlet in muted Chromium, pauses it and picks the
road tool. To run that smoke test after building, install Playwright's
Chromium once, then run the test from the project root.

```sh
(cd app && npx playwright install --no-shell chromium)
npm --prefix app run smoke
```

Playwright Test starts a preview of the built game or uses one already
running locally. Each part of the browser check gets fresh storage. Give
the script a folder for exports and add `shots` to keep screenshots there.

```sh
node tools/browser-check.mjs target/browser shots
node tools/browser-check.mjs target/browser quick
```

The default run covers the town, day's card, letters, short roads, brush
and interchanges. `quick` plays a shorter town check, short roads and the
brush. To run one part, use `desktop` (guidance and missions), `library`,
`settings`, `scenarios`, `sandbox`, `letters`, `card`, `short`, `brush` or
`interchanges`. To include every part, run `cd app && npx playwright test`.

`PORT` sets the preview port (default 4173). Set `CHROME` to the path of a
Chrome executable to use it instead of Playwright's Chromium. Both the
checks and the benchmark mute browser audio.

To measure Playtest 100, start a preview with
`npm --prefix app run preview -- --port 4173 --strictPort` in another
terminal. Run the benchmark alone at 1440 × 900 and double density.
It records animation frame times in `frames.json` through an autosave,
a street pan, the fastest speed, each overlay and a zoom. Add `shots` to
check what the camera saw. Compare runs on the same device and display.

```sh
node tools/benchmark.mjs target/benchmark shots
```

To watch a town without the browser:

```sh
cargo run --release -p sim --example headless
```

The buildings, money and goals of each city level are made by a rule in
`sim/src/progress.rs`, the same in every game. To see what the first 100
levels hand out:

```sh
cargo run -p sim --example levels 100
```

When traffic locks up in a player's town, have them export the town from
**Towns**, then run it and see who waits for what.

```sh
cargo run --release -p sim --example jam -- path/to/town.json
```
