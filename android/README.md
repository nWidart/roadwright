# Roadwright for Android

This is the start of the Android app. It opens a generated town in the Rust
simulation and shows its clock running. There is no map yet. See
[the plan](../docs/android-plan.md) for what comes next.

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

Open **Roadwright**. The clock and tick count should move. The release
build is shrunk and signed with the debug key, so it runs on an emulator
but cannot go to a store.

## Layout

- [game](game) is plain Kotlin with no Android imports. It holds the
  generated bindings and everything that needs no screen: the town store,
  the clock and the session that the screens read. Tools come later. Its
  tests run on this machine against the host Rust library, like the Swift
  host checks they are ported from. No emulator is needed.
- [app](app) is the Android application: Compose screens and, later, the
  map views.

`game` compiles against JNA as a jar. `app` ships JNA as an AAR, which
holds the Android library. The jar stays off the app's classpath.

[The shrinking rules](app/proguard-rules.pro) keep JNA and the bindings
whole. JNA finds Rust by name while the game runs, so a missing rule fails
on the phone and not in the build. Try the release build on an emulator
after changing them.
