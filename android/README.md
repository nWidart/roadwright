# Roadwright for Android

This is the start of the Android app. It opens **River crossing**, draws
the map and plays the town at three speeds. There are no tools yet, so
the town cannot be changed. See [the plan](../docs/android-plan.md) for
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
the sounds from the web game, which needs Node and the WebAssembly tools
from [the main README](../README.md). It runs the `game` tests and builds the Rust
libraries for arm64 phones and x86_64 emulators. Run it again after
changing Rust, the building art or the sounds. The bindings, libraries and
assets go under `target/mobile`. Keep them together and out of Git.

The building art is one file, `lots.json`: the filled shapes of every
building, for the app to draw. The sounds are the ones the iOS app ships.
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
needs: Node.js 22.18 or newer, the `wasm32-unknown-unknown` Rust target and
the wasm-bindgen version in [wasm/Cargo.toml](../wasm/Cargo.toml).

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
itself. The [.run](.run) folder adds three more to the same menu:

- **Prepare Rust and assets** runs `scripts/android.sh`. Run it after a
  change to Rust, the building art or the sounds, then sync Gradle.
- **Game tests** runs the `game` tests on this machine.
- **Check the APKs** runs `scripts/build-android.sh`.

The two scripts run in the Terminal tool window, so they see what your
shell profile sets: `ANDROID_HOME`, `ANDROID_NDK_HOME`, `cargo` and `node`.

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

Leaving the app pauses the town and saves it. The next launch opens the
same town with the same view, also with no network. A fresh launch starts
at 2×.

The release build is shrunk and signed with the debug key, so it runs on
an emulator but cannot go to a store.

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
  the part of `TrafficView` that is plain Kotlin: unboxing the float lists
  once per step and placing every vehicle with `VehiclePose` every frame.
  Only a phone paints.
- **Input.** Kotlin has no queued cancel yet. The second timing waits for
  whatever the queue holds instead, which is the step being worked on.
- **The float lists.** The benchmark ends by measuring what the plan's
  [bridge problem](../docs/android-plan.md#the-one-known-bridge-problem)
  is about, for 100 steps of each town. "Whole call" is `Game.advance`:
  Rust and the reading together. "Reading the Status" is only the
  generated Kotlin turning the answer into a `Status` with three
  `List<Float>`, timed again on the same bytes. "Unboxing" is the copy to
  `FloatArray` that `TrafficView` makes once per step. "Packed" reads the
  same floats from bytes instead, as packed lists would. It leaves out the
  rest of the `Status`, freeing the Rust buffer and reading from native
  memory, so it flatters packing a little. The map is measured the same
  way. The KiB are what the thread allocated. One pass is timed and a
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
The benchmark plays no sound. An emulator runs x86_64 code on this Mac,
so only a real phone says how fast a phone is.

## Layout

- [game](game) is plain Kotlin with no Android imports. It holds the
  generated bindings and everything that needs no screen: the town store,
  the clock, the session that the screens read and the map maths. Tools
  come later. Its tests run on this machine against the host Rust library,
  like the Swift host checks they are ported from. No emulator is needed.
- [app](app) is the Android application: the map views, touch and the
  Compose screen over them.

### The map

Rust hands over the map as long lists of numbers.
[MapPaths](game/src/main/kotlin/MapPaths.kt) decodes them once per change
into lines and bounds, off the main thread.
[MapShapes](app/src/main/kotlin/Map/MapShapes.kt) turns the lines into
paths, also off the main thread, while the screen keeps the last map. Only
the first map of a new map view is built on the main thread, so the town
never opens on an empty screen. [MapArtwork](app/src/main/kotlin/Map/MapArtwork.kt)
paints the paths.

Compose hosts one [MapView](app/src/main/kotlin/TownSurface.kt). It holds
two plain views and works out pans and pinches by hand, as iOS does. The
camera counts in dp, which are the points of iOS, so a saved view looks
the same on both phones.

- [OverviewView](app/src/main/kotlin/Map/OverviewView.kt) draws what
  stands still. Zoomed out, it shows a bitmap of the whole town, at most
  2560 pixels on a side, and up to two sharper bitmaps of where the camera
  has been. Each sharp one holds at most as many pixels as 2560 by 2560,
  in any shape. All are painted off the main thread. Android drops the
  sharp ones when it is short of memory or the app leaves the screen.
  From zoom 0.65 on, the view draws the map fresh, with lane markings.
- [TrafficView](app/src/main/kotlin/TrafficView.kt) draws vehicles and
  signal lamps over it. While traffic moves it draws every frame and
  blends each vehicle between two steps. It draws 60 frames a second at
  most when the phone saves power or runs hot.

[LotArt](app/src/main/kotlin/Buildings/LotArt.kt) paints each building
model from `lots.json` into a bitmap and keeps it. The art shows the lot
and one metre around it.

A [view model](app/src/main/kotlin/PlayModel.kt) holds the session, so
turning the phone does not load the town again.

`game` compiles against JNA as a jar. `app` ships JNA as an AAR, which
holds the Android library. The jar stays off the app's classpath.

[The shrinking rules](app/proguard-rules.pro) keep JNA and the bindings
whole. JNA finds Rust by name while the game runs, so a missing rule fails
on the phone and not in the build. Try the release build on an emulator
after changing them.
