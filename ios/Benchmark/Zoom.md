# Measure native map zoom in Simulator

Run `scripts/ios.sh` first. Run `ios/Benchmark/build-zoom.sh` to build a
Release app with a fresh bundle ID and a bundled copy of Alderhaven.
Install that app on a booted iPhone simulator. Launch it with audio off
(the default). It skips sign-in and uses temporary town storage.

Let both towns run without touching the screen. Each starts paused,
then plays at Normal. The benchmark changes the play camera once per
display link callback. It uses the same 120 steps even on a slow run,
zooming twice from a dense block at 2× to 0.03× and back. The normal
SwiftUI screen, UIKit map and traffic layer stay on screen. When
Alderhaven pauses again, close the app and collect the four sweeps.
Replace the two variables with the simulator UDID and printed bundle ID.

```sh
data=$(xcrun simctl get_app_container "$device" "$id" data)
cp "$data/Documents/zoom.json" target/run1.json
node ios/Benchmark/zoom.mjs target/run1.json
```

Record host load with `uptime`. Alternate builds on the same simulator.
Pass multiple JSON files from **one build** to pool its samples. Compare
vehicle counts too. Slower sweeps play through more ticks.

- Camera time includes zoom math and publishing the camera. Count SwiftUI
  updates separately since several may lead to one UIKit draw.
- Static time covers terrain, roads and buildings. Map draw time also
  includes paused vehicles, lamps and pins. Live traffic draws separately.
  These measure elapsed time inside the drawing calls. CPU time counts
  only main thread work inside the map draw. Deferred drawing and
  compositor work may come later.
- Scheduled time is the display link target minus its timestamp. Interval
  is elapsed time between main actor wakes. The two budgets correspond
  to 120 and 60 Hz. Expect jitter either side of a budget. A callback
  does not prove a frame was presented. Test real touches and display
  pacing separately on the phone.
- Memory is the process high-water mark to date, including previous sweeps.
