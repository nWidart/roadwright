# Roadwright for Android

This is the start of the Android app. It opens **River crossing**, draws
the map and plays the town at three speeds. The one tool so far draws a
plain two-way street. The app also opens a town file exported from the
web game. See [the plan](../docs/android-plan.md) for
what comes next. [The iOS guide](../ios/README.md) describes the game that
this app is a port of.

## Build on a Mac

Install Android Studio. It puts the SDK in `~/Library/Android/sdk`. Add the
command-line tools in its SDK Manager, then run

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk
sdkmanager "ndk;30.0.16248370" "build-tools;36.0.0" platform-tools emulator
```

Install a JDK 21. Gradle runs on it whatever the default Java is. With
[SDKMAN](https://sdkman.io), `sdk install java 21.0.13.1.2-amzn` is enough.
Gradle finds it there. Add this to your shell profile

```sh
export ANDROID_HOME="$HOME/Library/Android/sdk"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/30.0.16248370"
export PATH="$PATH:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin"
```

From the repository root run

```sh
scripts/android.sh
scripts/build-android.sh
```

[The first script](../scripts/android.sh) builds the Rust library for this
machine and writes the Kotlin bindings. It then bakes the building art and
the sounds from the web game, which needs Bun and the WebAssembly tools
from [the main README](../README.md). It runs the `game` tests and builds the Rust
libraries for arm64 phones and x86_64 emulators. Run it again after
changing Rust, the building art or the sounds. The bindings, libraries and
assets go under `target/mobile`. Keep them together and out of Git.

The `MapArt` folder holds the ground, trees, vehicles and every look of
each building from the web's flat map.
[Flat map art](../docs/native-handoff.md#flat-map-art) says how to draw them. The
sounds are the ones the iOS app ships.
Songs are compressed with `afconvert` on a Mac and with `ffmpeg` elsewhere,
so install `ffmpeg` on Linux. The two do not sound quite the same. Set
`ROADWRIGHT_FFMPEG=1` to hear the `ffmpeg` songs from a Mac.

The script also proves that the web game can open a town saved by Kotlin.
The web game writes River crossing to `target/mobile/android/Placed.json`.
The tests open it, build a bridge, save it and write the result under
`target/mobile/android/roundtrip`. Then
[the web game checks those files](../ios/roundtrip.mjs) with its own
reader. The same step writes the starter town to
`target/mobile/android/assets/River.json`. This needs what the web build
needs: Bun 1.5 or newer, the `wasm32-unknown-unknown` Rust target and
the wasm-bindgen version in [wasm/Cargo.toml](../wasm/Cargo.toml).

[grown.mjs](grown.mjs) writes one made-up town as it grows to
`target/mobile/android/grown`, for the tests and the pictures.

The round trip only checks the parts that Kotlin can write so far. They are
named after `--only=` in the script. Add a name there when a port starts to
write that part.

[The second script](../scripts/build-android.sh) runs lint and builds the
debug and release apps. It then checks each APK for the Rust and JNA
libraries, the building art and the sounds. It also checks that every
library sits on a 16 KB boundary in the APK and lays out its own segments
for 16 KB pages. Google Play needs both, and an NDK older than r28 gets
the second wrong. Gradle downloads the Android platform it compiles
against on the first build.

To open the project in Android Studio, run `scripts/android.sh` first and
open the `android` folder. Android Studio makes the `app` run configuration
itself. The [.run](.run) folder adds four more to the same menu:

- **Prepare Rust and assets** runs `scripts/android.sh`. Run it after a
  change to Rust, the building art or the sounds, then sync Gradle.
- **Game tests** runs the `game` tests on this machine.
- **Check the APKs** runs `scripts/build-android.sh`.
- **Take screenshots** runs `scripts/android-shots.sh`. See
  [Screenshots](#screenshots).

The three scripts run in the Terminal tool window, so they see what your
shell profile sets: `ANDROID_HOME`, `ANDROID_NDK_HOME`, `cargo` and `bun`.

## Try it

Start an emulator and install the release build.

```sh
adb install -r android/app/build/outputs/apk/release/app-release.apk
```

Open **Roadwright**. River crossing opens, fitted to the screen: the
starter town that ships with the app has no saved view. Drag
with one finger to move the map and pinch with two to zoom. The clock and
the budget sit at the top. Tap **Play** or **Pause** at the bottom to start
or stop the town. Tap the speed beside it to go from **2×** to **4×** to
**8×** and back. Tapping the speed while paused starts play at the next
speed.

Tap **Roads** and pick **Street** to draw. Tap two points to build a
street between them, or drag from one point to another and let go. While
you drag, a magnifier shows the road under your finger, and the bottom
bar shows the price. Hold your finger still before you move it to place
the first point exactly under the magnifier. A street the town cannot
build shows why in a line above the bar. A second finger cancels the
stroke and moves the map instead. The clock stops while the tool is
open and goes on when you tap **Done**. **Undo** and **Redo** sit in the
bar. While a street goes on from the end of the last one, **New street**
takes the place of **Back** and starts a new one. System Back first
closes an open sheet, then drops a placed pin, then leaves the tool.

To open a town from the web game, export it there and open the `.json`
file on the phone, for example from the Files app. Roadwright loads it
and saves it as a town of its own. It opens files up to 16 MiB, a quarter
of what iOS and the web game take, because opening a file holds several
copies of it in the app's memory. Real towns are far smaller.

Leaving the app pauses the town and saves it. The next launch opens the
same town with the same view, also with no network. A fresh launch starts
at 2×.

A playing town also saves itself every 100 steps. That step only reads
the save from Rust. Another thread turns it into the town file and
writes it, and the town plays on meanwhile. Saves still reach the disk
in the order they were made, so everything else that reads or writes
town files waits for a write still under way: any other save, such as
the one after an edit, Undo, Redo or a moved view, and opening,
renaming, copying, deleting, exporting, uploading or backing up a town.
The town does one thing at a time, so steps behind such a call wait
for the disk too, as does the step that starts the next autosave when
the last write is slow. A panel that waits for the town to catch up,
such as Road options, waits for the write as well. The save button
shows its tick only once the file is written, and leaving the app
waits for that write.

The local release build is shrunk and signed with the debug key, so it
runs on an emulator. See [Android releases](../docs/android-release.md)
for the signed store bundle and Play testing tracks.

## Check that Android plays like the web

The replay check plays the demo country for 16 days and saves 32 made-up
towns, then checks that the WebAssembly build saves the same bytes. CI
runs it on Linux and on a Mac. To run it on an Android phone or emulator,
give the device's serial from `adb devices`:

```sh
scripts/android-replay.sh emulator-5554
```

[The script](../scripts/android-replay.sh) builds the WebAssembly, reads
the device's ABI, builds the replay for it with `cargo ndk` in release,
as the app's library is built, and plays the towns on the device. It then
pulls the saves back, checks them with `bun scripts/replay.mjs <folder>`
and cleans up on the device. It stops at the first save that differs. The app ships for
arm64-v8a and x86_64: a phone or an emulator on this Mac checks arm64.

An emulator on a Mac with Apple silicon is arm64 only, so
[a GitHub workflow](../.github/workflows/android-replay.yml) checks x86_64
on an emulator on Linux. It runs every night, when started by hand, and on
a pull request that changes the replay files. It is not a required check:
emulator tests in CI start by hand or nightly and become required only
once they prove stable.

## Benchmark a large town

Run `scripts/android.sh` once, then `scripts/android.sh benchmark` from the
repository root. It is the port of
[the iOS benchmark](../ios/README.md#benchmark-a-large-town-on-a-mac): the
same town, Alderhaven, the same phases and the same budgets. Each speed
runs at 09:00 and 22:00 for 200 ticks with two autosaves, through the real
`Session` and `Worker`, and each final save must reload and match a
separate replay. It prints percentiles in milliseconds and writes the
samples to `target/android-benchmark/results.json`. Copy the file before
running again. Compare runs on the same machine with other builds stopped.
The first phase, Normal at 09:00, starts with the JIT cold, so its p99 and
max read high. Plain `scripts/android.sh` compiles the host half and
`scripts/build-android.sh` the phone half, so both keep up with the code
they measure, but only `benchmark` runs them. It is not part of the tests.

The code is in [game/src/benchmark](game/src/benchmark). `kotlin` is
plain Kotlin that runs both here and on a phone. `host` starts it on this
machine's JVM against optimised Rust.

Where the Android port differs from iOS:

- **Drawing.** A plain JVM has no Android canvas. Here, "vehicle draw" is
  the part of `TrafficView` that is plain Kotlin: placing every vehicle
  with `VehiclePose` every frame, from the float arrays of the `Status`.
  Only a phone paints.
- **Input.** Kotlin has no queued cancel yet. The second timing waits for
  whatever the queue holds instead, which is the step being worked on.
  It cancels a touch, which does not wait for an autosave writing its
  file. A panel that waits for the whole queue, such as Road options,
  does wait for that write.
- **Autosaves.** "Batch with autosave" times the steps that end in an
  autosave and reading the save from Rust. The file is written on another
  thread while the next steps run, so its time is not in the batch. Each
  phase waits for that write before it checks the file.
- **Reading the bridge.** The benchmark ends by measuring what the plan's
  [bridge problem](../docs/android-plan.md#the-one-known-bridge-problem)
  is about, for 100 steps of each town. "Whole call" is `Game.advance`:
  Rust and the reading together. "Reading the Status" is only the
  generated Kotlin turning the answer into a `Status`, with its three
  float arrays, timed again on the same bytes. The map is measured the
  same way. The KiB are what the thread allocated. One pass is timed and a
  second, on the same steps of a fresh copy of the town, is counted,
  because counting slows a phone down.
- **Garbage.** Each phase prints the time spent collecting garbage while
  it played, as a share of the phase. HotSpot reports how long its young
  and full collections paused the program. Android reports the time its
  collector worked, mostly at the same time on another thread. The two
  figures under the same label do not mean the same thing. A phone also
  prints how long collection blocked the program and how many MiB every
  thread allocated during the phase.
- **Memory.** Peak memory is the whole process. On a Mac that includes the
  JVM.

This JVM is HotSpot. It handles short-lived objects better than Android's
runtime, so read low allocation costs here as a floor, not as the answer
for a phone.

### On a phone

The same command also builds `app-benchmark.apk`: the app built and
shrunk exactly like a release, with Alderhaven inside it and a runner
that plays the same phases in the app's own process on Android's
runtime. It needs no screen. Here it paints the vehicles with the app's
own `VehicleLayer` into a 390 × 844 bitmap at 3×, as iOS does. It
paints in software on the session's thread, where the app only records
the drawing and leaves the painting to another thread. So "Live single
tick" and the draw times on a phone are a worst case. It installs
beside the other builds. Start it with the phone or emulator connected,
with nothing else running on it:

```sh
adb install -r android/app/build/outputs/apk/benchmark/app-benchmark.apk
adb shell am instrument -w com.playroadwright.dev.benchmark/com.playroadwright.BenchmarkRunner \
  | tee target/android-benchmark/phone.txt
adb uninstall com.playroadwright.dev.benchmark
```

The percentiles print as the run goes. `adb logcat -s RoadwrightBenchmark`
shows the same lines. The last line before `INSTRUMENTATION_CODE: -1` is
the end of the run; a failed check prints `Failed:` and ends with code 0.
The benchmark plays no sound. An emulator on this Mac is faster than a
mid-range phone, so only a real phone says how fast a phone is.

#### The map on a phone

The same app holds a second runner, the map benchmark. It opens
Alderhaven in the real game on screen and measures what the first one
cannot: how long each frame takes, how long a zoom takes to turn sharp,
and memory. It is the port of
[the iOS zoom benchmark](../ios/Benchmark/Zoom.md): the app itself moves
the play camera once per frame along a fixed path, so a slow phone shows
the same views as a fast one. Unlock the phone and leave it alone while
it runs. The runner keeps the screen on for the run, so a short screen
timeout does not stop the town:

```sh
adb install -r android/app/build/outputs/apk/benchmark/app-benchmark.apk
adb shell am instrument -w -e minutes 3 \
  com.playroadwright.dev.benchmark/com.playroadwright.MapBenchmarkRunner \
  | tee target/android-benchmark/map.txt
adb pull /sdcard/Android/data/com.playroadwright.dev.benchmark/files/map-benchmark.json \
  target/android-benchmark/map.json
adb uninstall com.playroadwright.dev.benchmark
```

It starts with the phone, its Android version, the screen and the most
memory Android gives the app. Each run starts with no towns, plays no
sound and gives no touch feedback. It opens a copy of Alderhaven 1,300
ticks on, the evening town of the other benchmark. Then:

- **Frames.** Five views, each paused, at Normal and at Fastest, for 240
  frames: the whole town, the busy road at 4×, the iOS zoom from one to
  the other and back four times, and two steady pans, one at 0.3× and
  one at 4×. Each view
  opens a fresh copy of the town. Android times every frame the app
  draws. The line gives the percentiles of those times, and how many
  frames were dropped: they took longer than the time Android gave them,
  or longer than 16.7 ms before Android 12, which does not tell. A paused
  view that does not move may draw no frame at all. Each trial also
  prints the ticks and vehicles it covered and the garbage collected. A
  trial at Normal or Fastest fails if the town did not play. When the
  runner falls behind, Android drops some frame times. A line then says
  how many are missing. Android tells of a lost time only with the next
  time it sends, so the count can be a little off at the start and end
  of a trial. A frame counts in a trial when its frame time, as the
  app's frame callbacks see it, falls inside the trial. Under the frame
  times, a "Parts" line shows where the time went: the main thread
  (input, animation, layout and drawing),
  then sync, commands and swap on the render thread, and the graphics
  card's own time from Android 12. The JSON holds each part of each frame.
- **Zoom settle.** A short pinch to each zoom from 0.03× to 4× over the
  busy road, paused and at Normal. The time is from the last camera move
  until the first frame where the map is as sharp as the screen needs is
  done, as Android times that frame. When Android lost that frame's time,
  a line says so and the time ends when the frame was drawn. Sharp means
  a picture of the town as it is now, with a pixel for each one on
  screen. The map view's own state says so, so the benchmark follows its rule. Each
  pinch starts as soon as the last zoom turned sharp, as on iOS. It also
  counts the frames that showed the new zoom before that, and how they
  looked: no map (blank), a picture while a sharper one was on its way
  (coarse), or an older map than the town's (stale). Frames drawn before
  the map had the new zoom are not counted.
- **Redraw after an edit.** The runner builds a street with the road
  tool, then takes it back and builds it again three times, at 4×, at 1×
  and at 0.3×. Each time runs from the tap until a sharp picture of the
  changed town shows, so it holds the edit itself, reading the new map
  from Rust and painting it. Until then the map shows the last picture,
  with a new road over it. Two more lines say how long such a road took to
  show, and how long the frames took meanwhile.
- **Road previews.** The runner drags a finger over open land with each
  road tool, a roundabout, an interchange and a paste, one move for each
  frame, with the magnifier open. A step runs from the move until its
  preview is there, so it holds the plan that Rust makes. The frames say
  what drawing the previews costs.
- **Towns & districts.** The runner opens the planner and pans its map,
  at 0.3× and at 1×, and times every frame as above. Then it samples
  memory, before and after a collection.
- **Memory.** Samples after opening, after the frames, after zooming all
  the way in and out three times, and around a real trim, which asks for
  memory back as Android does when the phone runs low. The map must then
  let go of its sharp pictures, or the run fails. Much of the rest comes
  back only when the garbage collector frees it. A last sample follows a
  collection.
  Each sample gives the PSS of the process, its Java heap, native heap
  and graphics parts,
  what the Java heap and native heap hold, and the bytes of the map's
  pictures. The benchmark keeps its copy of the town and the frame times
  of the trials in files until the end, so they do not count, except
  that the first sample may still hold the town it just read.
- **Soak.** The town plays at Normal for `-e minutes`, 3 when left out,
  with a memory sample each minute. A line says when a measure grew at
  every sample, which memory that is never given back does. That needs
  3 samples, so with fewer minutes a line says the check was skipped. A
  short soak can grow every minute by chance, and the line says so. Run
  60 minutes for a real answer.

To run only some parts, add `-e only` with their names and commas between
them: `frames`, `settle`, `edits`, `previews`, `planner` and `memory`.

`adb logcat -s RoadwrightMapBenchmark` shows the same lines. The JSON
holds every frame time and every sample. A failed check prints `Failed:`.
The JSON is still written then, with what was measured before the
failure, and its `failed` field says why. It is null after a full run.
`am instrument` exits with 0 even when the run fails, and `tee` would
hide its status anyway. Trust a result only when the output ends with
`INSTRUMENTATION_CODE: -1` and the JSON's `failed` is null. A failed run
ends with `INSTRUMENTATION_CODE: 0`.
Each run deletes the file of the run before.
An emulator draws with the Mac's graphics card, so its figures are a
floor, not what a phone does. Only a phone, ideally a low-end one, gives
the result.

The benchmark build can also be profiled with simpleperf and Perfetto,
since its manifest marks it profileable from the shell.

#### A low-end emulator

No real low-end phone has run either benchmark yet. Until one does, the
target is an emulator made to look like one: a small phone with 720 ×
1280 pixels at 320 dpi, 2 cores and 2 GB. Make it with:

```sh
avdmanager create avd -n Roadwright_Builder_P_Low_API_36 \
  -k "system-images;android-36;google_apis_playstore;arm64-v8a" -d small_phone
```

Then, in the `config.ini` it writes under
`~/.android/avd/Roadwright_Builder_P_Low_API_36.avd`, set
`hw.lcd.width=720`, `hw.lcd.height=1280`, `hw.lcd.density=320`,
`hw.ramSize=2G`, `hw.cpu.ncore=2` and `vm.heapSize=128M`. Start it with the Mac's graphics
card, or every frame time is the software renderer's:

```sh
emulator -avd Roadwright_Builder_P_Low_API_36 -no-window -no-audio \
  -no-snapshot-save -no-boot-anim -gpu host
```

The emulator's own graphics take 11 to 18 ms of each frame, so its frame
times rarely drop below 17 ms whatever the app does. Read the "Parts"
line instead: the main thread and the render thread's commands are the
work the app gives a phone.

On 22 December 2026, on that emulator, Alderhaven at 22:00 gave a
render-thread command time of about 0.7 ms a frame with the map still,
1.3 ms during a pan at 0.3× and 2.0 ms during one at 4×. Zoom settled in
about 100 to 135 ms, with no blank or stale frame. Towns & districts
opened without a frame over 20 ms, and its map panned at 60 frames a
second. Memory peaked at 253 MiB, and came back to about 140 MiB after a
trim and a collection. Towns & districts takes about 135 MiB. Straight
after some edits that is up to 220 MiB, until Android collects the old
pictures of the whole town. The Mac had a load of 4 to 10. With more than
about 20 every time above can double or worse.

After an edit in this town the map is sharp again in about 140 to 210 ms.
A new road does not wait for that: it shows after about 60 ms, or 110 ms
the first time, once the edit itself is done. Most of the rest goes to
working out in Rust what lies around the roads: about 45 ms for the worn
verges and the bridges, 20 ms for the trees and 13 ms for the marks on the
lanes. An edit can change any of these, and the picture needs them all.
Painting what the screen shows takes about 25 ms. All of this runs off the
main thread, and no frame during an edit took longer than 19 ms. On 20 and 21
December the Java memory in use did not keep growing over an hour. The
evening step at Fastest
takes about 5 ms against its 12.5 ms budget, and a step with an
autosave about 10 ms. The figures, the Mac's load for each and what is
left are in
[what the benchmark found](../docs/android-plan.md#what-the-benchmark-found).

## Screenshots

Pictures of the app for reviews come from this machine, with no emulator.
[Robolectric](https://robolectric.org) runs the real activity and draws it
with Android's own graphics code, and the host Rust library supplies the
town, as in the `game` tests. [Roborazzi](https://github.com/takahirom/roborazzi)
writes the screen to a PNG file. After `scripts/android.sh`, run

```sh
scripts/android-shots.sh
```

It takes every picture into `target/mobile/android/shots`, one PNG for
each, and takes about ten seconds. The first run downloads the Android
code that Robolectric draws with, 225 MB, into `~/.m2/repository`. Extra
arguments go to Gradle, so `--tests '*TownPictures.river'` takes one.

`scripts/android.sh` notes the commit it ran at. The command warns when
the code outside `android` changed since, because the pictures would then
show the old Rust library or the old art.

### Add a picture

The pictures are tests in [app/src/test/kotlin](app/src/test/kotlin/com/playroadwright).
Extend [Pictures](app/src/test/kotlin/com/playroadwright/Pictures.kt) and name each picture:

```kotlin
class StreetPictures : Pictures() {
    @Test fun bridge() = picture("bridge") {
        open(playtest("level-5"))
        session.camera = Camera(130.0, 400.0, 2.0)
        click("Playback speed")
    }
}
```

Each picture starts the app afresh, as a first launch: River crossing,
fitted to the screen, paused. The block sets the scene, and the picture
is taken once the app shows all of it. In the block:

- `session` is the app's own `Session`. Set its camera or call what a
  tool would call. `activity` is the running `MainActivity`.
- `open(town)` opens a town file in place of River crossing.
  `playtest("level-25")` reads one from the web game's playtests in
  `app/src/towns/playtests`. `grown("level-2")` reads a made-up town that
  [grown.mjs](grown.mjs) grew for the script: `level-1` to `level-4`, and
  `day-12` with a queue to report at midnight.
- `step(steps)` pauses the town, then steps it by exactly that many
  steps. A town hour is 100 steps and a day 2,400. River crossing
  has no traffic until a street crosses the river.
- `tap(x, y)` touches the screen and `drag(fromX, fromY, toX, toY)` moves
  a finger across it, in dp from the top left, as a player would.
- `click(label)` taps what Compose shows with that text or content
  description, such as `"Play"` or `"Playback speed"`, in any window,
  dialogs included. It fails when two things show the same label.
- `settle()` runs the app until no town is loading, the session's queue
  is empty and the map shows the current camera with every picture
  painted. Every call above settles, so call it yourself only after
  changing the session directly, before you read what changed.

Name pictures with lower-case letters, digits and dashes. Two pictures of
one name fail the run. The phone is a Pixel 7 held upright. Add
`@Config(qualifiers = "+land")` to a test to turn it. Pause the town by
the end of the block: a town that plays keeps changing, and the picture
may give up waiting for it.

### Publish pictures to a pull request

Commit the change and run `scripts/android.sh` on it, then name the
pictures to show:

```sh
scripts/android-shots.sh review bridge river
scripts/visual-review.sh publish target/android-review.XXXXXX 123
```

The first command takes every picture and writes a review of the named
ones, in the folder it prints. It refuses a tree with changes that are
not committed, and files from `scripts/android.sh` older than the code.
Look at `review.md` and its pictures before you publish. The second
command publishes the review to pull request 123 with `gh pr-artifact`,
as the web game's visual reviews do.

To show before and after, take the pictures at the base commit first, in
a clean checkout of its own (`git merge-base origin/main HEAD` names it),
with `scripts/android.sh` and then `scripts/android-shots.sh`. Pass their
folder:

```sh
scripts/android-shots.sh review --before ../base/target/mobile/android/shots bridge river
```

Each folder of pictures holds a `COMMIT` file. The review refuses a
"before" folder taken at another commit, from uncommitted changes, or by
a run that passed extra arguments to Gradle and so may hold only some of
the pictures. A picture that the base commit did not have shows as
"after only".

### What to expect

- The pictures are only recorded. Nothing compares them with stored ones
  yet. Robolectric draws the same picture every time on one machine, but
  a Mac and Linux need not agree to the pixel, and stored pictures would
  need updating with every visible change. Compare by eye in the review.
- They run only on request, not in `scripts/check.sh` or CI. They have
  not been tried on Linux. `scripts/build-android.sh` compiles them, so a
  change to the app that breaks them fails there.
- `android/gradlew -p android test`, and Android Studio's run of all
  tests, run them too, with the `game` tests. Without the files of
  `scripts/android.sh` the pictures fail and say to run it. Without a
  network on the first run, Robolectric fails to download Android.
- [PicturesTest](app/src/test/kotlin/com/playroadwright/PicturesTest.kt) checks what the
  pictures rely on, such as `settle()`. It takes no pictures.
- Robolectric draws as SDK 36, the level the app targets. The tests fail
  if the two part.
- Robolectric gives the window no system bars, so the top of the screen
  has no status bar and the balance sits nearer the top edge than on a
  phone. The text is in Roboto, as on most Android phones.
- Robolectric's main thread runs on a clock of its own: frames come every
  16 ms of that clock, and only while a picture waits. The map is painted
  and the town stepped on real threads, which `settle()` waits for.

## Layout

- [game](game) is plain Kotlin with no Android imports. It holds the
  generated bindings and everything that needs no screen: the town store,
  the clock, the session that the screens read, the map maths and the
  tools. Its tests run on this machine against the host Rust library,
  like the Swift host checks they are ported from. No emulator is needed.
- [app](app) is the Android application: the map views, touch and the
  Compose screen over them.

Keep Kotlin folders and package names in sync. Use the same lowercase
feature name in both modules. For example, resident letters live in
`com.playroadwright.game.letters` in the game and
`com.playroadwright.letters` in the app.

### How to add a tool

A tool has two halves, as on iOS.

1. In `game`, write a class that implements
   [Tool](game/src/main/kotlin/com/playroadwright/game/tools/Tool.kt), as
   [StreetTool](game/src/main/kotlin/com/playroadwright/game/roads/StreetTool.kt) does.
   - It gets every stroke of the finger, a cancel when a second finger
     lands, and Back. A tool that does not draw gets a tap on the map
     in `tap` instead. It holds what it shows as Compose state.
   - Do the work inside `session.enqueue`, so it runs in order. Read the
     town with `session.ask`. It may change what Rust holds for a
     preview or a selection, as `selectRoad` and `cancelStreet` do, but
     never the town. Drop an answer when `session.generation` or
     `session.gesture` has moved on since the touch.
   - Change the town with `session.commit(note, by = this) { game -> ... }`
     for an edit that Rust's Undo can take back, such as a street. Undo
     and Redo give the note back to `replayed`, on a tool of the same
     kind. Pass `by = this`, because the edit may run after the player
     has closed the tool, and an edit with no tool keeps no note.
     Change it with `session.change { game -> ... }` for an edit that
     Rust's Undo cannot take back, such as a bus stop. Both show the new
     town and save it once the action is over, so move a pin or play a
     sound first. When Rust's status shows otherwise, the session
     believes Rust: an edit that leaves Redo standing made no entry.
   - Report what the player did with `session.cue`, at the points where
     iOS does.
   - Where iOS varies by tool, say so: `draws` is false for a tool that
     lets one finger move the map and tap, `stopsClock` is false for one
     that lets the town play, and `busy` turns Undo and Redo off during
     an edit. Keep `busy` in Compose state, and call
     `session.toolChanged()` when `draws` or `stopsClock` change.
   - What should outlast the tool until Done goes in a
     `Session.Watcher` that forgets it in `closed`, as
     [RoadMemory](game/src/main/kotlin/com/playroadwright/game/roads/RoadMemory.kt) does.
   - Open the tool with `session.open`. Test it in `game/src/test`
     against the host library, as [ToolTest](game/src/test/kotlin/com/playroadwright/game/ToolTest.kt)
     does.
2. In `app`, write a [ToolPartner](app/src/main/kotlin/com/playroadwright/ToolPartner.kt),
   as [StreetPartner](app/src/main/kotlin/com/playroadwright/roads/StreetPartner.kt) does.
   It draws the tool over the map and in the magnifier, and fills the
   tool bar. `Navigation` is the start of the bar, Back or Close and
   then Undo and Redo unless the tool shows its own there, as the iOS
   bus tool does. `Actions` is the rest. `lensRoom` says how much room
   the magnifier leaves for the bar, or null for no magnifier.
   `Feedback` replaces the line of words above the bar when the tool
   shows more.
3. Make a `ToolEntry` with the partner and add it to the list in
   [Tools.kt](app/src/main/kotlin/com/playroadwright/Tools.kt). Give it a `ToolButton` for
   the play bar only if iOS has one, since the bar has room for four.
   A tool without a button opens from somewhere else with
   `session.open`, such as a tab of the road catalogue or the menu.
   Keep the tool's glyphs in its own folder, as
   [RoadGlyphs](app/src/main/kotlin/com/playroadwright/roads/RoadGlyphs.kt) does. A button
   that opens a choice first can show a sheet through `Sheets` and the
   shared [Catalogue](app/src/main/kotlin/com/playroadwright/shared/Catalogue.kt), as the
   [road catalogue](app/src/main/kotlin/com/playroadwright/roads/RoadCatalogue.kt) does.

The rest follows from the tool. The scene view draws the partner over
the map for as long as the tool is open, and the traffic goes on
underneath when `stopsClock` is false. Then the clock shows above the
tool bar too. While the tool draws, a strip of 200 dp in the middle of
each side of the screen is kept from the system back swipe, so strokes
can start there. Android keeps no more than that for an app. The tool
bar keeps one row on a wide screen and two on a phone, so it never
moves when Redo turns on. System Back closes an open sheet, then asks
the tool, then leaves the app.

### The map

Rust hands over the map as long lists of numbers.
[MapPaths](game/src/main/kotlin/com/playroadwright/game/MapPaths.kt) decodes them once per change
into lines and bounds, off the main thread.
[MapShapes](app/src/main/kotlin/com/playroadwright/map/MapShapes.kt) turns the lines into
paths, also off the main thread, while the screen keeps the last map.
`LotArt.shapes` holds the paths of the newest map, and Towns & districts
and the land sheet use the same ones. Only
the first map of a new map view is built on the main thread, so the town
never opens on an empty screen. Only when the art or the scenery is not
ready yet does that map take the other way too. [MapArtwork](app/src/main/kotlin/com/playroadwright/map/MapArtwork.kt)
paints the paths.

Compose hosts one [MapView](app/src/main/kotlin/com/playroadwright/TownSurface.kt). It holds
two plain views and works out pans and pinches by hand, as iOS does. The
camera counts in dp, which are the points of iOS, so a saved view looks
the same on both phones.

- [OverviewView](app/src/main/kotlin/com/playroadwright/map/OverviewView.kt) draws what
  stands still. It shows pictures: one of the whole town, at most 2560
  pixels on a side, and up to two sharp ones of where the camera has
  been. Each sharp one covers the screen and some room around it, with
  less room on a large screen, and holds at most 9 million pixels. Up to three threads of low priority paint each picture, off
  the main thread. The pictures are clear where only grass shows. The
  view draws the grass and the edge of the player's land afresh, as they
  are cheap.
  After an edit the last pictures stay until the new ones are ready. What
  the screen shows comes first, then the whole town, then the room around
  the screen. A new road is painted over the old pictures at once.
  Android drops the sharp ones when it is short of memory or the app
  leaves the screen. When a picture does not fit in memory, the view does
  so itself and tries again after two seconds.
- [TrafficView](app/src/main/kotlin/com/playroadwright/TrafficView.kt) draws
  what stands and drives on the streets over it, with
  [StreetTraffic](app/src/main/kotlin/com/playroadwright/StreetTraffic.kt):
  vehicles, parked cars, closed buildings, bus shelters, signs and signal
  lamps. The magnifier draws the same with one of its own. The raised
  roads are in pictures of their own, small squares for each level, only
  where there is such a road. They come between the vehicles of the level
  below and those on top, so traffic passes under a bridge. The lane
  directions and the map layer of a level follow its deck, and the signs
  come after the last level, turned the way their traffic goes. While
  traffic moves the view draws every frame and blends each vehicle between
  two steps. It draws 60 frames a second at most when the phone saves
  power or runs hot.

### The map's art

[LotArt](app/src/main/kotlin/com/playroadwright/buildings/LotArt.kt) reads the `MapArt`
folder once and keeps what is made from it. `PlayView` provides it as
`LocalLots` to the map, the cards and the sheets, and a tool's
partner draws buildings with the map's `MapArtwork`, which `draw` hands
it. The colours, widths and shapes all come from those files. Do not
write them into Kotlin.

What lies around the roads and buildings comes from Rust:
[Scenery](game/src/main/kotlin/com/playroadwright/game/scenery/Scenery.kt) holds the
fields, water, mountains, verges, bridges, trees and raised roads of one
map. Each part is worked out the first time something asks for it, and
kept until an edit changes what it was made from.
[StreetScene](game/src/main/kotlin/com/playroadwright/game/scenery/StreetScene.kt) asks
after each step for the parked cars and the people at bus stops on
screen. [VehicleSheet](game/src/main/kotlin/com/playroadwright/game/VehicleSprites.kt)
lays out one picture with every look of every vehicle, so a frame draws
all the traffic of a level in one call. That picture and those of the bus
shelters are painted off the main thread before the map needs them.
While a sharper one is on its way, the last one shows
([PaintedAhead](app/src/main/kotlin/com/playroadwright/PaintedAhead.kt)).

Some details show only from the zoom where they can be seen. Up to that
zoom they would cost time and show nothing:

| Detail | Shows from |
| --- | --- |
| Worn verges | 1 pixel for each metre |
| Posts on bridges | 1.5 pixels for each metre |
| A painted line | half a pixel wide |
| Arrows on lanes | 0.8 pixels for each metre |
| Shapes on a building | 1.2 pixels |
| Glints on a tree | a crown of 6 pixels |
| Parked cars and people at bus stops | zoom 0.3 |
| Bus shelters, windows on vehicles and wear on asphalt | as `art.json` says |

To paint finished roads that are not on the map yet, give them to
`MapArtwork.roads` as `NewRoads`.

A [view model](app/src/main/kotlin/com/playroadwright/PlayModel.kt) holds the session, so
turning the phone does not load the town again.

`game` compiles against JNA as a jar. `app` ships JNA as an AAR, which
holds the Android library. The jar stays off the app's classpath.

[The shrinking rules](app/proguard-rules.pro) keep JNA and the bindings
whole. JNA finds Rust by name while the game runs, so a missing rule fails
on the phone and not in the build. Try the release build on an emulator
after changing them.

## Inspect the map and resident letters

With no tool open, hold a finger still on a building, road, junction or bus
stop. A label tells you about it, with the reading of the map layer that is
on, and what it is about gets an outline. Lift the finger to put it away.
Move the finger and the map moves with it, as always. With TalkBack, the actions of the map read what is
in its middle, zoom it and fit the town.

With no tool open, tap a road, a building or a car to see its card above
the bar. A home card lists its residents; tap one to see their day and
their usual drive. The card of a building gives its satisfaction out of
100, says what takes the most from it, and lists its needs. A shop tells
how many shoppers fit with the staff on site, and a business in a made-up
town what it gives off now. The list of people puts those worst off
first, with how they feel and how long their trip takes against a quick
one, and keeps its order while you look at the building. With the bus
demand layer on, the card also tells how its people can commute by bus and
how they commute now. Follow keeps the camera on a car until you drag the
map. System Back goes from a resident to their home, then closes the card.
Opening a tool, loading a town, Undo and Redo close it too. A building's
card has **Move**, which opens the building tool with the building
picked, and **Demolish**, which opens the bulldozer with it picked.
**Cancel** or Back there closes the bulldozer and gives the card back as
it was. Picking something else in the bulldozer forgets the card.

Envelopes over the map are letters from residents, about a slow drive or
about noise, air or a blocked trip near them. Tap one to read it. A letter
about a drive counts the good trips that answer it, by the rules of the
town. Pin shows the place the letter is about, Home shows where the writer
lives and Next opens the next letter. A resident with a letter whom you
open from a home or a car tells their day first, and the letter below it.
When trucks cause the noise, **Show freight route** folds the letter and
fits their route in the free part of the map. **Show letter** brings the
letter back. A resident opened another way keeps the usual way to work on
the map. When a letter is answered, a heart shows over the home for a
while. Tap it to read the thanks and the payment. The town overview lists
the letters too: the count with the next writer, and each thank-you with
its payment. A tap shows it on the map.

For developers: [Inspection](game/src/main/kotlin/com/playroadwright/game/inspection/Inspector.kt)
asks the game what lies under a tap and keeps the card up to date as
traffic steps. It follows the session through `Session.Watcher`. Rust
writes the words of a building's card in `BuildingNotes`.
[Letters](game/src/main/kotlin/com/playroadwright/game/letters/Letters.kt) keeps the open letters
and the thanks from each status. The app draws the card, the marks on the
map and the pins. `InspectionCheck` and `LettersCheck` in `game/src/test`
port the iOS checks, and `InspectionPictures` takes their pictures.
`BuildingCardCheck` and `BuildingCardPictures` do the same for a made-up
town.

## Sound and haptics

The game answers what you do with a sound and a touch, as on iOS. A light
tick marks a snap during a drag. A stronger tap confirms a build. An
invalid placement gives one warning on release. Wind and the river play
under the map, the river only near water, and traffic only while the town
plays, so the town gets quieter when you pause it. Now and then a passing
car, birds by day or the sounds of the night fit the hour. Close by,
from seven in the morning to nine in the evening, you may hear the building nearest to the middle
instead: the door of a home, steps at a shop or the machines of an
industry, from the side it stands on. The town has news of its own: a new
letter rings a bell, a thank-you chimes, and a home that grew by itself
rings a softer bell when you can see it. Occasional
music starts after 30 to 75 seconds and leaves three to six minutes of
quiet between pieces. The clock speed has no effect on this timing. The
game's sound mixes with what other apps play, and stops for a call, an
alarm, a navigation prompt or the assistant. Silent and vibrate mode
silence it, and haptics go on. Leaving the app stops the
sound. A song that was playing goes on when you come back.

The sound settings hold **Mute audio**, **Volume & music** with the four
levels and how often music plays, **Haptic feedback** and **Try road
feedback**. The levels can change while the game is muted. The choices
stay on this device when you switch towns. They are the **Sound & haptics** section of **Settings** in the menu,
with no scroll of their own, as the settings sheet scrolls.
**Volume & music** opens as a page of its own in the same sheet, and Back
returns to the settings where they were, as on iOS.

The app plays the sounds that `scripts/android.sh` bakes into the `Audio`
folder of its assets: the effects with a `SoundPool` of ten voices, the
music and ambience from their files with `MediaPlayer`, which opens each
file in the background. A file that fails to open waits five seconds
and tries again. After three failures in a row it is not tried again
until the app restarts. The rules are in
[game/feedback](game/src/main/kotlin/com/playroadwright/game/feedback): which
recordings a cue plays, at what pitch and gain, which song comes next and
how loud each ambience is. `TownNews` cues what the town does by itself,
and never for what a town holds when it opens. [FeedbackCheck](game/src/test/kotlin/com/playroadwright/game/FeedbackCheck.kt)
tests them with a speaker that only records what it is asked to play. The
players, the vibrator and the settings screen are in
[app/feedback](app/src/main/kotlin/com/playroadwright/feedback).

The game is silent on an emulator and under test, as iOS is on a
simulator. To hear an emulator, or to keep a phone silent, start the app
with `ROADWRIGHT_AUDIO` set to `1` or `0`:

```sh
adb shell am start -n com.playroadwright.dev/com.playroadwright.MainActivity --es ROADWRIGHT_AUDIO 0
```

The app decides once, when its process starts, so stop it first with
`adb shell am force-stop com.playroadwright.dev`. A device test passes
`ROADWRIGHT_AUDIO` as `0`, unless the phone is in test harness mode. No real phone has played
the sounds yet. Listen there for gaps where the ambience loops.

## Buildings

Tap **Buildings** on the play bar to open the building catalogue. Pick
Homes, Shops, Offices or Production and tap a card to go back to the map
with that building. Undo and Redo are in the catalogue too, with **Move**
and **Remove**. Close it or tap beside it to keep the tool you had.

In a deck, each card shows how many are left, and the top of the
catalogue shows how many cards the deck holds. A building with none left
stays on the map but cannot be picked. River crossing starts with no
cards. **Copy with unlimited buildings** saves a copy of the town named
Unlimited buildings, with no deck, opens it and picks a small home. The
original keeps its deck. The catalogue opens on the tab you saw last,
and on Homes after a copy.

Hold near a street and slide to see where the building would go: its
lot with a green edge, or a red one where it cannot go. The labels tell the
satisfaction it can expect, the noise and air of the place, and the homes in
reach of a shop or park. In a made-up town the ground shows how the noise or
air would be with the building there. Rings show the
buildings whose air (solid) or noise (dashed) would reach it, and a
shaded circle shows how far a shop, office or producer reaches. The
magnifier keeps clear of the rings. Lift to place the building, and tap
another spot to place another of the same kind. Tap the name in the bar
to open the catalogue again.

To put up a row, slide along a road at once, without holding first. A
building goes up at each free spot on that side, until you lift the finger,
the money or the cards run out, or a second finger touches the map. One Undo
takes the whole row away.

- **Move**: tap a building, then tap or drag to a new spot beside a
  road. Back drops the building you picked.
- **Remove**: tap a building to see it in red. The bar says that
  removing is free, and who leaves. Tap **Remove** in the bar to remove
  it, or Back to keep it.
- **Undo** takes back the last building, as it does a street.

For a developer: [BuildingTool](game/src/main/kotlin/com/playroadwright/game/buildings/BuildingTool.kt)
is the tool. [BuildingChoices](game/src/main/kotlin/com/playroadwright/game/buildings/BuildingChoices.kt)
holds the deck, which the session keeps and reads from Rust where iOS
does: on a load, after every edit, Undo and Redo, and when a step changes
the people or the level. The tool, the catalogue and the town's progress
all read this one deck, so it is always the deck as it is. The
[partner](app/src/main/kotlin/com/playroadwright/buildings/BuildingPartner.kt) draws with the
map's art, and the
[catalogue](app/src/main/kotlin/com/playroadwright/buildings/BuildingCatalogue.kt) with the
art in `LocalLots`. The building cases of `Check` and `BuildingToolCheck`
test the tool, and `BuildingPictures` takes its pictures.
[BuildingRow](game/src/main/kotlin/com/playroadwright/game/buildings/BuildingRow.kt)
finds the spots of a row. Each one goes through `Session.extend`, which adds
it to the edit before it. `BuildingRowCheck` tests it, and `PlacingPictures`
takes the pictures of a row and of the labels.

## Towns and saves

Tap **Menu** at the start of the play bar. **Town overview** says how the
town is doing and what needs a look; a goal step taken there closes the
menu too. **Fit town** brings the whole
town back on screen. **Saved games** opens **Towns**, the towns on this
phone. **Settings** holds **Sound & haptics**, **Free build** and **Cloud
saves**. **Help**
explains every tool and rule in the web game's words, told for a finger.
Search it for a tool or a word like "bridge". **Show hints again** there
brings back the hints beside the level. **All-tools copy** and **Start sandbox**
sit below, under **Practice**. System Back closes the menu.

In **Towns**, the current town shows first: Resume, the save button,
which shows a tick once the town is saved, and the share button. The
pencil renames it. **New game** starts a campaign on a random map, a
map from a seed from 0 to 4294967295, the original **Hamlet** or one of
the three scenarios. **Import** opens the system file picker for a town
file from the web game, with the same 16 MiB limit as a file another
app sends. Each new game and import is a town of its own. Tap any other
town to open it, its share button to export it, or the bin to delete it
from the phone. The share button saves the town as a JSON file through
the system file saver, or sends it to another app. Either way it is the
file exactly as the phone keeps it, so a town that will not open can
still be recovered. If the last town will not open at launch, the bar
offers **Saved games** in place of the clock.

Each town shows a small picture, how many people live there and how big
its file is. The app draws the picture of the open town when Towns opens
and when you leave the app, so a town you have not opened yet has none.
The pictures stay on this phone: they are in no backup, no cloud save and
no exported file.

**Save a copy** saves the current town under a new name and keeps
autosaving the original. **All-tools copy** saves a copy with every
tool, tile and building, and opens it. Free roads and buses are on
unless you turn them off. **Start sandbox** saves the town, then opens
its map as it started with every tool and Free build. The balance says
**Sandbox**. Nothing in a sandbox is saved, copied or exported. **Exit
sandbox** in the menu returns to the town, and Undo still reaches its
edits. Quitting the app discards the sandbox too. A town file sent from
another app during a sandbox is not opened: the app asks you to exit
the sandbox first.

Towns go with Android's backups and move to a new phone in a transfer.
Android skips the cloud backup of an app above 25 MB. The rules are in
[data_extraction_rules.xml](app/src/main/res/xml/data_extraction_rules.xml)
and, before Android 12, [backup_rules.xml](app/src/main/res/xml/backup_rules.xml).

For developers: the store and the sandbox are in `game`. `Source` names
where the next town comes from: `AllTools`, `Sandbox` and `ExitSandbox`
join the others. The session keeps `sandbox`, and every save path skips
it. The worker keeps the town the sandbox replaced. The screens are in
[app/towns](app/src/main/kotlin/com/playroadwright/towns),
[Settings](app/src/main/kotlin/com/playroadwright/settings) and
[PlayMenu](app/src/main/kotlin/com/playroadwright/shared/PlayMenu.kt). Add a row to the menu
with one `MenuRow` line, and a part of the settings sheet with one entry
in `settingsSections`. [TownFiles](app/src/main/kotlin/com/playroadwright/towns/TownFiles.kt)
holds the file picker and saver for as long as the activity shows, so a
turn of the phone keeps their answer.
[TownPictures](app/src/main/kotlin/com/playroadwright/towns/TownPictures.kt)
draws and keeps the pictures of the towns (raise its `ART` when the map looks
different, so that all of them are drawn again), and `TownStore.facts` reads the
people and the size. [Help](app/src/main/kotlin/com/playroadwright/help/HelpSheet.kt)
takes its text from `help_topics` in Rust, which iOS shows too. The checks are
[TownsCheck](game/src/test/kotlin/com/playroadwright/game/TownsCheck.kt) and
[SandboxCheck](game/src/test/kotlin/com/playroadwright/game/SandboxCheck.kt), and the pictures
[TownsPictures](app/src/test/kotlin/com/playroadwright/TownsPictures.kt).
[BadFileCheck](game/src/test/kotlin/com/playroadwright/game/BadFileCheck.kt) and
[BadFilePictures](app/src/test/kotlin/com/playroadwright/BadFilePictures.kt) open bad town
files from every way in: Import, a file sent from another app, Upload
file, Download & Play and the last town at launch. Each one shows its
message and leaves the open town, Towns and the cloud as they were.

### Round trip between the three games

`scripts/interop.sh` proves that a town file goes from any of the three
games to any other and arrives the same. The web game makes five towns
with its own code and writes them as Export does:

- **Île-aux-Ponts**, River crossing with a name in non-ASCII letters,
  a town and a district inside it, a street with a parallel street and
  turn lanes, a street that turns a quarter circle, a one-way road on
  ramps up to the second level, a divided expressway, an avenue with bus
  lanes, a motorway that bridges the river with a diverging diamond from
  the Layouts tool, a roundabout, a bus line with a timetable and a
  saved camera.
- **River crossing** with its bridge, played on to the second level. Its
  reward is in the town: money, a tile token and buildings to place, three
  of them placed. Its goal is not measured yet, so the phones show the
  tally as Pending. A reward that is still waiting to be shown cannot
  travel: the save leaves out the last level up.
- **Halfway across**, River crossing on its first level, played until
  two of the six workers have crossed, so the tally is partway and the
  money has moved. It has no saved camera.
- **Alderhaven**, the benchmark town, with six bus lines and timetables.
- **Numbered**, a numbered map on its first morning. Its file says which
  map it is, and nothing else says that it plays by the rules of numbered
  maps.

Then the towns go web → iOS → Android → web and web → Android → iOS →
web. Each hop imports every file into a fresh `TownStore`, as Import
does, writes a summary of what the app reads, plays 150 ticks, saves and
writes the slot's file, which is what the share button exports. The iOS
hop is [ios/Interop](../ios/Interop/main.swift), built with the app's own
town code. The Android hop is
[InteropCheck](game/src/test/kotlin/com/playroadwright/game/InteropCheck.kt), which only runs
when the script names a folder. After each hop
[scripts/interop.mjs](../scripts/interop.mjs) checks with the web game's
own reader that:

- the name, camera, map, people, designs and boarding in the file are
  what the web game expects;
- the game is byte for byte the web game's own copy played the same
  number of ticks, so Rust on the phone and WebAssembly play the same;
- the summary the hop read on import matches what the web game reads
  from the same file: name, whether it plays by the rules of numbered
  maps, map title, level, money, clock, people, roads, buildings, tile
  tokens, bus lines, stops, and the goal's buildings left to place, count
  and tally.

`scripts/android.sh` runs it at the end of its checks. To run it again
alone, run `scripts/interop.sh`. It takes under a minute on a quiet
machine. On a Mac it runs every hop. Off a Mac, as in CI, it runs only
web → Android → web. The Android hop is the Gradle task `:game:interop`,
apart from `:game:test`. The phone file pickers are not automated. They add nothing: Import hands the
file's bytes to `TownStore.add`, and the share button writes the bytes
of `TownStore.raw` as they are.

## Roads

Tap **Roads** to open the road catalogue. **Streets**, **One-way** and
**Highways** each list their roads with the lanes, the speed and the
city level that opens them. On Highways, choose **Both ways** or **One
side** before you tap an expressway or a motorway. Both ways draws
along the median and builds both carriageways together.

Pick a road to draw it, as with the street. A tap ahead of the pin
follows the road end smoothly. After a street is built, the pin shows a
plus: tap ahead to go on from it, or tap **New street** to start
elsewhere. A one-way road runs the way you draw it, and its arrows show
which way. Tap the road's name in the bar to switch to another kind. The
pin stays, except when you switch between a divided highway built both
ways and a single road: one pins the median, the other a road end.

From city level 5, tap **Ground**, **L1** or **L2** at the right of the
map while drawing. Pin a start, then tap another height to draw a ramp:
at least 40 m for each level. Undo puts the pin back and keeps the
height you chose for the next point.

The sliders beside **Done** open the road options. The sheet turns
snapping, smooth turns on tap and a held radius on and off, chooses a
short turn or a wide curve from a road end, adds bus lanes to a street
with two lanes or more, and reverses a one-way road before its first
piece. Close the sheet to go on from the same pin. The options last
while you move to another tool and back. Done resets them, whichever
tool is open.
The catalogue opens on the tab you used last.

**Bulldoze**, at the foot of the catalogue, removes buildings and roads.
Slide over a building or a road to see what would go, in red: the
building and what its removal does, or the piece of road with its
length and refund. A building under your finger comes before a road
within reach. Lift to select it, then tap **Remove**. **Cancel** or Back
clears the selection. Undo brings it back. Removing a building is free.
When the piece is a ramp, it asks to remove the ramp and its auxiliary
lane together.

For developers: the street tool is
[StreetTool](game/src/main/kotlin/com/playroadwright/game/roads/StreetTool.kt) and the bulldozer
[RoadRemovalTool](game/src/main/kotlin/com/playroadwright/game/roads/RoadRemoval.kt), each with a
partner in [app/roads](app/src/main/kotlin/com/playroadwright/roads). The
road options are plain data in
[RoadOptions](game/src/main/kotlin/com/playroadwright/game/roads/RoadOptions.kt), which the sheet
changes. [RoadMemory](game/src/main/kotlin/com/playroadwright/game/roads/RoadMemory.kt) keeps
them, the catalogue's tab and its divided highway choice for the
session, as the iOS session and views do. It watches the session, whose
`Watcher.closed` tells it when Done closes a tool. Each street built notes its
pins in the session's history, so Undo and Redo put the pin back. The checks are
`RoadOptionsCheck`, `RemovalCheck` and the road cases of `Check`, ported
from iOS. `RoadOptionsCheck` writes the ramps that the web game then
checks in the round trip.

## Town progress

The level button sits left of the balance at the top of the map, with a
short hint under the level. Tap it for the goals of this level and the
next reward. A goal with a mark at its end takes you to what it is about:
it opens the suggested tool, picks the building to place, opens the card
of a building or a commuter, shows a problem on the map, opens a map layer
or runs the clock. The button stays while the menu is open, hides while a
tool or a card is open, and never shows in a sandbox.

A random map or a map from a seed plays by the rules of the web game's
made-up towns, also after an import, a copy or a cloud restore. A town
with every tool, a sandbox, Hamlet and the scenarios keep their own rules.
Levels 1 to 3 of a made-up town show a guided card under the level: the
next street or building, one worker's way to work with **Follow worker**
and **Run fast**, or the shops that wait for supplies. Tap **−** to fold
it. **Show map hints** in the town overview hides it. In a new town,
**Preview a street** draws a first street to copy, with its length and
price.

A new level opens a window with its money, the map tokens and the goals.
The clock waits until you close it with **Continue**, Back or one of its
buttons. Tap a new building to place it. At level 2, tap a new road or
layout to use it. Later levels only name them.

A banner above the tools shows the day that ended at midnight, and the
comparison of commutes after a road edit. Close the comparison and it stays
away until the next road edit. A banner hides while a sheet is open. The
day stays for 15 seconds of play. It tells how many workers were on time
and the operating result, with deliveries and buses in it. Tap its last
line to see the worst junction, or the road report of a made-up town.

In the town overview the longest queue comes first when there is one, with
advice and two ways to look at it. It stays where it is until a road edit,
so nothing moves while a town grows. Then come happiness, the average trip,
cars on the road and jobs filled. A small line shows how the first three
changed since you opened the town. Tap a number to show its layer on the
map, and tap it again to hide the layer. Below are the last day,
**Statistics**, **City finances**, the letters, the road report, the worst
junctions, the goals and the map tiles.

**Road report** compares commutes before and after a road edit. In a
made-up town it also says who was faster or slower and how many loads
arrived. Tap a queue to open the lanes of its junction. It stays folded or
open as you left it while the overview is open.

**City finances** shows today, the recent days, the forecast and what
changes the balance. The price of a road edit says what it adds to the
daily upkeep.

**Map tiles** shows the town's land. With a token, tap a + next to the
town, then **Unlock**, and the sheet names the new tile. In a made-up town
a tap on a + scouts the tile first, with or without a token. Its card shows
the terrain and the sites found there, and the target on a site shows it on
the map. The card warns when the purchase would leave no token for a site
the town needs, and it can swap an empty outer tile for this one. When the
tokens of the town cannot reach a site it needs, the card offers the tile
on credit, and the balance says how many tokens the town owes. The next
levels repay them before they give a token. Undo and Redo take back a swap,
and not a purchase. A purchase closes the card, unless the town now lacks a
site: then the card that offers the tile on credit opens. A swap or a tile
on credit leads to its site on the map. From level 2, a town with people is
told there is room for a second town.

**Free build** in the settings makes roads and buses free, but the days pay
nothing. It hides **City finances**. Each town remembers the switch. The
sandbox is always free, so it has no switch.

[Progress](game/src/main/kotlin/com/playroadwright/game/progression/Progress.kt) follows the town
through `Session.Watcher`. It reads the reward, the day report and the
buildings while the town steps, before the new status shows, so a level
reward or midnight is never missed between two frames, nor when a load
that began during a step fails. The
screens live in [Progression](app/src/main/kotlin/com/playroadwright/progression),
[Accounts](app/src/main/kotlin/com/playroadwright/accounts) and [Land](app/src/main/kotlin/com/playroadwright/land).
Rust writes the words of the goals, the days and the accounts, so both
phones say what the web says. `StreetSketch` keeps the street to copy.
`ProgressionCheck`, `DailyCheck` and `AccountsCheck` are ports of the iOS
checks. `GoalGuideCheck` and `GeneratedTownsCheck` cover made-up towns, and
`GoalPictures` takes their pictures.
[QueueReview](game/src/main/kotlin/com/playroadwright/game/progression/QueueReview.kt)
keeps the queue of an open overview until a player's edit.
`TownOverviewCheck` and `OverviewPictures` test the overview.

## Towns and districts

Open **Menu → Towns & districts** to plan the borders of towns and
districts. The planner covers the map and holds the clock still until
you tap **Done**. Choose **New town** and drag to paint, or choose **Box**
from the brush size menu and drag between opposite corners. **Pan** moves
the map with one finger, and two fingers pinch to zoom at any time. A
second finger cancels the stroke in progress. The arrow takes back one
stroke.

Tap **Name & market** to choose a name and a speciality. **Done** returns
to the draft and **Save** applies it. Pick a town and choose **New
district** to paint inside it. The brush protects other towns,
neighbouring districts and the districts inside a town you edit. **Edit →
Name & market → Remove area** removes an area, and the districts inside a
town go with it. Roads, buildings and residents stay. System Back drops
the draft, then leaves the planner. After the planner, Undo and Redo in
the play bar take back and bring back each saved plan.

Tap an area on the map or choose its name at the top. **Report** compares
populations, markets, jobs filled and the workers, arrivals and shoppers
who cross a border, tells how many shop visits came by bus, and suggests a
route to check. While a made-up town plans its second town, **Show blue
ring** in the report frames the place to plan it around: a shop with fresh
supplies for a speciality, or a workplace with free jobs. Tap a town in the
report to frame it on the map. Gold dots mark shops with an open speciality
market. With land to unlock, **Map tiles** leaves the planner for the map
tiles. The names of the towns show on the play map. The planner has its own
view, so the play map stays where it was.

For developers: [AreaPlanner](game/src/main/kotlin/com/playroadwright/game/areas/AreaPlanner.kt)
is a tool with no button that keeps the clock still and draws nothing on
the play map. It reads Rust's area report and saves a plan with
`Session.commit`, so the play bar's Undo takes it back.
[AreaDraft](game/src/main/kotlin/com/playroadwright/game/areas/AreaDraft.kt) paints one area and
[AreaReport](game/src/main/kotlin/com/playroadwright/game/areas/AreaReport.kt) reads the totals.
The app shows the planner with `AreaCover` over the play screen, which a
screen reader then skips, and draws its own map in
[AreaMap](app/src/main/kotlin/com/playroadwright/areas/AreaMap.kt), with an `OverviewView`
that starts from the play map's picture of the whole town. `AreaCheck` ports the iOS
check and writes the plan that the round trip gives the web game.
`AreaPlannerCheck` tests the planner, and `AreaPictures` takes its
pictures.

## Edit a junction

Tap **Junctions** on the play bar. The clock stops until you pick a
junction. Then the town runs on behind the panel, if it did before. If the panel
covers the junction, the map moves once to show it above or beside the
panel. Every
junction shows a yellow ring. Tap a ring, or slide to it with the magnifier, to
open its panel; the ring turns white. On a new River crossing map, build
the bridge first to get a junction at each end. In the town overview,
**Junction lanes** beside the worst queue centres it and opens its lanes.

- **Signs**. Pick the direction traffic comes from in the diagram or
  the row below. Choose None, Yield or Stop. Priority applies along the
  whole road. Local signs override it. Working lights suspend the signs.
- **Lights**. Turn lights on for automatic phases. Pick a phase and use
  minus or plus to change its duration. Tap an incoming lane to change
  its light. Dashed green turns give way. Scroll for phase order, adding
  or deleting phases and restoring automatic phases. The card at the top
  tells which phase has the lights and how many seconds are left. Below the
  lanes you read how much of the green was used, its share of the cycle, the
  longest queue and how long the sample is. After a change to the times it
  also shows the numbers from before.
- **Lanes**. Choose an incoming lane and tap a destination to change
  where drivers may go. Ways out that the lane does not have are dashed in
  the diagram, and you can tap them there too. Lanes are numbered from the
  kerb. Each road must keep a way out.

Edits save at once, and Undo and Redo in the panel take them back. While
an edit is on its way, they wait. **Reset junction** restores automatic
connections and removes local signs and lights, but puts back the lights a
crossover has by default. It leaves priority roads alone. **Done**, Back or a tap beside the panel puts the junction down,
to choose another.

The **Layouts** tab, first in the panel, previews a new layout on the
junction. A street junction of three roads or more offers **Add turn
lanes** and the roundabouts under **Convert to roundabout**; a ring
offers **Roundabout slips**. The preview takes the place of the panel:
check it, then tap **Build**. **New layouts** in the bar opens the road
catalogue on its Layouts tab.

For developers: [JunctionTool](game/src/main/kotlin/com/playroadwright/game/junctions/JunctionTool.kt)
is the tool. It picks a junction, holds its panel and sends each edit
through `Session.commit`, so Undo and Redo reach it.
[JunctionSelection](game/src/main/kotlin/com/playroadwright/game/junctions/JunctionSelection.kt)
holds what the panel reads from a `JunctionView`. `session.junctions()`
opens the tool, and `session.junctions(panel)` opens it on a junction;
**Edit junctions** on the road catalogue's Layouts tab calls the first. The
[partner](app/src/main/kotlin/com/playroadwright/junctions/JunctionPartner.kt) rings the
junctions and keeps the [panel](app/src/main/kotlin/com/playroadwright/junctions/JunctionPanel.kt)
in the sheet while one is picked. `JunctionCheck` ports the junction
cases of the iOS `Check`, and `JunctionPictures` takes the pictures.

## Map layers and town statistics

Tap **Layers** at the right of the bottom bar and pick a layer.
**Congestion** compares each road's slowest lane with travel at the speed
limit. **Traffic flow** shows seconds lost per lane, and **Lane usage**
counts the vehicles on each lane. **Logistics** traces freight from
suppliers to buyers. **Trip access**, **Noise** and **Air pollution** colour
each plot, and **Happiness** colours the homes and shows how far parks
reach. On the freight map each link has one of seven states, from working
well to no supplier in reach. The key names and counts them, and a held
finger reads the state of a building in words. Tap a building to see only
its own links. In a made-up town, Noise and Air pollution also colour the
ground with the estimated penalty at each place. Pick one group in the key
to see its plots. **Bus demand** shows where workers live and work: **Estimated reach**
counts them by the bus lines they could use, and **Commuting now** by how
they travel at this moment. The key under the balance uses the same colours
and ranges as the web map.

Tap a colour in the key to show only that group. **Find next** centres the
next match and folds the key. On the bus map it follows one commute at a
time, from the busiest group of homes and jobs. Tap the title to fold or
unfold the key, **All** to clear the filter and **×** to turn the layer off.
The key hides while you draw a road, but stays while you draw a bus line.
The layer stays on when you open another town. The Access and Logistics goal steps, **Review traffic** and the
queue's **Lane delay** in the town overview open their layers and close the
menu, and the commute banner and the guided card hide while a layer shows. Lane delay centres
the queue and shows the traffic flow.

Rings with a number mark the three junctions where drivers lost the most
time. A road you built or changed gets a label that tells how drivers took
to it. In a numbered town the labels hide while you build; the rings
stay. TalkBack reads both as a list over the map.

**Statistics** opens from the layers sheet and from the town overview.
Its **View on map** buttons show a layer and close the sheets and the menu.
Six charts show trip time, queues, budget, happiness, people and vehicles
over 6, 12 or 24 game hours, with a point every 30 game minutes. Tap or drag
on a chart, or slide the time control, to read all six at one time. Back or
**Done** closes the page. Layers, filters and readings stay out of saves.
**Bus performance** opens the charts of the first bus line, or the list of
lines when there are none.

For developers: the layers and the survey are plain Kotlin in
[game/overlays](game/src/main/kotlin/com/playroadwright/game/overlays), and the
statistics windows in
[game/statistics](game/src/main/kotlin/com/playroadwright/game/statistics).
[MapLayers](game/src/main/kotlin/com/playroadwright/game/overlays/MapLayers.kt) follows the town
through `Session.Watcher`: it reads the shown layer while the town steps,
and again after an edit, an undo or a load.
[OverlayView](app/src/main/kotlin/com/playroadwright/overlays/OverlayView.kt) draws what it shows on
the lanes between the map and the traffic. `TrafficView` draws the part on
raised roads over each deck, and the field, the plots and the freight over
the vehicles. The lens draws it all too. The key, the picker and
the statistics live in [app/overlays](app/src/main/kotlin/com/playroadwright/overlays)
and [app/statistics](app/src/main/kotlin/com/playroadwright/statistics). The
checks `OverlayCheck` and `SurveyCheck` are ports of the iOS ones and write
the layers and the survey for the round trip. `OverlayDrawingCheck` checks
the pixels the layer paints, and `LayerPictures` takes the pictures.

[MapStudy](game/src/main/kotlin/com/playroadwright/game/study/MapStudy.kt) reads
what the map tells beside the layer: the rings, the labels on roads, the
field of noise and air, and what lies under a finger held still
([HeldReading](game/src/main/kotlin/com/playroadwright/game/study/HeldReading.kt)).
It asks Rust beside the edit queue, so a road never waits for it. The app
draws all of it in [app/study](app/src/main/kotlin/com/playroadwright/study).
`TownStudyCheck` and `HeldReadingCheck` test it, and `HeldReadingPictures`
takes the pictures.

## Run buses

Tap **Transport** on the play bar to open the bus manager. The town goes
on playing, and the map still moves with one finger. **New line**, in the
manager or as **New** in the bar, starts a line: tap streets in order to
place its stops. Hold or slide a finger for the magnifier, and use two
fingers to move the map. Tap a stop that is already there to share it
with another line. The circles show how far people walk to each stop.
The line above the bar counts the commuters in reach and says who gains
or loses access. It does not predict who will ride. Turn on **Bus demand**
in the bar to see under the route where workers live and work. **Place a stop** puts
down a stop of no line yet, and **Done** ends it.

While you draw a line, the bar shows **Cancel** and Undo and Redo of one
stop edit. **Review** opens the plan of the line: its name and colour, the
residents and jobs at each stop, its service, the demand of each hour and
the stop times each way. The menu beside a stop inserts a stop before or
after it, or takes it out of the route. **Start line** buys any buses the
line needs and saves it. **Cancel**, or Back, asks before it throws the
draft away. A new line starts with two buses, or three with free building.

For the service, choose all day or three to five periods. **Set by**
changes the buses of a period or the gap between them. **At limit** marks
a period where more buses would not come more often. Zero buses turns
service off for a period. Touch the demand chart, or slide along it, to
read an hour. **Match demand** shares the buses out by each period's
busiest hour, from nearby shifts until the line has recorded trips. The
line keeps its peak fleet, and the daily cost follows the scheduled hours.

Tap a line on the map to open its page. Where lines share a road, tap again
for the next one. **Lines** opens the manager. Tap **Name**, **Fleet**, **On board** or
**Waiting** to sort the lines, and again to turn the order round. A line's
page shows what each bus does, today's cost and result, and who waits at
each stop. **Show on map** fits the whole route between the bars, and
**Show only this line** hides the others. **Schedule** changes its service. **Copy line** starts a new line
with the same stops and service. Pausing a line, deleting it and buying
buses to resume it each ask first. Deleting a line keeps its stops.

**Bus performance** has six charts for up to seven days, with the money of the
chosen day. **Stop pressure** lists the stops with full buses or long
waits, and **Find stop** shows one on the map. **How we count** explains
the figures. Tap a stop on the map or in the manager to see the next
buses, how full they are, who waits for where and why a line does not
come. Open pages keep up as the town plays.

System Back closes the manager first. Then it asks to discard a draft,
ends placing a stop, or closes the tool.

For developers: [BusTool](game/src/main/kotlin/com/playroadwright/game/transit/BusTool.kt) is the
tool. It keeps [Transit](game/src/main/kotlin/com/playroadwright/game/transit/Transit.kt), what
Rust says about lines and stops, and the draft, as the iOS session does.
Rust words the pages: `bus_line_page`, `bus_report`, `bus_stop_board`,
`bus_draft_notes` and `bus_schedule`. Every request goes through
`session.change`, since a tap may place a stop. Bus edits are ones Rust's Undo cannot take back. Undo and Redo of
roads start the manager again. The tool follows the town through
`Tool.stepping`, so an open page stays current. The page of a line plans
its route again, so it follows only once a second. The
[partner](app/src/main/kotlin/com/playroadwright/transit/BusPartner.kt) draws the lines and
fills the bar, and shows the [manager](app/src/main/kotlin/com/playroadwright/transit/BusManager.kt)
in the shared sheet while the tool has a page. `TransitCheck` ports the
iOS check, and the round trip checks the timetable and the saved line
against the web game. `TransitPictures` takes the pictures.

## Previews of roads

Every tool that builds a road shows it as it will look when it is built:
its surface, lanes and arrows, its decks and pillars, the lanes for buses
and the slips of the turns. A blue edge says that it is only a plan. Ticks
along it are 10 m apart, with a longer one each 50 m, and a bar at a free
end is as wide as the road. Rings mark what it joins.

A building that moves back, goes away or gets a noisier road shows on the
road, and one that goes has a cross. A road that cannot be built is flat
red, with the building in its way, and the line above the bar says why.
Tools that take roads away, such as **Cut** and **Remove lane**, mark them
in flat red too.

For developers: `finished` of a preview says all of this.
[PlanLine](game/src/main/kotlin/com/playroadwright/game/plans/PlanLine.kt) splits a road
into the parts of each level. A partner keeps a
[PlanLayer](app/src/main/kotlin/com/playroadwright/plans/PlanPainter.kt). It lays a plan out
once in `PlanShapes`, so drawing it again makes nothing new.
`PlanLineCheck` checks the rules and `PlanDrawingCheck` the paint.

## Road edits

Above the road cards, choose what a card does: **Draw**, **Upgrade**,
**Reshape**, **Grid** or **Parallel**. Grid picks 64, 92 or 128 m
blocks, and Parallel picks 40, 60, 80 or 120 m between road centres.
Reshape opens the map at once with the road you drew last.

- **Upgrade**: tap a road or drag along several, then lift to apply.
  Drag the way one-way traffic should run. Tap a matching one-way road
  to reverse it.
- **Reshape**: drag a ground road to bend it or a junction to move it.
  For a precise move, tap to pin it, then tap the destination. Back
  drops the pin.
- **Grid**: tap the first corner and the end of one side. The guide
  turns in 15° steps. Hold on the far side to see the price, then lift
  to build. Back removes one pin.
- **Parallel**: tap beside a ground road and slide to change sides.
  Lift to see the price, then tap **Build**.

The **Tools** tab holds **Paint bus lane**, **Add lane**, **Remove
lane**, **Add bus lane**, the two brushes that cut a strip of road, and
**Clear traffic**. The clock stops while you work. Add lane and Add bus
lane pin a kerb: tap the end, check the stripe and the price, then tap
**Build**. Remove lane previews the outer lane, and **Remove** confirms
it. Clear traffic selects the vehicles under the stroke. Clearing
cannot be undone. A hint above the bar says what to do next, and red
explains why a change would fail. Undo and Redo in a tool's bar carry
their names.

Tap a road during play for its card. **Add lane** and **Reshape** pin
the road at the tap. **Remove lane** and **Upgrade** preview the change
for **Apply** or **Remove**. **Remove road** selects the road for the
bulldozer. If the road changed under the card, select it again.

For developers: the tools live in
[game/roads/advanced](game/src/main/kotlin/com/playroadwright/game/roads/advanced).
[RoadEditTool](game/src/main/kotlin/com/playroadwright/game/roads/advanced/RoadEditTool.kt) runs
upgrade, reshape, grid, the lane modes and the brushes through
`changeRoad`. [ParallelTool](game/src/main/kotlin/com/playroadwright/game/roads/advanced/ParallelTool.kt)
previews and builds a parallel road, and
[TrafficTool](game/src/main/kotlin/com/playroadwright/game/roads/advanced/TrafficTool.kt) clears
vehicles. A tool previews a change, then commits it in the same queued
action, so Undo takes back the whole edit. The partners, the Tools tab
and the road card actions are in
[app/roads/advanced](app/src/main/kotlin/com/playroadwright/roads/advanced).
To add a card to the Tools tab, add one line to `roadToolCards` in
[RoadTools](app/src/main/kotlin/com/playroadwright/roads/advanced/RoadTools.kt). The checks
are `RoadEditCheck`, `AdvancedRoadCheck` and the parallel half of
`ParallelAndTurnCheck`, ported from iOS. `AdvancedRoadCheck` writes the
grid and lane towns that the web game checks in the round trip. The
pictures are in `RoadEditPictures`.

## Highways and layouts

Inspect a motorway or expressway and tap **Add exit** or **Add entrance**.
The tool starts at the point you tapped. A highlighted edge shows where a
ramp can leave, and the arrows show which way cars travel. The first
curve is a suggestion. Tap a town road ahead of the exit or behind the
entrance to connect it. An open end still needs a road. **Back** lets you
move the highway attachment. Check the extra lane and the price before
tapping **Build**. The guided tool needs space for a lane and a ramp of
at least 30 m. On the Highways tab, the links under the roads open the
same tools, **Slip road** to draw a ramp by hand, and the interchanges.

Open **Roads → Layouts** for ready-made junctions. **Roundabouts**,
**Interchanges** and **Turn lanes** each list their cards. Pick a card,
then tap the map to preview. The clock stops. Red means the layout cannot
be built, and the message says why. Tap another spot to move the
preview. On open ground, press at the centre of an interchange and drag
to turn it in steps of 1°. Tap the rotation button to adjust the preview
by 1°, 5°, 15° or 90° in either direction. A
straight highway sets the angle itself. Tap away from it to use your last
manual angle again. Pan or zoom with two fingers. Back or a new layout
resets the angle. A locked interchange card still previews; a locked
roundabout or turn-lane card cannot be picked. **Build** places the
whole layout, and **Undo** removes it in one step. Tap the layout name in
the bar to switch cards.

For developers: the tools live in
[roads/highways](game/src/main/kotlin/com/playroadwright/game/roads/highways) (`RampTool` and
`RoundaboutSlipsTool`) and [Layouts](game/src/main/kotlin/com/playroadwright/game/layouts)
(`LayoutTool`), with their partners, cards and map drawing in the same
folders under [app/src/main/kotlin](app/src/main/kotlin/com/playroadwright). The checks
`HighwayCheck`, `LayoutCheck` and `TurnLanesCheck` are ports of the iOS
ones; `RoundaboutSlipsCheck` covers the slip roads. `HighwayPictures`
draws the tools, the Layouts tab and the junction panel's Layouts tab.

The **Tools** tab starts with **Add exit** and **Add entrance**, and shows
**Roundabout slips** before Clear traffic, from the slip road's level:
tap the centre of a four-way roundabout to preview a slip lane for each
right turn, then **Build**. The cards are `rampToolCard` and
`roundaboutSlipsToolCard` in `roadToolCards`.

On the Layouts tab, **Edit junctions** opens the junction tool. The
junction panel's own Layouts tab previews a layout or slips on the
junction it shows, through `previewJunction` and `previewSlips`; see
[Edit a junction](#edit-a-junction).

## Copy, cut and paste an area

**Copy area**, in the Tools tab of the road catalogue, opens the
clipboard. Drag a box over the map, or tap two opposite corners. The box
takes whole roads and whole buildings only: blue shows what it holds.
**Roads** and **Buildings** under the line above the bar choose what it
takes, with how many of each. **Copy** keeps the original. **Cut** asks
first, then removes what the box holds and refunds the roads; residents
leave and workers lose their jobs, and Undo brings the buildings back
empty.

After Copy or Cut, tap or drag to see where the copy would go: green
where it fits, with its price, red with the reason where it does not.
**Paste** builds it, and the copy stays for the next paste. **New box**
selects again, and the clipboard button beside the filters pastes the
last copy again. Back drops the box, its first corner or the paste
position, then closes the tool. Undo and Redo take back a cut or a paste.
While a cut or a paste is under way, the whole bar waits, Back too.
Opening another town empties the clipboard. Two fingers pan and zoom the
map.

For developers: [ClipboardTool](game/src/main/kotlin/com/playroadwright/game/roads/clipboard/ClipboardTool.kt)
is the tool. Rust holds the copy and the one preview it may confirm.
`ClipboardMemory` keeps the filters and what was copied while the player
moves between tools, and forgets them when another town opens. Open the
tool with `session.openClipboard()`, as the Tools tab's
`copyAreaToolCard` does. The
[partner](app/src/main/kotlin/com/playroadwright/roads/clipboard/ClipboardPartner.kt) draws
the box and the preview, and
[ClipboardControls](app/src/main/kotlin/com/playroadwright/roads/clipboard/ClipboardControls.kt)
the filters and the bar. `ClipboardCheck` ports the iOS check and writes
the two pastes that the web game checks in the round trip.
`ClipboardPictures` takes the pictures.

## Google sign-in and cloud saves

Tap **Sign in with Google** in Towns, or in the cloud part of Settings.
Google's page opens in a browser tab over the game. Use the same Google
account as on the web and on iOS. Once signed in, Towns has two pages at
the top: **On device** and **Cloud saves**.

**Download & Play** opens the latest save of a town, and **Earlier
versions** opens an older one. Each download becomes a new town on this
phone, which starts at normal speed and stays there offline. Nothing
else on the phone changes. Leaving the cloud page, or the app, during a
download keeps the town that is open, and a download that ends just as
the app leaves opens paused. Choose **Upload** on the new town to start
its own backup history.

While signed in, new games, imports and copies back up by themselves.
Choose **Upload** on an older town, or **Upload file** for a town file
from the web game. The starter town, all-tools copies and the sandbox
stay on the phone. Each town shows **Local only**, **Upload pending** or
**Local + cloud**. During play the app groups saves for up to a minute.
It retries when the app starts, when it comes back to the screen and
when the network returns. The refresh button at the top of Towns syncs
now. The latest three versions of each town stay in the cloud. **Stop
backup** and **Sign out** leave the cloud history as it is, and every
town stays on the phone.

For developers: [game/cloud](game/src/main/kotlin/com/playroadwright/game/cloud)
holds the port of the iOS cloud. `Supabase` makes the calls with
`HttpURLConnection` through one `send` function, which the checks
replace with a fake server. It uses the web project's public Supabase
address and publishable key, as iOS does. `GoogleLogin` makes the PKCE
address and reads the code from the redirect, and `CloudSaves` keeps the
account, the history and the one job that may talk to the server. The
session tells it about every save. `CloudCheck`, `CloudServerCheck` and
the `checkCopySync` case of `SandboxCheck` port the iOS checks.

[app/cloud](app/src/main/kotlin/com/playroadwright/cloud) opens Google's
page in a Custom Tab, with no library. Supabase sends the browser back
to `com.playroadwright.dev://auth/callback` for local builds or
`com.playroadwright.android://auth/callback` for the store bundle. The one-use verifier waits in the activity's saved state, so
the sign-in still ends well when Android closes the app while the browser
is open. Coming back without a redirect drops the attempt quietly. The
login is a file in `noBackupFilesDir`, sealed with an AES key in the
Android Keystore. The backup rules name only towns, so the login never
leaves the phone. `ConnectivityManager` tells the app when a network
comes back, while the app shows. `CloudPictures` takes the pictures with
a made-up server, and the tests keep their keystore in memory, since
Robolectric has none.

A signed-in pass on the emulator has tried the real server: Google's
page in the Custom Tab, **Upload**, **Earlier versions**, **Download &
Play** and **Sign out**, which holds after the app restarts.
