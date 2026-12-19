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
