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
- Static time covers terrain, roads and buildings, including choosing
  and positioning the cached image. Map draw time also includes paused
  vehicles, lamps and pins. Live traffic draws separately. CPU time counts
  main thread work on the map. Background image generation, deferred
  drawing and compositor work are outside these measurements.
- Scheduled time is the display link target minus its timestamp. Interval
  is elapsed time between main actor wakes. The two budgets correspond
  to 120 and 60 Hz. Expect jitter either side of a budget. A callback
  does not prove a frame was presented. Test real touches and display
  pacing separately on the phone.
- Memory is the process high-water mark to date, including previous sweeps.

## Measure Alderhaven on a physical iPhone

Use a paired, unlocked development phone that is free for testing. Leave
its settings alone. Finish builds and other heavy work before recording.
Record the commit, model, OS, orientation, charging state and host load
(`uptime`). Keep these the same between runs. Never publish raw traces,
signing details, device identifiers or app containers.

After `scripts/ios.sh`, set `DEVELOPMENT_TEAM` to a team with local
development signing available. Run `ios/Benchmark/build-phone.sh`. This
builds a signed Release **RoadwrightZoom** with a fresh `local.zoom.` ID.
It verifies the signature, fixture, bundle ID and high refresh rate flag.
The benchmark uses a temporary town store, skips sign-in and feedback,
and ignores touches. The normal game has none of the benchmark code.

Use `xcrun devicectl list devices` to identify the physical phone. Set
`phone` to its UDID and `app` and `id` to the two lines printed at the end
of the build. Check the lock state before installation. Stop if the
phone requires a passcode or someone is using it.

```sh
xcrun devicectl device info lockState --device "$phone"
```

Install once. Launch with a fresh output name for each recording.

```sh
test "$id" = "$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")" &&
  [[ "$id" == local.zoom.* ]] &&
  xcrun devicectl device install app --device "$phone" "$app"
```

```sh
run=target/phone-1
[[ "$id" == local.zoom.* ]] && xcrun xctrace record --device "$phone" \
  --template 'Animation Hitches' --instrument 'Points of Interest' \
  --instrument 'Frame Lifetimes' --instrument 'Display' --no-prompt \
  --output "$run.trace" --time-limit 75s --env ROADWRIGHT_AUDIO=0 --launch -- "$id"
xcrun devicectl device copy from --device "$phone" --domain-type appDataContainer \
  --domain-identifier "$id" --source Documents/phone.json --destination "$run.json"
node ios/Benchmark/phone.mjs "$run.json"
python3 ios/Benchmark/presentations.py "$run.trace"
```

Confirm the launch succeeded before collecting the file. A failed launch
can leave a previous report behind. If the test process remains after
recording, use `xcrun devicectl device info processes --device "$phone"`
to verify the **RoadwrightZoom** PID, then close only that PID with
`xcrun devicectl device process terminate --device "$phone" --pid "$pid"`.
Repeat at least three times, allowing the phone to cool. For an untraced
control, launch with `DEVICECTL_CHILD_ROADWRIGHT_AUDIO=0 xcrun devicectl
device process launch --device "$phone" "$id"`. Collect the same JSON
after the last zoom returns to the full map and pauses. Remove only the
disposable app at the end.

```sh
[[ "$id" == local.zoom.* ]] && xcrun devicectl device uninstall app --device "$phone" "$id"
```

### Compare the six phases

The build advances level 100 by 1,440 ticks on the Mac and checks that
the saved evening reloads with the same tick and vehicle count. Each view
starts from that file. Close looks at a busy road at 4×. Full fits the
grid to the short side. Zoom goes from full to close and back four times,
30 steps each way. This drives the camera directly and omits touch handling.

Each view runs paused, then at Normal (20 ticks/s). Each phase waits 30
callbacks while paused and measures 240 wake intervals, including playback
startup. A paused fixed view can have **zero** new draws. The sampling
link itself requests the traffic refresh range even when paused. Longer
runs advance more ticks and can cross midnight and an autosave at tick
1,800. Compare end ticks and traffic counts before attributing a stall.

- In Instruments select RoadwrightZoom and each **Alderhaven** interval
  in Points of Interest. The Python script joins the app's Hitches update
  swap IDs to Display surface swaps. It counts distinct actual swap times
  inside each phase, excluding unrelated display changes. Verify against
  Frame Lifetimes and the Display track. Gaps wholly inside each phase give
  p50/p95/p99/max and counts over 8.33, 16.67, 33.33 and 50 ms. Report
  hitch count, total and longest hitch by start time from Hitches. Inspect app, render
  server and GPU work around the longest hitches before ranking costs.
  If attribution or presentation timestamps are missing, mark that metric
  unavailable. Display refreshes alone can repeat the same content.
- The JSON measures scheduled intervals, main actor wake gaps, camera
  updates, map and live traffic work. It sums drawing calls per wake
  interval and omits intervals without draws from drawing percentiles.
  Static time is part of map time. Paused vehicles draw inside the map.
  CPU covers the drawing thread only. Threshold counts use exact periods
  and include jitter. They cannot tell how many frames missed presentation.
- Check low power mode and thermal state at both ends of each phase
  (0 nominal, 1 fair, 2 serious, 3 critical). Keep changed conditions
  separate. Discard interrupted or rotated runs. Run the report tests
  with `node --test ios/Benchmark/phone.test.mjs` and
  `python3 -B ios/Benchmark/test_presentations.py`.
