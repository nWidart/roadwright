# Roadwright architecture and native app handoff

Based on [web source at 6521e7d](https://github.com/nWidart/roadwright/tree/6521e7d), 13 December 2026.
This document records the v0.3.0 baseline and the plan made at that point.
The [iOS prototype](../ios/README.md) now implements the first offline editor
and JSON transfer. The [Android app](../android/README.md) only shows the
bridge running so far. See [the Android plan](android-plan.md) for the
order of work.

**Build two native clients around the existing Rust simulation.** Players should
be able to build a town offline, sign in later and move it between web, iPhone
and Android. Keep the game loop on the device. Share the rules, save format,
accounts and backup service. Use native screens, input and rendering on mobile.
Capacitor and a WebView wrapper are out of scope.

**First deliverable**

Open a real web export on a phone, draw one road, save,
relaunch offline, then open the result in the web game. Prove that round trip
before building the full tool palette or connecting production accounts.

## What runs where

```text
Browser                             iOS and Android (planned)
TypeScript + PixiJS                  Swift + Kotlin, native map views
IndexedDB                            App-private saves and upload queue
       |                                      |
   wasm-bindgen                         UniFFI bindings
       |                                      |
       +----------- Rust sim on device -------+

Each client independently calls the same Supabase project over HTTPS
    Auth         sign-in, session and user ID
    Storage      private JSON backups in towns
    Postgres     storage policies and town_backups() history
```

Cloudflare Pages serves the static web build. It never advances a simulation.
Mobile builds bundle their own engine and assets. There is no game server,
Docker service or separate mobile database to deploy for this design.

| Area | Existing implementation | Mobile work |
| --- | --- | --- |
| Rules and simulation | [sim](../sim/src/lib.rs) owns roads, drivers, junctions, town growth, budgets and persistence. | Link the same crate and [tuning files](../tuning). Keep units in metres and seconds. |
| Web adapter | [wasm](../wasm/src/lib.rs) wraps the simulation and adds editor state, undo, previews and display data. | Move reusable logic into shared Rust modules as features need it. Keep browser types in the web adapter. |
| Native adapter | [roadwright-native](../native/src/lib.rs) exposes a game handle with a mutex around the world and town. | Expand the API in small increments. There is no mobile renderer, road tool or store project yet. |
| Presentation | [Browser app](../app/src) handles input, camera, drawing, menus, audio and browser storage. | Build platform views. Use the [design system](design-system.md) and [player guide](playing.md) as references. |
| Online services | [Auth and backups](../app/src/towns/cloud.ts) use Supabase directly. | Match the protocol below and test it with a separate development project. |

## Starting the native work

The existing bridge can create a generated map from a 32-bit seed, advance
up to a 16-bit step count, report tick, people and vehicle counts, save binary
bytes and restore a game. Restore returns no handle for invalid bytes. See
the actual calls in [Swift](../native/check.swift) and [Kotlin](../android/game/src/test/kotlin/com/playroadwright/game/BridgeTest.kt).
These examples exercise the host library. They do not launch a mobile app.

Run from the repository root on macOS with Xcode and Rust. For Kotlin, see
[the Android guide](../android/README.md).

```sh
cargo test -p roadwright-native
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
scripts/native.sh
```

[The script](../scripts/native.sh) generates bindings under `target/mobile`,
runs the Swift example and builds arm64 iOS device and simulator libraries.
`scripts/android.sh` runs the Kotlin example and builds the Android
libraries. Regenerate bindings and libraries from the same
commit. Package the iOS libraries and generated header/module map for Xcode,
and the Android shared library, generated Kotlin and JNA runtime for Gradle.
Keep generated files out of source control.

On 13 December 2026 the Rust bridge tests, Swift and Kotlin host checks,
arm64 iOS builds and Android Rust check passed on macOS at this baseline.
The Android NDK was unset. Android linking and on-device behaviour remain
unverified.

### Proposed client design

- Use SwiftUI for iOS menus and Jetpack Compose for Android menus. Embed a
  dedicated map surface. Choose a renderer after measuring a representative
  town on both platforms. Start with a top-down map and leave 3D for later.
- Give one simulation worker ownership of each game. Queue input in order,
  advance fixed simulation ticks in batches and pause when backgrounded.
  Keep UI work off the simulation thread. Bound catch-up after a long pause.
- Add a bulk map snapshot for terrain, roads and buildings, then a smaller
  update for moving vehicles. Send stable IDs, coordinates and a revision.
  Avoid per-car calls across UniFFI. Invalidate affected geometry on edits.
- Start with preview, commit, cancel and undo for one road. Reuse snapping,
  cost and legality checks from [the editor](../sim/src/editor.rs) and
  [web road tool](../wasm/src/road_tool.rs). Keep preview and commit on the
  same simulation revision. Test dragging, tap-to-place, pinch and cancellation.
- Use app-private files plus a transactional index such as SQLite for local
  slots and pending uploads. Persist a complete new revision before retiring
  the previous one. Save during play and on backgrounding. Resume pending
  work on launch or reconnect. A network failure must never block local play.

### Layers and previews through the bridge

Read these from Rust and draw them. Do not work the figures or the words out
again in Swift or Kotlin. Positions are map metres with y pointing down, and
heights are in levels: multiply by `MapDetails.level_height` for metres.
Colours are `0xRRGGBB`. An empty text or `None` means that there is nothing to
show. A client that never calls one of these pays nothing for it.
[Flat map art](#flat-map-art) says in what order to paint all of the map, and
[when to read each thing again](#when-to-read-again).

| Export | Record, fields and units | Web source | Phone view |
| --- | --- | --- | --- |
| `freight_links()` | `FreightLayer`: `title`, `total`, `hint`, `grouped`, `focused`; `states` with `name`, `colour`, `count`, `alpha`; `links` with the two ends and the control point of a curve, its middle, `state` (a place in `states`) and `caption`. `inspect` picks the focused building. | `map/logistics.ts` | Logistics layer: iOS `OverlayView`, Android `OverlayPainter` |
| `environment_field(left, top, right, bottom, mode, proposal)` | `FieldPicture`: `ground` (`left`, `top`, `side`, m), `pixels` a side, `rgba` bytes with alpha multiplied in, `hint`, `revision`. `None` under the old rules. Do not call it while the layer is off. | `map/environment-field.ts` | Noise and air layers, and the building tool |
| `environment_revision(mode)` | A number. Paint again when it is not `FieldPicture.revision`, or when `field_covers(ground, …)` says no for the visible part. | `map/environment.ts` | The same |
| `emissions_now(x, y)` | A text for the building at a point | `inspection/building-panel.ts` | Building card |
| `building_potential(model)` | `air` and `noise` strength, `air_radius` and `noise_radius` in m | `tools/influences.ts` | Building catalogue |
| `map_reading(x, y, zoom, layer)` | `MapReading`: `kind`, `title`, `detail`, `status`, `tone`, `line` (x, y pairs to outline), `levels`, `width` in m. `layer` is a `ReadingLayer`. `zoom` is screen points for each metre. Show it after a hold of 450 ms and read it again each second. The entry `Map readings` of `help_topics` tells the player about it. | `inspection/map-tip.ts` | A bubble on the map |
| `road_notes()` | `RoadNotes`: `notes` with `x`, `y`, `text`, `opacity`; `least_zoom`, `most_far_out`, `hide_while_building`. Place the newest first. Leave out a label that would cover a plot of `TownMap.buildings`, another label or the controls. | `map/road-notes.ts` | A label on the map |
| `lost_time_rings()` | Up to three `LostTimeRing`: `x`, `y`, `level`, `lost`, `share` 0 to 1, `colour`, `rank`, `name`, `label` | `map/lost-time.ts` | Traffic and congestion layers |
| `finished` in `StreetTarget`, `StreetPreview`, `LayoutPreview`, `RoadPlan` and `ClipboardPreview` | `FinishedPlan`: `roads` (line, a height for each point, `width` m, `speed` m/s, lanes and edges), `slips`, `turns`, `bus_lanes`, `bridges`, `ruler`, `marks`, `width_bar` at a moving end, `buildings` with their `effect`, `pass`, `chips`, `level`. An end with a bar has no mark. A preview that is refused has it too. | `tools/preview.ts`, `map/road-plans.ts` | Every road tool that shows a plan |
| `BuildingSite.placing` | `PlacingNotes`: `chips` with `text` and `tone`; `reach` circles with `radius` in m and `noise` | `tools/construction.ts`, `tools/influences.ts` | Building tool |
| `place_in_row(x, y, model)`, `end_building_row()` | `BuildingRow`: `built`, `placed`, `chips`, `remaining`. The whole drag is one undo step. A preview or a running town leaves the row open, and any other edit ends it. The second call gives the closing words. | `tools/construction.ts` | Building tool |
| `map_details()` | `MapDetails`: `arrows` (for each shape its count of points, 1 light or 0 dark paint, deck, then x, y, height), `directions` with a `road` and its `arrows`, `raised`, `raised_junctions`, `level_height`, `sidewalks`, `sidewalk_width`, `parking_plots`, `shelters`. Read it off the main thread. Paint light arrows in `PAPER` at 94% and dark ones in `INK` at 57%. | `map/lanes.ts`, `map/decks.ts`, `map/clearing.ts`, `transit/shelters.ts` | The town map |
| `highway_at(x, y)` | The `road` of one of the `directions` | `tools/editor.ts` | Road tool: show all with the road or junction tool, or else the touched one |
| `Parking` | An object that lasts as long as its town. `set_lots(…)` takes the bays of each plot on the map, after each change of the buildings. `vehicles(street_life)` gives `positions` and `motion` as in `Status`, so the vehicle layer can draw them. While somebody still turns in, a map that draws many frames for each look can ask for the rest once with `standing(street_life)`, and per frame only for `arriving(time)`. | `map/parking.ts` | The town map, only while lots show |
| `closed_buildings()` | Places in `TownMap.buildings`. Empty for now, as no building closes by itself any more. | `map/scene.ts` | The town map, in grey |
| `street_life(left, top, right, bottom)` | `StreetLife`: `parked` (plot, paint), `arrivals` (plot, paint, class, x, y, heading, time), `queues` by `BusShelter.index`, `time` in s. `waiting_places()` gives the seats and coats of the tilted view. The flat map draws `people` of `art.json` instead. | `map/parking.ts`, `transit/shelters.ts` | The town map, only while lots or shelters show |
| `Status.raised`, after `enable_raised_traffic()` | For each vehicle off the ground: its place in `positions`, then its previous and current height. Blend the two heights as you blend the positions, then draw the vehicle on the deck that is the number of `deck_starts()` at or below its height. | `map/scene.ts` | iOS vehicle layer, Android `TrafficView` |
| `open_lights(node)`, `lights_now(node)` | `LightsNow`: `current`, `stage`, `left` s, `cycle`, `sample`, `sample_seconds`; `phases` with `active`, `status`, `turns`, `queue`, `green`, `used` 0 to 100, `share`, `before`. Call the first when the panel opens, then the second while it is open. | `junctions/lights-dialog.ts`, `junctions/signal-readings.ts` | `SignalControls` |
| `JunctionView.state` | A sentence: default, changed by the player, or `No automatic turn at 25°…` | `junctions/junction-panel.ts` | `JunctionPanel` |

On an M3 Max, a release build of Alderhaven with 1,630 vehicles sends
258 floats in `Status.raised`, against 8,150 in `positions`. `street_life` for
400 by 800 m takes about 0.1 ms. `map_details` takes about 10 ms, so read it
only after a change. A new field takes 0.3 ms for air and 3 to 5 ms for noise.

## Flat map art

`scripts/ios.sh` and `scripts/android.sh` run [map-art.mjs](../ios/map-art.mjs),
which runs the web map's own drawing code and shaders in Bun and writes down
what they paint. The result is the folder `MapArt` in both apps. What depends
on the town comes from [scenery.rs](../native/src/scenery.rs) instead. All
lengths are metres on the map, angles are radians, colours are whole numbers
of the form 0xRRGGBB, and `zoom` is points per metre, as in the browser.

Paint from the ground up, in the order of this table.

| What | File or export | Format | Web source | How to draw it |
| --- | --- | --- | --- | --- |
| Grass and meadow | `ground.grass` in `art.json`, `grass*.png`, `meadow*.png` | Colour and layers | `map/grass.ts` | Fill the screen with the colour, then lay the layers. |
| Fields, water, mountains | `Game.country()` | Coats | `map/fields.ts`, `map/water.ts`, `map/scenery.ts` | Lay the coats in order. Never changes. |
| Verges, bridges over water | `Game.roadside()` | Coats | `map/roadside.ts`, `map/roads.ts` | Lay its `coats` in order. |
| Lots and buildings | `lots.json`, `lot_look(design, facing)` | Fills for each look | `map/buildings.ts`, `map/lots.ts` | See below. The web paints the ground of every lot under the roads and the building over the cars. A lot has no fill over the road, so one picture does. |
| Roads and lines | `Game.map()`, `roads` in `art.json` | Colours, widths, dashes | `map/road-paint.ts`, `map/roads.ts` | Stroke every road `kerb` wider on each side in INK, then the surfaces, then the `markings` in order. Paint faster roads over slower ones. `raised` of a surface is its colour one level up, then two, for a road that is not in `Game.raised_decks()`, such as a plan. |
| Asphalt | `ground.asphalt`, `asphalt.png` | Layers, no colour | `map/asphalt.ts` | Lay it inside the road surface, under the lines. |
| Lane arrows | `arrows` in `map_details()`, then `directions` | Shapes with their deck | `map/lanes.ts` | Only those with deck 0. |
| Traffic and congestion layers | `traffic_lanes()`, `traffic_values(layer)` | | `map/traffic.ts` | Over the arrows and under the vehicles, on the ground. |
| Vehicles | `vehicles` in `art.json` | Coats of shapes | `map/cars.ts` | Those on the ground. The middle of the front bumper is at 0, 0, driving along x. Use `kinds[class].looks[paint % looks.length]`. Below zoom `detailFrom`, draw a plain `length` by `width` box in the `far` colour. |
| Parked cars | `Parking`, with `bays` in `lots.json` and `street_life()` | As vehicles | `map/parking.ts` | After the moving vehicles. |
| Closed workplaces | `closed_buildings()` | Places in `TownMap.buildings` | `map/scene.ts` | Fill the whole plot, with the cars on it, with `CLOSED` at an alpha of 0.7. |
| Noise and air, freight | `environment_field(…)`, `freight_links()` | | `map/environment.ts`, `map/logistics.ts` | Only while the layer is on. |
| Trees | `trees` in `art.json`, `Game.standing_trees()` | Coats of shapes for a crown of radius 1 | `map/scenery.ts` | Lay one coat over every tree before the next coat. Put it at the tree, moved by `x`, `y` times the radius. Turn a `poly` by the tree's turn, but not that offset. |
| Rings and road plans on the ground | `lost_time_rings()`, `finished` of a preview | | `map/lost-time.ts`, `map/road-plans.ts` | The parts on the ground. |
| Raised roads | `Game.raised_decks()` | Coats, surfaces and lines for each level | `map/decks.ts` | One level at a time from the lowest, in the order that `RaisedDeck` gives: `shadow` as one picture at `shadow_alpha`, `coats`, `surfaces`, `joins`, `lines`. Then what belongs to that level: its arrows and directions, its traffic layer, its vehicles from `Status.raised`, its rings and its road plans. |
| Bus shelters | `shelters` in `map_details()` and in `art.json`, `queues` in `street_life()` | Coats of shapes | `transit/shelters.ts` | Put 0, 0 at `kerb_x`, `kerb_y`, and x along `along_x`, `along_y`. Draw from zoom `shownFrom`, at least `leastWidth` points wide. Then lay `people[i]` for each person who waits. |
| Signs and lights, selection, marks of a preview | `signs` in `Game.map()`, `giveWay` under `signs` in `art.json`, `Status.lamps`, `finished` of a preview | | `junctions/signs.ts`, `tools/preview.ts` | Last, over everything, also over the raised roads and all traffic. `giveWay` is a sign of size 1 with its middle at 0, 0, for traffic that goes along x. Turn it by the sign's angle, as `drawControl` does. Turn the priority and stop signs too, but not the bus lane sign. |

Every other colour is in `colours` of `art.json`, by its name in `theme.ts`.

**Two exports with the same data.** Use the first of each pair on the flat map.

- `raised`, `raised_junctions`, `level_height`, `sidewalks`, `sidewalk_width`
  and `parking_plots` of `map_details()` are the same as in `OrbitMap`, which
  only a tilted view needs.
- `raised_decks()` is ready to paint. It is made from `raised` and
  `raised_junctions` of `map_details()`, so do not draw those. `TownMap.surfaces`
  has the same roads with a level at each end: paint all of those as the
  ground roads, and the raised ones again over the trees, as the web does.
- `country()`, `roadside()` and `standing_trees()` are ready to paint. They are
  made from `terrain`, `bridges` and `trees` of `TownMap`, so do not draw those.
  The trees keep off the `sidewalks` already.
- `parked` of `street_life()` has the cars on the lots in view. `Status.parked`
  has those of the whole town, in every step, but it is empty until
  `enable_orbit()`.

**Layers.** Each picture is a square that repeats without a seam. It covers
`metres` on a side, with a corner on the middle of the map (0, 0). For
`fade: [from, to]`, lay it at an alpha of
`low + (1 - low) * smoothstep(from, to, zoom)`, and skip it at 0. When the
picture has a `far` version, use that when a pixel of the screen covers a
metre or more. Pictures are right up to zoom 8, the nearest the phones go.

**Coats from Rust.** `kind` says how to read `shapes`, as written beside
`CoatKind`. Paint the whole coat as one path, so that parts that overlap are
no darker. With a `texture`, lay the layers of that ground inside the same
path (stroke a `Line` with the picture), turned by `angle` about 0, 0. `alpha`
is for the colour and the texture together. A large town has about 0.8
million numbers in `roadside()` and takes some 50 ms, so read it off the main
thread and leave the verges out when the camera is far away.

**Shapes in `art.json`.** Each coat has a `fill`, or a `stroke` and a `width`,
and an `alpha`. A shape is a `box` of x, y, width and height with corners of
radius `round`, an `oval` of x, y and two radii, or a `poly` of x, y pairs.
Lines have a `cap` and a `join`. A `dash` gives the length drawn and the length
left out, from `start` metres along the line. A road has the surface in
`surfaces` whose `colour` is `road_colour(speed)`, also at a speed that no road
is sold with today. Its lines are `light` when that surface has the light `ink`.

From far away the kerb is too thin to see. Under it, stroke an outline of
`farKerb.width` on each side in INK, at an alpha that goes evenly from 0 at
zoom `farKerb.none` to 1 at `farKerb.full`.

**Lots.** Each model has `plots`: first the size of the catalogue, then every
smaller size that the game gives farms, mines and harbours on tight land. Take
the plot whose `width` and `depth` are those of the building, and do not scale
it, as a drive and a parking bay keep their size. Only when no size matches, as
in an old save after someone retuned the sizes, take the closest plot (the
least difference in width and depth together) and scale it to the building.
`lot_look` turns the saved design into a place in the plot's `seeds`, which
gives a place in `looks`, by the same rule as the tilted map on iOS. The
entrance is at the bottom, the middle at 0, 0. Turn the picture by the facing
less a quarter turn. Lay `fills` in order. The light always comes from the
north west, so a pitched roof has five colours instead of a `colour`: take
`front[look.front]` or `side[look.side]`, from what `lot_look` gives. A fill
with `fall` is a shadow: move it by that much on the map, after turning. A
polygon of three numbers is a disc of x, y and radius. `bays`, `heading`,
`loading` and `loadingHeading` say where vehicles stand.

### When to read again

One rule holds for all that the map draws. Four counts say what changed. They
only go up, also with an undo, and count for one `Game`.

| Count | Where to see it | Goes up |
| --- | --- | --- |
| Edits | `scenery_version().edits` | With each edit, undo and redo, also one that moves nothing on the map |
| Roads | `scenery_version().roads` | When a road is laid, changed or removed |
| Buildings | `scenery_version().buildings` and `Status.buildings`, the same number | When a building goes up, comes down or turns. Homes grow without an edit |
| Level | `Status.level` | When the town reaches a new level. That adds tokens to `TownMap.tiles`, and no other count goes up |

| Reading | Read it again when these go up | What it was made from |
| --- | --- | --- |
| `country()` | Never: once for each `Game` | |
| `roadside()` | Roads | Its `roads` |
| `raised_decks()` | Roads | Its `roads` |
| `standing_trees()` | Roads or buildings | Its `version.roads` and `version.buildings` |
| `map()` | Edits, buildings or level | Its `revision` and `building_changes`, and the level that you kept |
| `map_details()` | Edits or buildings | Its `revision` and `buildings` |
| `closed_buildings()` | Buildings, together with `map()` | The buildings that you kept |
| `street_life()` | After each batch of steps, while lots or shelters show | Its `time` |

1. Ask for `scenery_version()` after every edit, undo and redo, and after every
   batch of steps. It is cheap. The batch itself returns `Status.level`.
2. Start the readings that the table names, away from the main thread. Run one
   reading of each at a time. Two results do not say all that they were made
   from. Before you start `map()`, keep the latest `Status.level`. Before you
   start `closed_buildings()`, keep the latest `scenery_version().buildings`.
3. When a result arrives, compare what it was made from with the latest counts:
   `revision` with `edits`, `building_changes` with `buildings`, and the rest
   with the count of the same name. If they differ, drop it and start again.
   Drop it too when the player has opened another town since.

`TownMap.buildings` is the list of the buildings, not a count.
`closed_buildings()` and `parking_plots` go by the place of a building in that
list. Use them only with a `map()` whose `building_changes` is the count of
buildings that they were made from.

The tests keep the two sides together.
[native-scenery.test.mjs](../app/test/native-scenery.test.mjs) fails when the
web's rules for the country or the roadside change. Port the change to
`native/src/scenery`, then run that test with `UPDATE=1`. Changes to colours,
textures and shapes need no work: build the apps again.

Left out, since they follow the road and do not repeat: wheel tracks, gutters,
drains and road studs. The water keeps still, with one direction of ripples
for each river. The web picks from more building designs than the eight
that are baked.

## The save contract

There are three different identifiers. A local slot identifies a town on this
device. A backup ID identifies the history of a linked copy. A revision
identifies one saved state of that copy. The Supabase user ID owns that history.

**The UniFFI bytes are only the inner game.** Exchange the JSON written by
[townFile](../app/src/towns/file.ts), not an IndexedDB record or compressed
local bytes. Use a real export as the first fixture.

| JSON field | Meaning |
| --- | --- |
| `map` | The string `hamlet` or an unsigned 32-bit seed. Load the saved world, even if the generator changes. |
| `camera` | `null` to fit the map, or finite `x`, `y` and positive `zoom`. |
| `people`, `name` | Nonnegative integer population and optional town name, up to 48 UTF-16 code units on web. |
| `game` | Standard Base64 of the raw [Rust save](../sim/src/save.rs). Its first four bytes are the little-endian format number. |
| `designs`, `boarding` | Optional integer arrays for building appearance and bus boarding. Preserve their order and update them with edits. |

At this baseline Rust writes format 24 and reads 8 through 24. Consult
`VERSION` and `OLDEST` for later builds. The app release number is separate.
The bridge still needs APIs for the presentation fields and scenario metadata.
See [web restore](../app/src/towns/session.ts) for how the side data is applied.
A screenshot, account token, undo stack and local slot key do not travel in a save.

Validate imports before touching the active town. The web file picker caps
input at 64 MiB. Check the wrapper, decode and load into a disposable game,
compare population and trial-step that copy as in [the web checker](../app/src/towns/town-check.ts).
Keep the original bytes for the actual restore. On corruption or a newer format,
preserve the file, offer export and explain whether an update is needed.
Store rollout delays make this important even when all clients share one engine.

## How backup and recovery work

1. Save locally first. New towns, copies and imports created while signed in
   get a new backup ID bound to that user. Existing active and named towns
   stay local until the player chooses **Upload**. Sandbox play stays temporary.
2. Persist the intended owner and revision alongside the save. Before retrying,
   compare the signed-in user ID with the owner. Never reassign queued work on
   account change. A successful response for an old revision must not mark a
   newer edit as uploaded or re-enable a stopped backup.
3. Call the authenticated `public.town_backups()` RPC. It returns `path`,
   `saved_at` and `details`, newest first. If the ID and revision already
   exist, reconcile the local receipt. Otherwise upload a fresh JSON object
   into private bucket `towns` at `<user UUID>/<random UUID>.json`.
   Use `application/json`, at most 50 MiB, with metadata `id`, `revision`,
   `title`, `people`, `format` and `build`. Never overwrite another revision.
4. Mark **Local + cloud** only after confirmation. The client keeps the latest
   three versions per backup ID and format. Keep older formats available for
   devices that cannot upgrade yet. See [retention rules](../app/src/towns/cloud-save.ts).
5. **Restore** downloads a revision into a new, unlinked local slot. The player
   chooses **Upload** to start a new history for that copy. Two devices can
   diverge. Show both histories and let the player choose. There is no automatic
   merge or silent replacement. **Stop backup**, sign-out and local deletion
   leave remote objects intact.

For example, upload West from the web, restore it on a phone and rename it West
Mobile. Edit and upload West Mobile. The browser should now show two histories.
Restoring West Mobile must leave the original West playable. If sign-in fails,
use JSON export and import for the same transfer.

## Accounts and operations

- Production uses Supabase project `ienrycujfilsxgwsejfk` and Google Cloud
  project `roadwright`. User records live in Auth. Save files and metadata
  live in Storage. An empty public Table Editor is expected. Review the
  [migration and ownership policies](../supabase/migrations/20261213000100_town_backups.sql)
  and run [access tests](../supabase/tests/access.sql) on a disposable project.
- Use the Supabase user UUID across platforms. Keep only the project URL
  and publishable key in clients. Store mobile sessions in Keychain or
  Keystore-backed storage. Never ship service-role keys, provider secrets
  or deployment credentials. Keep local towns visible after sign-out and
  explain this on shared devices.
- Web uses Google OAuth with PKCE. Google's registered callback is
  `https://ienrycujfilsxgwsejfk.supabase.co/auth/v1/callback`. For mobile,
  use the system browser and PKCE with a verified return link for each app.
  Allowlist those exact destinations in Supabase. Test cold launch, warm
  resume, cancellation, expired sessions and the same user ID on all clients.
  See [Supabase mobile redirects](https://supabase.com/docs/guides/auth/native-mobile-deep-linking)
  and [Google setup](https://supabase.com/docs/guides/auth/social-login/auth-google).
- Before public rollout, confirm domain ownership, HTTPS, Google branding and
  audience, choose bundle and package IDs, and review Apple sign-in, account
  deletion and store privacy disclosures. Apple login is not enabled by this
  plan. Decide how to link identities before offering a second provider.
- The web project uses Cloudflare Pages Direct Upload at
  [play.playroadwright.com](https://play.playroadwright.com/) for the game and
  [playroadwright.com](https://playroadwright.com/) for the website.
  Browser storage is isolated per origin. Keep the last
  [GitHub Pages build](https://nwidart.github.io/roadwright/) available for
  exporting or backing up towns. See [hosting and release steps](hosting.md).
- Work through PRs into protected `main` using Conventional Commits. Only run
  **Release** when requested. It publishes the web build and changelog.
  Native signing, beta distribution and store submission need separate
  release jobs. Record the shared Rust commit and save format in each build.

## Goals, land and money through the bridge

A numbered town follows the rules of the web's generated maps. The bridge
exports these rules once, with the web's words, so a phone only draws them.
An empty text means that the web shows nothing there. "Old" in the last column
names what a phone should stop reading in a numbered town.

| Export | Record fields | Web source | Phone screen |
| --- | --- | --- | --- |
| `Game.generated(seed)`, `generated_play()`, `restore(bytes, generated)`, `open_town(…, generated)` | The flag is not in the save. Pass true when `map` is a number, false for `hamlet` and scenarios. The default is false. | `towns/file.ts`, `session.ts`, `town-check.ts` | New game, town store, import check |
| `progression().card` | `GoalCard`: badge, ready, crossing, goals, goal_count, summary, targets, guide, rows, other_rows | `progress/mission.ts` | Goal card. Old: `objective`, which is None there, and texts built from `mission` |
| `progression().mission.challenge` | tally and done are now the web's from the start of a level. The bridge no longer holds them back until trips are measured. Level 2 still says "Pending" before a day with shifts has ended. The rows of `card` have the words to show, such as "Waiting for trips" | `progress/mission.ts` | Goal card |
| `suggest_street()` | `SuggestedStreet`: from_x, from_y, to_x, to_y, length, cost, label | `progress/street.ts`, `city.ts` | Goal card, "Preview a street" |
| `progression().day_report`, `Midnight.report` | `DayReport`: day, workers, on_time, operating, deliveries, buses, relief, missed, record, title, attendance, paid, note | `progress/pay.ts` | Midnight banner, town overview. Old: `last_day`, `Midnight.result`, `Midnight.worst` and the "$X after $Y upkeep" text |
| `town_glance()` | `TownGlance`: people, vitals, growth, last_day. `TownVital`: title, value, note, layer, trend. There are always four, in this order. A tap shows `layer` on the map, and a second tap clears it. `trend` holds lines from 0 to 1 with y down, and is empty until there are two readings. `GrowthNotes` (title, pace, sum) is only there without city levels. `LastDay`: title, day, result, loss, on_time, share, note, warning, where any text can be empty | `progress/vitals.ts`, `card.ts`, `pay.ts`, `history.ts` | Town overview |
| `queue_advice()` | `QueueAdvice` also has a title and a detail, "At 00:30, 86 s lane delay. …". Read it once when the overview opens, and put it first | `progress/queue.ts` | Town overview, only when there is a queue |
| `road_report()` | `RoadReport`: repair, counts, users, queues, loads, change. Each of `queues` has a `kind`, `BeforeEdit` or `LastRush`: read the report again on a tap and find the queue by it, not by its label | `progress/road-report.ts` | "Road report" in the town overview. Old: `commute_sample()` and `comparison` |
| `road_edits()` | A number that goes up each time a road edit, its undo or its redo starts the comparison of commutes again, but not when people or buildings go | None, the web has no banner | Commute banner: a closed one comes back when this changes, never because a sample is empty |
| `finance_notes()` | `FinanceNotes`: week_title, week, warning, days, forecast, rules | `progress/finances.ts`, `card.ts` | "City finances", beside `accounts` |
| `upkeep` | Daily upkeep in dollars on `StreetPreview`, `RoadPlan`, `LayoutPreview`, `ClipboardPreview` and `RoadRemoval`. `FinishedPlan.chips` says "+$N/day upkeep" after the price already. Write it from this field only where there are no such chips: `RoadRemoval`, and the brush and lane removal of `RoadPlan` | `pay.ts` | Every priced preview |
| `scout_tile(x, y)`, `land_offer()` | `LandScout`: revision, level, title, relief, terrain, sites_note, sites, warning, swaps, tokens, owed, balance, unlock. `LandOffer`: Relief or Site | `progress/land.ts`, `tiles.ts` | Land expansion. Old: "Unlocking land is permanent." |
| `TownMap.land_debt` | Why the next city level gives no token, in a town that owes some after a land advance. Say it in place of "Reach the next city level to earn a tile token." Empty if it owes none | Phones only. The card of a tile has the count, from `progress/land.ts` | Land expansion |
| `buy_tile(…)`, `advance_land(…)`, `exchange_tile(…)` | Pass back revision and level from the card. They return an empty text, or the reason for a refusal | `progress/land.ts` | Land expansion. Old: `unlock_tile`, which does not see a level up |
| `refusal()` | Why the last `undo` or `redo` returned false. Empty when there was nothing to take back | `tools/editor.ts` | Undo and redo buttons |
| `level_up_window(reward)`, `next_unlocks()` | `LevelUpWindow`: kicker, title, money, expand, second_town, goals, buildings, unlocks, pick_tools | `progress/deck.ts`, `unlocks.ts` | Level-up window, "next level" text. Old: `LevelReward.unlocks` and `buildings` |
| `inspect(…).building` | `BuildingNotes`: summary, score, mood, score_label, verdict, reason, products, capacity, emissions, facts, people | `inspection/building-panel.ts` | Building details. Old: texts built from the raw report |
| `bus_reach(x, y)` | `BusReach`: access, commuting | `building-panel.ts` | Building details while Bus demand is on |
| `inspect(…).noise_route` | Points of the observed freight route. Offer "Show freight route" and "Show letter" when it is not empty | `inspection/inspector.ts` | Letter details, inspection map |
| `ResidentLetter` | New: quote, pin_note, progress | `inspection/letters.ts` | Letter details. Old: "N of M quick drives" |
| `area_report()` | The JSON already has arrivals, busVisits and focus. They are null without the rules of numbered maps | `progress/areas.ts` | Area details: an Arrivals column, shop visits by bus, "Show blue ring" |
| `noted_areas()` | `NotedAreas`: report, the text of `area_report()`, and notes, an `AreaNotes` for each saved area: id, borders, no_borders, bus_visits, note. Each border is an `AreaBorderNotes`: name, and counts, a row for each count, "3 in · 2 out". Use it in place of `area_report()` | `progress/areas.ts` | Area details, "Across the border". Old: counts and texts built from the raw report |
| `area_markets()` | `AreaMarketNotes`: name, supply, in the order of the market numbers in `area_report()` | `progress/region.ts`, `areas.ts` | Speciality menu and area details. Old: the market texts on the phones |
| `default_bus_fleet()`, `bus_draft_notes(draft)` | `BusDraftNotes`: stops, reach, transfer, coverage, coverage_change, periods, limit, schedule, no_service, service, wait, advice, break_even, fare, peak, fleet, fleet_in_schedule, payment, payment_on_save, short, can_save, can_use_schedule. The draft is a `BusProposal` | `transit/finance.ts`, `timetable.ts`, `buses.ts`, `schedule.ts` | Bus planner and schedule |
| `bus_line_notes(id)` | `BusLineNotes`: status, problem, unfunded, service, town_fleet, money, tip, buses, off_duty, times, round_trip, direct_reach, transfer_reach, resume, short, pause_question, delete_question, resume_question | `transit/manager.ts` | Line manager |
| `bus_line_page(id)` | `BusLinePage`: lines, notes, step. The same as `bus_lines()`, `bus_line_notes(id)` and `bus_move(id)`, from one look at the lines. Use it for a line page that stays open, and no more than once a second: it plans the route again | `transit/buses.ts` | Line manager |
| `bus_stop_notes()`, `bus_stop_board(id)` | `BusStopNotes`: id, name, x, y, lines, status. `BusStopBoard`: unassigned, arrivals, idle, waiting, transfers, summary, summary_status | `transit/arrivals.ts`, `stops.ts` | Stop list, stop details, stop card on the map |
| `bus_history(id)`, `bus_lines()`, `bus_plan(…)` | The JSON already has every field of the six charts, stop pressure, peak loads and shopping trips. A test keeps them | `transit/performance.ts`, `schedule.ts` | Bus performance, schedule |
| `bus_line_at(x, y, reach, selected)` | The line that a tap on the map means, or `None`. A second tap at the same place gives the next line there. Ask after the stops, and not while one line shows alone | `transit/buses.ts` | A tap on the map with Transport open |
| `bus_report(id)` | `BusReport`: summary, days, rules, guide. `BusReportDay`: day, title, partial, money, money_note, trips, figures, recording, pressure, no_pressure. The first six figures are the charts | `transit/performance.ts` | Bus performance. Old: texts built from `bus_history` |
| `bus_schedule(draft)` | `BusSchedule`: periods, hours, legend, no_demand. Each period has its label and what plus, minus and a longer gap change it to. The draft is a `BusProposal` | `transit/schedule.ts` | Periods and demand chart of the schedule |
| `new_bus_line(copy)`, `save_bus_line(draft, name, colour)`, `bus_move(id)` | `NewBusLine`: name, colour. Pass the number of a line to copy it, or 0. `BusMove`: bus, targets, wait | `transit/buses.ts`, `manager.ts` | New line, copy line, saving a draft, moving a bus |
| `street_voice(left, top, right, bottom)` | `StreetVoice`: sound (Door, Steps, Mill), pan | `audio/street.ts` | Street sounds |
| `town_file_notes(people, bytes)` | `TownFileNotes`: people, size. Pass no people for a file that nobody can read | `towns/library.ts` | Saved games: "12 people · 34 KB" |
| `grown_homes()` | `GrownHomes`: count, x, y | `map/scene.ts` | The sound of a home that grew by itself |
| `help_topics(numbered, tilt, query)` | `HelpTopic`: title, entries. `HelpEntry`: name, detail. The words are for a finger, and fit the names on the phones | `help.ts` | Help |

For letter sounds, compare the writers in `ResidentMail.open` and the texts in
`thanks` with the last look. The first look after a load is not news.

## Delivery and acceptance

| Milestone | Evidence to hand back |
| --- | --- |
| 1. Engine and local play | Run both host checks, then demonstrate the first deliverable on a physical device. Record the device, build and frame times. |
| 2. Interoperability | Repeat web → iOS → Android → web with a named town, a scenario and a large town with buses. Check camera, designs, boarding, population and the next simulation ticks. Test a corrupt file and an unsupported version. |
| 3. Account and recovery | Use two test accounts. Interrupt uploads, switch accounts, reconnect and restore an earlier version. Verify isolation, retry, retention, sign-out and no loss of local edits. |
| 4. Store readiness | Test background termination, storage exhaustion, update from an older app and independent web/mobile rollout. Complete signing, privacy review and beta testing on both platforms. |

Run `scripts/check.sh` for core, web and replay checks, then
`scripts/check-cloud.sh` for simulated authentication and backups.
[Replay](../scripts/replay.mjs) compares the Rust example with WASM for
16 game days and 32 seeds. It does not exercise a phone, the full JSON
wrapper or real OAuth. Keep those as separate acceptance checks.
