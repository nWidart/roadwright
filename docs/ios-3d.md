# A 3D camera for Roadwright on iPhone and iPad

Research and implementation plan · 20 December 2026 · baseline `3a8d3a8f`

**Player goal.** Find a bridge in a busy town, zoom in, swing all the
way around it and lower the view to watch a bus cross. Raise the view, pin a
road, move the camera around the pin and finish the curve from the other bank.
The road should land exactly where the preview showed it.

**Decisions.** Build exploration first, then support the full editor in 3D.
Once ready, open in 3D on first use and remember each player's last choice.
Keep the existing north-up map one tap away. Both views use the same running
town, tools and Undo history. The first milestone is an internal build.

## How the camera feels

Use the web game's orthographic camera. Parallel streets stay parallel,
and a car on the far bank stays the same size as one on the near bank. Start
at 45° rotation and 35.26° above the ground, the isometric view.
Allow continuous turns in either direction, including multiple revolutions.
Tilt smoothly from 25.2° to 71.6° above the ground, matching the web limits.
Use a separate 90° north-up view for overhead work. No horizon, roll or
automatic snapping during a turn.

| Action | Result |
| --- | --- |
| Drag with one finger in Play | The ground follows the finger. A tap still inspects. A deliberate camera move releases Follow and leaves the card open. |
| Pinch and twist | Zoom and turn together around the spot between the fingers. Moving their midpoint also pans. Keep the existing 0.03–8 points per metre range. |
| Slide two fingers vertically in Play | Slide up to see more walls, down to see more roofs. Tilt around the starting midpoint. |
| Drag in a drawing tool | Keep the current stroke, hold and magnifier controls. Two fingers always allow pan in **any** direction, pinch and twist. Adjust tilt with the camera control while building. |
| Tap **2D** or **3D** | Keep the same ground point in the usable centre and the same zoom. Restore the last 3D angles on return. |
| Tap the compass | Open **Camera** for a tilt slider, ±45° turns, zoom buttons, **North**, **Isometric** and **Fit town**. North changes heading only. Isometric restores both angles. Fit keeps orientation and frames the town. |

Put the view switch and compass together on a free edge of the map, clear of
the height buttons, sheets and system gestures. Use 44 pt targets, named
VoiceOver actions, adjustable values and directional pan buttons. Give a
one-time illustrated hint for twist and tilt. Test larger text and both
orientations. With Reduce Motion, remove glide and animated resets.

### Resolve competing touches

Keep one input owner in [MapView](../ios/Roadwright/TownSurface.swift).
Track fingers by identity and keep their order stable. Use total movement
from the start to classify intent. These thresholds are starting values for
playtesting.

1. Keep the existing 6 pt tap allowance. On second contact, immediately
   cancel the tap, hold timer, lens and uncommitted stroke. Keep the existing
   road start. Suppress every edit and tap until all fingers lift.
2. In 3D Play, lock to tilt if both fingers move the same way, the midpoint
   moves at least 10 pt vertically and twice as far vertically as horizontally,
   separation changes under 4% and twist stays under 4°. Otherwise, crossing
   10 pt of travel, 4% scale change or 4° twist starts pan, pinch and
   rotation together. Ignore twist when fingers nearly coincide. Lock the
   choice until the pair changes. Keep 2D pan and pinch unchanged.
3. Rebase when a finger lifts or another joins. Never infer a half-turn from
   a reordered pair. Stop on cancellation, backgrounding or a town change.
   A new touch interrupts camera animation immediately.
4. Track fingers directly. Try a short, time-based deceleration on one-finger
   Play flings only. Stop at map limits, keeping some playable land visible.
   Never coast while placing, rotating or tilting. Test the direction of
   tilt and how often players trigger it while trying to pan.

## What the research changes

- [Roadwright's web camera](../app/src/map/camera.ts) and
  [projection](../app/src/map/projection.ts) already support free orbit,
  local view preferences and 45° steps. [Transport Fever 2](https://www.transportfever2.com/wiki/gamemanual/controls.html)
  also separates pan from rotation and tilt around a focus. Keep both
  continuous control and precise steps.
- [Mapbox for iOS](https://docs.mapbox.com/ios/maps/guides/user-interaction/gestures/)
  and [Google Maps for iOS](https://developers.google.com/maps/documentation/ios-sdk/controls)
  use vertical two-finger motion for tilt and twist for rotation. Roadwright
  already needs vertical two-finger pan during construction. Preserve it.
  [Apple's gesture guidance](https://developer.apple.com/design/human-interface-guidelines/gestures)
  supports familiar gestures and alternatives for players who cannot use them.
- [Trafficity players](trafficity-lessons.md) reported accidental removals
  and stalls during construction. Test a real build while paused, including
  cancellation and Undo.
- **Prototype MetalKit.** [MTKView](https://developer.apple.com/documentation/metalkit/mtkview)
  supports depth buffers, timed updates and drawing on demand on our
  [iOS 17 target](../ios/Roadwright.xcconfig). We would own mesh generation,
  shaders and picking. Roads, roofs and traffic could share one depth buffer.
  Rotating the current bitmap cannot reveal a wall or hide a car under a deck.
  [RealityKit's orthographic camera](https://developer.apple.com/documentation/realitykit/orthographiccameracomponent)
  requires iOS 18. Apple deprecated [SceneKit](https://developer.apple.com/documentation/scenekit)
  in iOS 26. Validate MetalKit on devices before investing in detailed art.

### What we checked locally

Two small Node experiments used the web game at the baseline above.

- **Camera maths.** Across 1,584 combinations of rotation, elevation, zoom,
  position and height, the projected anchor stayed within 0.001 pt after a
  combined move, turn, tilt and zoom. The web ray test recovered the height
  in all 1,188 raised triangle cases. These checks cover arithmetic only.
- **Building shapes.** Calling `drawBuildings` with a `Faces` collector at
  the origin, facing 0, produced nonempty meshes with finite coordinates
  and valid indices for all 16 models at each of four design seeds (0–3).
  Vertex data changed with the seed for seven models. A single fixed mesh
  per model would lose some existing town designs.

## One projection for drawing and touch

Keep the existing camera centre in world metres and zoom in screen points
per metre. Add rotation and elevation to a separate view state. For a point
relative to the camera centre, rotate its ground coordinates by angle A to
get (u, v). Height h is in metres. With elevation E, before zoom and screen
translation, the point appears at

```text
u = x cos A − y sin A
v = x sin A + y cos A
screen = (u, v sin E − h cos E)
```

To reverse this at a known height, remove translation and zoom, add
h cos E to the vertical coordinate, divide it by sin E and rotate back by
−A. Use the same transform for rendering, culling, touch, guides, pins,
Follow and the 1.8× lens. Convert points to pixels only at the drawable.
For a gesture, find the world anchor under the old midpoint, apply the new
angles and clamped zoom, then solve for the centre that places that anchor
at the new midpoint. Use the starting midpoint for tilt. Lock anchor height
at gesture start so crossing a roof cannot move the camera. Accumulate signed
angle deltas across north. Normalize only for display and storage.

Project the corners of the town bounds including height to fit visible space
above the toolbar and outside the inspector. Preserve the opening frame
while building. Recheck on resize. Reveal a selection once when the sheet
changes, leaving subsequent manual movement alone.

**Touch accuracy is the main risk.** At minimum elevation and 1 pt/m,
16 pt spans 16 m horizontally and about 37.6 m vertically on the ground.
[Stroke](../ios/Roadwright/MapPaths.swift) currently multiplies world
distance by zoom. Measure drag, hold, pin and bend thresholds in screen
points. Keep the actual curve in metres. Keep separate 16 pt construction
and 22 pt inspection targets, respecting the existing 3–36 m world limits.

- For inspection, use the [web ray test](../app/src/map/picking.ts) on
  nearby triangles and interpolated vehicle bodies. Pick the closest visible
  surface. Keep pins upright and test taps at their screen positions.
  Resolve the visible object's identity against the matching
  snapshot. [Native inspection](../native/src/inspection.rs) currently
  prefers buildings at a ground coordinate. Add validated road and vehicle
  picks where entity lookup is insufficient. A row index can change per tick.
- For building, intersect the chosen Ground, L1 or L2 plane. At the starting
  angle, treating an [L2 road](../sim/src/elevation.rs) as ground misplaces
  a tap by about 14 m. Project nearby endpoints and ramp surfaces at their
  actual heights. Rank them on screen and let Rust validate the selected
  target for preview and commit.
  A wider world search alone can snap to the wrong road. Show the selected
  level, fade obstructing roofs and keep the preview visible. A refused
  placement explains why and keeps the pin. Invalidate stale previews on edit.

## Rendering and storage

Keep SwiftUI menus, UIKit input and the Rust worker. Put a noninteractive
Metal view under the controls. Keep the Core Graphics path for 2D and for
recovery if Metal cannot start. Only the active renderer draws.

- **Static town.** Build immutable mesh batches off the main thread from
  [TownMap](../native/src/lib.rs). It already carries terrain, trees, lots,
  bridge spans and road levels. Add an opt-in 3D snapshot to the native
  bridge. Pair [ground-only surfaces](../wasm/src/surfaces.rs) with
  [raised pavement, junctions and level height](../wasm/src/elevation.rs)
  to avoid duplicate roads and flat ramps. Swap completed batches only for
  the matching town and snapshot. Drop late work after load, edit, Undo
  or Redo. Never rebuild geometry or query Rust to turn the camera.
- **Art.** Start with simple solids. Then extend the [art exporter](../ios/buildings.mjs)
  to bake local meshes from [web building faces](../app/src/map/buildings.ts)
  and [their triangle data](../app/src/map/solids.ts). Instance common parts
  and assemble roof, garden and loading bay variants using the saved
  [design seeds](../wasm/src/designs.rs) from `Game.designs()`. Compare scale,
  orientation and colours against the web game before and after a move.
  Simplify windows, trees and shadows at distance before dropping
  road markings or traffic cues.
- **Traffic.** The [native five-float arrays](../wasm/src/lib.rs) omit
  previous height, current height and grade. Expose these alongside poses
  from the same tick, preserving existing consumers. Match [web interpolation](../app/src/map/cars.ts)
  and [VehiclePose](../ios/Roadwright/VehiclePose.swift). Share depth with
  decks and buildings. Pause on the exact final pose. Use the same fraction
  for Follow, picking and drawing.
- **Scheduling.** Present one camera and traffic sample per display update.
  Keep live gesture state in the map, coalesce publication to SwiftUI and
  stop the old traffic display link in 3D. Draw while moving even when the
  simulation is paused. Redraw on demand when idle. Cull by visible bounds
  expanded for height. Release unused buffers on memory pressure.
- **Persistence.** Keep [town JSON](../ios/Roadwright/Towns/TownStore.swift)
  at `null` for fit or `{x,y,zoom}`. Flush the latest centre before save,
  export, background or switching towns. Reuse [Session.saveCamera](../ios/Roadwright/Session.swift)
  and its 1.5 s coalescing for navigation. Store mode and last valid 3D
  angles locally per signed-in player, with a separate guest preference.
  Restore on account changes. Invalid preferences reset to isometric.
  Temporary fallback never overwrites the choice. Active towns, named
  saves, copies and cloud backups need no migration.

## Delivery and acceptance

Write the failing test for each rule first. Keep unfinished 3D behind a
development flag. Each step should leave the existing 2D game playable.

**Internal build.** The [simulator build](../ios/README.md#try-the-3d-camera-and-editing-tools)
keeps exploration, editing, inspection and map layers in the chosen view.
The same camera projects the vehicle bodies, inspection rings and letter
pins. Road and lane samples carry their own levels through crossings.
Detailed building art, physical device measurements and the release checks
below remain open. The regular build still uses the overhead map.

1. **Explore a real town.** Port the projection with web reference cases.
   Test round trips at all three levels, zoom limits, 359° through north
   and repeated turns in both directions. Require under 1 pt anchor drift
   away from map limits. Render River crossing and Alderhaven with simple
   buildings, roads, ramps and live traffic. Pan, pinch, twist, tilt,
   reset and switch views while paused and playing. Record device results
   before proceeding. Keep editing in 2D in this build.
2. **Inspect and follow.** Add detailed models, correct deck occlusion,
   route and traffic layers, letters, labels and sheet-aware framing.
   From four headings, tap a roof, a bus on a ramp and the visible stretch
   of road under a bridge. Follow the bus, then interrupt tracking. Check
   the same object stays selected on a view change and the camera never
   fights the player.
3. **Build in 3D.** Start with one pinned street across the river. Turn
   midway, cancel a drag with a second finger, then complete a curve.
   Check its endpoints, price and Undo against the same world inputs in
   2D. Repeat at a stacked junction with an L1–L2 ramp. Cover the lens,
   blocked previews, snapping, highways, interchanges, reshape, removal,
   clipboard, buildings, buses, junctions, land and district painting.
   Keep the district planner's camera independent. Never silently flatten
   the town when a tool opens in the finished game.
4. **Enable by default.** Verify first launch, relaunch in either view,
   guest and account switches, offline play, old saves, web round trips
   and renderer recovery. Test VoiceOver, Reduce Motion, a small phone,
   iPad resizing and both orientations. Enable 3D only after these checks
   and the frame targets pass. Retain the 2D switch.

### What counts as smooth

Extend the [existing benchmark](../ios/Benchmark/Zoom.md) and its
[presentation analysis](../ios/Benchmark/presentations.py) together.
Record a 2D baseline first. Alternate matched Release runs on an older
supported iPhone, a ProMotion phone and an iPad. Match 2D and 3D samples
for full map, close street, pan and zoom. Add repeatable 3D sweeps for
two full turns, tilt in both directions and combined gestures.
Keep slow frames. Run paused and playing, then repeat under sustained load.
Use separate hands-on runs for input latency and accidental edits.

Proposed targets for normal 60 Hz operation, to validate in step 1, are
p95 presented intervals ≤18 ms, p99 ≤34 ms, no stalls over 50 ms during
steady navigation and p95 touch-to-visible response ≤50 ms. Measure the
last with high-speed video or correlated input and presentation timestamps.
Track cold entry and edit stalls separately. Request 120 Hz only where
sustained. Follow [Apple's variable refresh guidance](https://developer.apple.com/documentation/quartzcore/optimizing-iphone-and-ipad-apps-to-support-promotion-displays)
and [TrafficRefresh](../ios/Roadwright/TrafficView.swift) for power and heat.

Report raw sanitized samples, device, OS, build, viewport, host load, thermal
state, vehicle count, tick progress, peak memory, CPU/GPU time, percentiles
and missed frames. Separate host math, simulator interaction and physical
presentations. A display callback alone does not prove a frame appeared.
These are targets. No native 3D performance has been measured yet.
