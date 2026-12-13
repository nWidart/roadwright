# Roadwright for iOS

The first offline build opens **River crossing**, a JSON export made by the
web game. Connect the two streets, press Play and watch the town. The app
can also import an existing town from Files. This build has straight and
curved streets, building tools, a top-down map and local saves.
Accounts, cloud backups, the other construction tools and store
distribution are still ahead.

## Build on an Apple silicon Mac

Install Xcode, Node.js 22.18 or newer, Rust and the wasm-bindgen version in
[the web crate](../wasm/Cargo.toml). From the repository root run

```sh
rustup target add wasm32-unknown-unknown aarch64-apple-ios aarch64-apple-ios-sim
scripts/ios.sh
open ios/Roadwright.xcodeproj
```

Choose the Roadwright scheme and an iPhone simulator. To try it on an iPhone,
choose a signing team and a development bundle ID in Xcode. The checked-in ID
is for development. Run the script again after changing Rust, tuning or the
web export code. It builds the Swift bindings, example town, building artwork
and arm64 libraries under `target`. Keep them together and out of Git.

[The artwork exporter](buildings.mjs) turns the web game's top-down building
shapes into an Xcode asset catalogue. Run `scripts/ios.sh` after changing
the artwork. The picker, placement preview and town all use one image per
model. Individual roof and garden variations are still saved for the web game.

SwiftUI hosts a UIKit map drawn with Core Graphics. [Session](Roadwright/Session.swift)
orders input and background saves. A Swift actor owns the game and sends map
geometry on load and edits, then vehicle positions during play. The UniFFI
bridge links the Rust library in [wasm](../wasm) directly. This shares the
editor, map data, undo and appearance rules. WebAssembly runs only in the
web half of the build check.

## Draw a road

Press **Build** once. The clock stops. Tap the left street to pin the
start. For a closer look, hold and slide before lifting your finger.
The yellow dot shows where the next segment starts.

- Tap to add a straight segment. Each tap carries on from the last end.
- For a curved bridge, touch above the middle of the river, drag to the
  right street and lift. The dashed lines show how the bend is set.
- Drag from the yellow dot at a dead end for a smooth continuation.
  In open ground you can also trace a bend with your finger.
- Two fingers move and zoom the map. A second finger cancels the current
  drag and keeps the start. Tap the dot or press Back to start elsewhere.
- A valid segment is built on release. Check its price while dragging.
  Red means the street cannot be built. **Undo** refunds the last segment
  and puts the dot back at its start while building.
- **Done** returns to the play controls. Undo stays in the same position.
  Undo history lasts until you reopen the town.

## Place, move and remove buildings

Tap the **house** next to Build. Pick Homes, Shops, Offices or Production
and tap a card to return to the map. Pull up to see the full catalogue.
Tap the name in the toolbar to return to the last category. Swipe down to
keep the current tool. Undo is also available inside the catalogue.

In a deck, each card shows how many you have left. Buildings with none
left stay in place but cannot be selected. River crossing starts with no
cards. **Copy with unlimited buildings** creates a separate
local save and selects a small home. The original stays in Towns. The copy
keeps the road budget, terrain rules and current town layout.

Hold near a street and slide to see where the entrance meets the road.
The preview shows estimated satisfaction, and a circle shows how far a
building affects nearby homes. Red means the site is blocked. Lift to
place one building. Tap another site to place another of the same kind.
Tap the model name in the bar to switch tools.

- **Move building** highlights the building you tap. Tap a new site or
  drag and lift to move it. Back cancels the selection.
- **Remove building** highlights the plot in red. Check the selection
  before pressing **Remove**. Removing a home causes its residents to
  leave town. Undo can restore the structure.
- **Undo** reverses the most recent building or road edit.

## Saves and recovery

Open the menu, tap the folder, then **Import web town**. Each import gets a new
local slot. Tap a town to resume it or its share button to export JSON.
Files are replaced atomically after edits, every 100 ticks during play and
when the app becomes inactive. The most recently opened town resumes on
launch. A failed import keeps the active town. If a local file cannot open,
use its share button to recover the original bytes. Keep an exported copy
before removing the app.

The [round-trip check](roundtrip.mjs) and [Swift host tests](Check.swift)
run in `scripts/ios.sh`. They compare a straight bridge with the web
editor, reload from disk and check another 50 simulation ticks.
They also cover rapid taps, bends, undo, cancellation, damaged files,
future versions, separate slots, zoom and magnifier bounds. Test the
Files picker, real touches, offline relaunch and frame times on a
physical phone separately.
