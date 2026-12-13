# Roadwright for iOS

The first offline build opens **River crossing**, a JSON export made by the
web game. Connect the two streets, press Play and watch the town. The app
can also import an existing town from Files. This build has one straight
street tool, a top-down map and local saves. Accounts, cloud backups, the
other construction tools and store distribution are still ahead.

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
web export code. It builds the Swift bindings, example town and arm64 libraries
under `target`. Keep them together and out of Git.

SwiftUI hosts a UIKit map drawn with Core Graphics. [Session](Roadwright/Session.swift)
orders input and background saves. A Swift actor owns the game and sends map
geometry on load and edits, then vehicle positions during play. The UniFFI
bridge links the Rust library in [wasm](../wasm) directly. This shares the
editor, map data, undo and appearance rules. WebAssembly runs only in the
web half of the build check.

## Compare the two controls

Try the same crossing in portrait, undo it, then repeat in landscape. The
clock pauses for editing. A preview never spends money.

A single bar sits at the bottom of the map. The menu and the street tool
replace the controls on its right. **Undo** always holds the second spot.
It clears any draft based on the old roads before reversing a built street.
Press **Street**, then tap the mode name to switch between **Aim** and
**Draw**.

- **Aim** lets you slide the map under a ring or tap to centre it. The dot
  shows the snapped point. Find the left street, press **Start**, then
  move the target to the right street. Check the bridge length and price.
- **Draw** lets you drag between the streets or tap both ends. A magnifier
  follows a drag. Use two fingers to move the map while drawing.
- **Build** confirms the preview. **Back** clears the draft. Changing modes
  also clears it. **Undo** refunds the cost until you reopen the town.

Both modes are experimental. Compare how often the first touch lands on
the intended street, how many corrections it takes and how much of the
junction stays visible under a thumb. Check short streets and crowded
junctions before choosing a default for release.

## Saves and recovery

Open the menu, tap the folder, then **Import web town**. Each import gets a new
local slot. Tap a town to resume it or its share button to export JSON.
Files are replaced atomically after edits, every 100 ticks during play and
when the app becomes inactive. The most recently opened town resumes on
launch. A failed import keeps the active town. If a local file cannot open,
use its share button to recover the original bytes. Keep an exported copy
before removing the app.

The [round-trip check](roundtrip.mjs) and [Swift host tests](Check.swift)
run in `scripts/ios.sh`. They compare the bridge built by each control with
the web editor, reload from disk and check another 50 simulation ticks.
They also cover damaged files, future versions, separate slots, cancelling
a preview, zoom and magnifier bounds. Test the Files picker, real touches,
offline relaunch and frame times on a physical phone separately.
