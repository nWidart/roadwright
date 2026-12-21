# Roadwright for Android: plan

Written on 19 December 2026 against `b121e763`. The iOS app at that commit
is the model. Read [the iOS guide](../ios/README.md) and
[the native handoff](native-handoff.md) first.

**Port the iOS app to Kotlin. Do not design a second game.** The iOS app
already answers the hard questions: how a finger draws a road, where the
magnifier goes, what each sheet shows. The Rust bridge already serves every
tool. Android needs a new client, not new rules.

## What exists today

| Part | State | What Android does with it |
| --- | --- | --- |
| [sim](../sim) and [wasm](../wasm) | The rules, the editor, undo and map data | Links them unchanged |
| [native](../native) | 59 methods on `Game`, 55 records and enums, all through UniFFI | Uses the generated Kotlin. [BridgeTest.kt](../android/game/src/test/kotlin/com/playroadwright/game/BridgeTest.kt) already runs on the host |
| [ios/Roadwright](../ios/Roadwright) | About 15,000 lines of Swift in 20 feature folders | Ports it folder by folder |
| `ios/*Check.swift` | About 4,000 lines of host checks that need no phone | Ports them to JUnit, one file for one file |
| [roundtrip.mjs](../ios/roundtrip.mjs) | Proves Swift and the web game agree on saves, layers and surveys | Runs the same script against Kotlin output |
| [buildings.mjs](../ios/buildings.mjs), [audio.mjs](../ios/audio.mjs) | Bake web artwork and sound for the phone | Gain an Android output |
| Supabase project | Auth, the `towns` bucket and `town_backups()` | Calls the same endpoints |

The owner's Mac has the tools in [Set up a Mac](#set-up-a-mac). With them,
`cargo ndk` builds the bridge for `arm64-v8a` and `x86_64` in about a
minute. Both libraries come out aligned to 16 KB pages.

## Architecture

```text
android/app      Kotlin + Compose           screens, sheets, toolbars
                 Android views + Canvas     the map, traffic, touch
                 Android services           files picker, Keystore, sound
        |
android/game     Plain Kotlin, no Android   Session, Worker, tools, town
                 imports                    store, cloud client, playback
        |
                 Generated UniFFI Kotlin    target/mobile/kotlin (not in Git)
        |  JNA
native  ->  wasm  ->  sim                   libroadwright_native.so
```

### Two Gradle modules

- **`android/game`** is a Kotlin library for the JVM. It holds the generated
  bindings and every piece of logic that needs no screen. Its tests run on
  the Mac or on Linux against the host Rust library, the way the Swift host
  checks do. No emulator is needed.
- **`android/app`** is the Android application. It holds Compose screens,
  the map views and the code that talks to Android.

The split is the same one `scripts/ios.sh` makes when it compiles a list of
Swift files without UIKit. Here the compiler enforces it. Both modules use
the same feature folder names as iOS: `Roads`, `Buildings`, `Junctions`,
`Transit` and so on.

`game` needs JNA as a jar to compile and test. `app` ships JNA as an AAR,
which carries the Android native part. Declare the jar `compileOnly` and
`testImplementation` in `game` so the two never meet in one build.

### Threads

Copy the iOS model.

- **Worker** owns the town and makes every bridge call. Give it a
  dispatcher with one thread: `Dispatchers.Default.limitedParallelism(1)`.
  This is the Swift actor.
- **Session** lives on the main thread. It keeps the published state in
  Compose snapshot state (`var bar by mutableStateOf(...)`), which is the
  closest match to `@Published`. It works in plain JVM tests.
- **The input queue** is one channel of suspending actions read by one
  coroutine. Gestures, saves and file changes run in the order they were
  sent. Keep the `generation` and `gesture` counters that drop stale
  previews.
- An Android `ViewModel` holds the Session so a rotation does not reload
  the town. When the activity stops, pause and save, as iOS does when the
  scene goes inactive. Android may kill the app in the background. The next
  launch reopens the most recent town, as on iOS.

### The map

Compose hosts one `MapView` through `AndroidView`. Inside it, plain views
stacked like the iOS ones:

| View | Draws | When |
| --- | --- | --- |
| `OverviewView` | Cached bitmaps: the whole town, plus up to two sharper regions. Port [MapImageRegion](../ios/Roadwright/Map/MapImageRegion.swift) and its 2560 pixel budget | Rendered off the main thread on map change or zoom |
| `SceneView` | Tool previews, pins, highlights | On state change |
| `OverlayView` | Map layers | On layer or zoom change |
| `TrafficView` | Vehicles and signal lamps, blended between steps | Every frame, only while traffic moves |
| `LetterPinsView` | Envelopes and hearts | On mail change |

Use `android.graphics.Canvas` everywhere. It is the direct match for Core
Graphics, so drawing code ports line by line. Use views and not Compose
`Canvas` for the map: touch handling ports from `UITouch` to `MotionEvent`
with no change of model, and nothing recomposes sixty times a second.

Keep `MapPaths` in two halves. `game` decodes the Rust arrays into plain
float arrays and bounds. `app` turns them into `android.graphics.Path`.
`Path` does not exist on a plain JVM.

Touch: port the finger set, the idle tap, the hold timer, the stroke and
the 1.8× magnifier as they are. Work out pan and pinch by hand, as iOS
does, so both phones feel the same.

Android-only points to settle in the foundation:

- **System Back goes from the top down.** One `BackHandler` closes an
  open sheet first, because it sits over everything. Then it is the
  tool's Back (drop the pin, clear the preview, leave the tool). Then it
  leaves the app.
- **Edge gestures.** A stroke that starts at the left or right edge fights
  the system back swipe. Set gesture exclusion rects on the map while a
  tool is drawing.
- **Edge to edge** is forced on current Android. Read window insets from
  the first screen on.
- **Memory.** Drop the detail bitmaps in `onTrimMemory`.
- **Refresh rate.** Port `TrafficRefresh`: cap at 60 in power save mode or
  when the device is hot.

### Tools without one giant switch

On iOS, `Session.swift` is 1,447 lines and holds the state of every tool.
`touch()` alone is 240 lines. That is fine for one author. It is a merge
conflict for six. On Android:

- `Session` keeps only what every tool needs: town, map, status, camera,
  playback, the queue, undo and redo, the active bar, notice and error.
- Each tool is its own class in `game` with its own state. It takes
  `touch(stroke, ended)`, `cancelTouch()` and `back()`.
- Each tool has a small partner in `app` that draws its preview and
  supplies its toolbar and sheets.
- One file, `Tools.kt`, lists the tools. A track adds one line to it.

Roads, buildings, junctions, layouts, buses, the clipboard and the district
planner all implement it, so the interface earns its place.

### Saves

Use the iOS layout: a `towns` folder in the app's files, a `towns.json`
index of slots and one JSON file per revision. Write to a temporary file
and move it over the old one. Keep the `Slot` fields the same so the town
checks port unchanged. Read and write the web JSON wrapper described in
[the save contract](native-handoff.md#the-save-contract).

Import and export go through the system file picker
(`OpenDocument`, `CreateDocument`). Share goes through `FileProvider`.
Bundle `River.json` as an asset.

Keep the login out of Android device backups. Let towns move with a
device-to-device transfer.

### Cloud

Port [Supabase.swift](../ios/Roadwright/Cloud/Supabase.swift) with
`HttpURLConnection` behind the same injected `send` function, so the cloud
checks port with their fake server. No HTTP library is needed.

Sign in with the same PKCE flow as iOS, opened in a Custom Tab. The
redirect `com.playroadwright.dev://auth/callback` is already allowed in
Supabase, and a debug build with that application ID can receive it. Keep
the one-use verifier in saved state, because Android can kill the app while
the browser is open. Store the session in a file encrypted with an Android
Keystore key. Watch the network with `ConnectivityManager` and retry on
launch, on return and on reconnect. No background job is needed for parity.

### Sound and haptics

The baked bank is the same: `bank.json`, the effect recordings, six songs
and the ambience loops. Play effects with `SoundPool` (ten streams, rate
and gain per layer). Play music and ambience from files with `MediaPlayer`.
Check the ambience loops for gaps on a real device.

`audio.mjs` calls `afconvert`, which only a Mac has. Add an `ffmpeg` path
so Linux CI can build the app. Stay silent on emulators and under test, as
iOS does on simulators. Honour `ROADWRIGHT_AUDIO`.

### Build

`scripts/android.sh` mirrors `scripts/ios.sh`:

1. Build the web WASM, which the exporters need.
2. Build the host Rust library and generate Kotlin into
   `target/mobile/kotlin`.
3. Bake building art as one data file of filled shapes, and sound, into
   `target/mobile/android/assets`.
4. Run `:game:test` on the host, then let `roundtrip.mjs` compare the
   Kotlin output with the web game.
5. Build `libroadwright_native.so` with `cargo ndk` for `arm64-v8a` and
   `x86_64`.

`scripts/build-android.sh` runs lint, builds debug and release, then checks
the APK for the Rust library, the JNA library, the starter town, art and
audio. It also checks that the native libraries are aligned to 16 KB pages,
which Google Play requires.

Skip 32-bit ARM. Turn on code shrinking for release in the first PR and
keep rules for JNA and the generated classes. Shrinking breaks JNA
silently, so find out on day one.

`cargo ndk` also copies `libsim_wasm.so`, because the `wasm` crate builds a
shared library too. Package only `libroadwright_native.so`.

Pin the Gradle daemon to JDK 21 in `gradle/gradle-daemon-jvm.properties`.
Android Studio and the command line then use the same JDK, whatever the
default Java on the machine is.

### CI

Add an `android` job on `ubuntu-latest`. Nothing in it needs a Mac, so it
does not queue behind the iOS jobs.

- Add an `android` path filter. Also add `android` to the folders the
  `rust`, `app` and `ios` filters ignore. Today an Android-only change
  would run all three.
- Keep the job name present when it skips, like the other platforms. The
  owner adds it to the required checks.
- Upload the debug APK so a reviewer can install it.
- Run an emulator smoke test by hand and nightly first. Make it required
  only once it is stable.
- Add the Android checks to `scripts/check.sh` when `ANDROID_HOME` is set.

### Pictures for reviews

`AGENTS.md` asks for a visual review of visible changes. Take screenshots
on the JVM with Roborazzi: Robolectric draws with the real Android
graphics code and the host Rust library supplies the town. That gives
before and after pictures with no emulator. Prove this works in the
foundation. If it does not, capture from the emulator. Record gameplay
clips on the emulator.

## The one known bridge problem

UniFFI gives Kotlin a `List<Float>` for every `Vec<f32>`. Each number is a
separate object. Swift gets a flat `[Float]`. The generated Kotlin had 60
such lists, and `Status` carried three of them on every step until they
were packed: about ten numbers for each vehicle, 20 to 80 times a second.

Measure before changing anything. Port the
[benchmark](../ios/README.md#benchmark-a-large-town-on-a-mac) and run
Alderhaven on the host and on a mid-range phone.

If steps or frames miss their budget, pack the big arrays in Rust as bytes
behind a UniFFI custom type. Kotlin then reads a `FloatBuffer` and Swift
keeps `[Float]`. That is a change in `native` and its `uniffi.toml` only.
Start with `positions`, `motion` and `lamps`, then the `TownMap` arrays.
Do this in the foundation, before six tracks write code against the lists.

The three lists of `Status` are packed now. Kotlin reads a `FloatArray`
rather than a `FloatBuffer`; the next section says why.

### What the benchmark found

**Done: `positions`, `motion` and `lamps` are packed.** Rust sends each
as little-endian bytes behind the UniFFI custom type `PackedFloats`, in
`native/src/packed.rs` and `native/uniffi.toml`. The `TownMap` arrays
stay as they are. Tests pin the byte order in Rust and in Kotlin. The
Swift one, in `native/check.swift`, runs only by hand, with
`scripts/native.sh`.

**For the tracks:**

- `Status.positions`, `motion` and `lamps` are `FloatArray` in Kotlin
  (the alias `PackedFloats`) and still `[Float]` in Swift.
- Read them by index or through `VehiclePose`, and never write to them:
  every reader shares the same `Status`. Read the map through `MapPaths`.

One step now costs two copies of the floats in Rust, into bytes and into
the answer, and two in Kotlin: UniFFI copies the bytes out of the answer
into a `ByteArray`, and the lift copies them into a `FloatArray`. That is
8 bytes on the Java heap for each float, 190 KiB for the evening town.
A read-only `FloatBuffer` over the bytes would save the second copy, 95
KiB a step, but then every frame reads through the buffer. On HotSpot,
placing every evening vehicle once took 0.04 to 0.05 ms from a
`FloatBuffer` and under 0.01 ms from a `FloatArray`, and frames come
more often than steps. A buffer also has a position that a relative read
moves, a trap when many readers share one `Status`. Swift copies the
bytes three times, because the generated code reads them into an array
and then into `Data`, but it no longer reads one float at a time.

[The benchmark](../android/README.md#benchmark-a-large-town) measured
this on 20 December 2026. On the owner's Mac, on HotSpot, with a
one-minute load of 11 to 34 from other builds, over three runs, each
step figure is the median over the same 100 steps. The map figures are
the median of 10 reads of the map taken after those steps:

| Alderhaven | Vehicles | Floats | Whole call | Reading the `Status` | Allocated by the reading | Unboxing for `TrafficView` |
| --- | --- | --- | --- | --- | --- | --- |
| From 09:00, one step | 820 | 8,200 | 1.1 to 1.5 ms | 0.04 ms | 161 KiB | 0.01 ms |
| From 22:00, one step | 2,422 | 24,220 | 3.5 to 3.7 ms | 0.06 to 0.11 ms, p95 0.15 | 473 KiB | 0.01 to 0.02 ms |
| The map, once per change | | 112,714 | 6.5 to 7.7 ms | 0.3 to 0.6 ms | 2,237 KiB | |

The packed build ran on the same Mac the same night, three runs before
and three after, with a one-minute load of 7 to 9 before and 16 to 21
after:

| Alderhaven | Whole call | Reading the `Status` | Allocated by the reading | Unboxing for `TrafficView` |
| --- | --- | --- | --- | --- |
| From 09:00, before | 1.1 to 1.2 ms | 0.04 ms | 161 KiB | 0.01 ms |
| From 09:00, packed | 1.2 to 1.3 ms | 0.01 ms | 64 KiB | none |
| From 22:00, before | 3.4 to 3.6 ms | 0.06 to 0.10 ms, p95 0.12 to 0.13 | 473 KiB | 0.01 to 0.02 ms, 95 KiB |
| From 22:00, packed | 3.3 to 3.7 ms | 0.01 to 0.02 ms, p95 0.02 to 0.04 | 190 KiB | none |

The map did not change. Swift got faster too: in `scripts/ios.sh
benchmark` the replay tick, which includes reading the `Status`, fell at
Normal from 2.83 to 0.97 ms at p50 in the morning and from 8.81 to
3.32 ms in the evening, at a load of 7 to 9. At Fastest in the evening,
under a load of 61, it fell from 8.72 to 6.19 ms.

Before packing, on the Mac, the lists were about 3% of a step and 1% of
the 12.5 ms budget at Fastest. Reading the same floats from bytes, as
packed lists would, took 0.009 to 0.019 ms for the evening step at p50,
against 0.07 to 0.13 ms for the reading and the unboxing it replaces,
and allocated 190 KiB instead of 473. No live step missed its budget.
The only misses are the batches with an autosave at Fastest, 12 to
29 ms, which have nothing to do with the lists.

HotSpot hides the cost that matters. The same build ran on the builder
emulator, `Roadwright_Builder_API_36`: Android 16, ART, arm64, on the
same Mac with a load of 12 to 16. In the evening step, reading the
`Status` took 0.18 ms at p50 and 0.54 ms at p95, and unboxing 0.09 ms;
packed lists would take 0.06 ms. Reading the map took 0.9 ms. But at
Fastest in the evening the phase spent 295 ms of its 2.5 s collecting
garbage, 11.7%, in 35 collections. Fast in the evening spent 5.8%,
Normal 3.0%. Two live steps in 196 missed the 12.5 ms budget. The
emulator is faster than a mid-range phone, the phase lasts as long on
any device and the lists allocate the same bytes, so a phone cannot do
better.

The rule that decided it, to judge the packed build by on the same
emulator and on a phone. Pack, or keep packing, if either holds:

- "Step, reading the Status" for the evening town above 1.25 ms at p95,
  a tenth of the budget at Fastest. The emulator showed 0.54 ms.
- In the Fastest evening phase, more than 5% of the phase spent
  collecting garbage, as the phase's own line prints it. The emulator
  showed 11.7%.

On a phone the garbage figure is the time the collector worked, mostly
on another thread, not how long the game paused. HotSpot's figure under
the same label is its pauses, which is something else. The phone also
prints how long collection blocked the game and how many MiB the phase
allocated. The lists' share of that is the phase's ticks times "Step,
reading the Status" in KiB. The rest comes from autosaves, new maps and
drawing.

Leave the `TownMap` arrays alone unless "Map, reading the TownMap" on a
phone takes more than about 50 ms. Rust sends the map only when the town
opens or changes, not with every step.

The packed build ran twice on the same emulator the same night, with a
load of 11 on the Mac, against two runs before:

| Alderhaven on the emulator | Before | Packed |
| --- | --- | --- |
| Fastest from 22:00, garbage | 11.7% and 12.2% of the phase, 34 and 35 collections | 3.9% and 4.0%, 14 collections |
| Fastest from 22:00, allocated | 130 MiB | 60 MiB |
| Fast from 22:00, garbage | 5.8% and 7.0% | 2.0% and 1.9% |
| Normal from 22:00, garbage | 3.0% and 4.7% | 1.4% and 1.1% |
| Evening step, reading the `Status` | 0.18 to 0.20 ms, p95 0.54 to 0.64 | 0.05 to 0.07 ms, p95 0.10 to 0.14 |
| Evening step, allocated by the reading | 473 KiB | 193 KiB |

Neither limit of the rule holds for the packed build, so nothing more
needs packing. One live step in 198 missed the 12.5 ms budget in one
packed run and none in the other. The batches with an autosave at
Fastest still miss it, at 20 to 24 ms.

No real mid-range phone has run the benchmark yet.

#### Wave 3: Alderhaven on a low-end emulator

Track P measured on 20 and 21 December 2026. No real phone was
available, so no phone has run either benchmark: a run on a real
low-end phone is left for track R, through Play internal testing. The
target was `Roadwright_Builder_P_Low_API_36`, an emulator shaped like a
low-end phone (720 × 1280 at 320 dpi, 2 cores, 2 GB, Android 16, the
Mac's graphics card; [how to make it](../android/README.md#a-low-end-emulator)).
An emulator on this Mac is faster than a cheap phone, so each figure is
a floor and the aim was to stay well under each budget there. The
Mac's one-minute load averages, taken before and after each run, are
given as a range.

**Frames** ([the map benchmark](../android/README.md#the-map-on-a-phone),
evening town, 2,200 to 3,200 vehicles). Drawing the vehicles one by one
was most of each zoomed-out frame: a build that skipped them drew the
whole town in 17 to 41 ms instead of 77 to 204 ms, under a load of 40 to
210. #184 draws small vehicles from a sprite atlas in one call. Two runs
of each, alternated, at a load of 5 to 7, p50:

| Trial | Before #184 | After #184 |
| --- | --- | --- |
| Whole town, Normal: frame, render-thread commands | 26.3 ms, 6.4 to 6.6 ms | 19.7 to 19.8 ms, 0.6 ms |
| Whole town, Fastest: frame, commands | 28.5 to 44.6 ms, 8.5 to 8.8 ms | 16.9 to 17.0 ms, 0.7 ms |
| Zoom sweep: frame, commands | 17.0 to 23.3 ms, 3.7 to 4.0 ms | 16.9 to 17.2 ms, 1.6 to 1.7 ms |
| Close view, and pans at 0.3× and 4×: frame | 16.9 to 22.7 ms | 16.9 to 19.6 ms |

The emulator's own graphics take 11 to 18 ms of every frame, so frame
p50 cannot fall much below 17 ms there; the commands are the app's work.
Close up, at 4×, where brake lights show, vehicles are still drawn one
by one. The close view's commands stay under 1 ms. Panning at 4× takes
3.6 to 4.1 ms of commands, before and after, to draw the map itself.

**Zoom.** A pinch to each zoom from 0.03× to 4×, paused and at Normal,
turned sharp in 33 to 192 ms, with at most two coarse frames and no
blank or stale frame, in two hour-long runs under a load of 8 to 46.

**Memory.** Opened at 104 MiB PSS. The native heap was 77 MiB of it,
and the picture of the whole town, 25 MiB, is counted inside that. Zooming in and out three times took
PSS to 141 MiB with 15 MiB of sharper pictures; a trim let go of them and
a collection brought it back to 100 MiB. Over an hour at Normal, under a
load of 8 to 10, the Java memory in use rose and fell between 13 and
58 MiB. Its mean by quarter hour was 27, 37, 36 and 34 MiB: it rose
in the second quarter, for no reason the run shows, then held and fell
a little. The native memory allocated rose
12 MiB from the first minute to the last; its mean by quarter hour was
77.5, 80.8, 83.2 and 84.0 MiB, rising more slowly each quarter. No run
ran out of memory.

**Steps** ([the step benchmark](../android/README.md#on-a-phone)). Two
earlier runs, at a load of 27 to 37, found the live evening step at
Fastest at 5.7 to 9.2 ms at p50 against its 12.5 ms budget, and the miss
in the autosave every 100 steps: a batch with an autosave took 14 to
46 ms, over the budget at Fastest and sometimes at Fast and Normal,
because the worker encoded the town and wrote it,
with an fsync, before the next step. #185 writes it on another thread,
in order with every other file call. Two runs of each, alternated, at a
load of 6 to 8, p50:

| Batch with an autosave (budget) | Before #185 | After #185 |
| --- | --- | --- |
| Fastest from 09:00 (12.5 ms) | 13.0 to 14.0 ms | 5.0 to 6.0 ms |
| Fastest from 22:00 (12.5 ms) | 19.5 to 19.9 ms | 9.4 to 10.3 ms |
| Fast from 22:00 (25 ms) | 20.1 to 21.2 ms | 11.0 to 12.2 ms |
| Normal from 22:00 (50 ms) | 25.1 to 28.8 ms | 10.5 to 11.9 ms |

In those runs the live evening step at Fastest took 5.1 to 5.3 ms at
p50 and 6.6 to 7.1 ms at p95, and no live step at Fastest missed its
budget. Collecting garbage took 3.3 to 3.8% of the Fastest evening
phase.

**What is left.**

- The evening batch with an autosave at Fastest is under its budget,
  but not well under it. About 2 to 4 ms of it is Rust's `game.save()`,
  which must read the town at that tick on the worker. That was timed
  on a copy of the same emulator. A cheaper save
  needs a Rust change, out of this wave.
- The evening step itself, about 5 ms at p50 on the emulator, is the
  simulation's own work in Rust. A profile of the step on the Mac found
  no single hot spot: give-way checks took about a tenth, and lane
  lookups and route choices less. A
  phone several times slower than this Mac would miss Fastest in the
  evening. Making the step cheaper is simulation work for a later wave,
  under the rule that no per-junction data is cached.
- No real low-end phone has run either benchmark (track R).

## Order of work

### Foundation: one builder, in order

Nothing else starts until F4 merges. Two side jobs can run beside F2.

| Step | Work | Done when |
| --- | --- | --- |
| **F1 Project** | Gradle, both modules, `scripts/android.sh`, `scripts/build-android.sh`, generated bindings, `cargo ndk`, shrinking rules, `.gitignore`, `android/README.md`. Move `Check.kt` into the first `game` test | A release APK starts on the emulator and shows a tick count from Rust |
| **F2 Engine core** | `Town`, town file, `TownStore`, `Slot`, `Camera`, `StartMap`, `Playback`, `Worker`, core `Session`. Port `Check`, `TownsCheck`, `PlaybackCheck`, `PlaybackSpeedCheck`, `CameraSaveCheck`. Wire the round trip | The checks pass and the web game opens a town saved by Kotlin |
| **F3 Map** | `MapPaths`, `MapArtwork`, `OverviewView`, `TrafficView`, `VehiclePose`, pan and pinch, the Compose shell with clock, budget, Play and speed, pause and save on stop, insets. Port `MapCheck`, `MapDetailCheck`, `TrafficCheck` | River crossing opens, plays at three speeds and returns after an offline relaunch |
| **F4 One street and the seams** | Draw one street by tap and by drag: target, preview, price, build, Undo. Stroke, hold, magnifier, Back. Then pull out the tool interface, `Tools.kt`, the sheet host and the shared catalogue sheet. Benchmark Alderhaven and settle the float lists. Set up screenshots | The first deliverable in the handoff: open a web export, draw a road, save, relaunch offline, open the result on the web |

Side jobs after F1, each a small PR:

- **Fa Assets.** Android output for `buildings.mjs`. The `ffmpeg` path in
  `audio.mjs`. App icon.
- **Fb CI.** The `android` job and the path filters.

Extract the tool interface from the street tool after it works. Do not
guess it first.

### Wave 1: six tracks in parallel

Each track owns its feature folders in both modules. Each needs only the
foundation.

| Track | Port from iOS | Checks to port | Size |
| --- | --- | --- | --- |
| **A Roads** | `Roads/RoadCatalogue`, `RoadTool`, `RoadPins`, `RoadRemoval`, `Roads/Options`: streets, one-way, both-way highways, curves, levels, snapping, bulldoze | Rest of `Check`, `RoadOptionsCheck`, `RemovalCheck` | L |
| **B Buildings** | `Buildings`: catalogue, place, move, remove, influence rings, decks | Building parts of `Check` | S |
| **C Towns** | `Towns`, `Settings`, `Shared/PlayMenu`: library, new game, scenarios, rename, copy, delete, import, export, sandbox | Rest of `TownsCheck`, local parts of `SandboxCheck` | L |
| **D Inspect and letters** | `Inspection`, `Letters`: cards, routes, Follow, envelopes, hearts | `InspectionCheck`, `LettersCheck` | M |
| **E Progress** | `Progression`, `Accounts`, `Land`: level button, missions, overview, day report, rewards, accounts, forecast, free build, map tiles | `ProgressionCheck`, `DailyCheck`, `AccountsCheck` | L |
| **F Feedback** | `Feedback`: sound bank, effects, music, ambience, haptics, sound settings | `FeedbackCheck` | M |

### Wave 2: eight tracks

G to J need only the foundation and can start early if builders are free.
K, L and M need track A. N needs track C.

| Track | Port from iOS | Checks to port | Needs | Size |
| --- | --- | --- | --- | --- |
| **G Junctions** | `Junctions`: rings, signs, lights, phases, lane links, reset | Junction parts of `Check` | F4 | L |
| **H Layers and statistics** | `Overlays`, `Statistics`: traffic layers, logistics, access, noise, air, happiness, bus demand, charts | `OverlayCheck`, `SurveyCheck` | F4 | L |
| **I Buses** | `Transit`: lines, stops, review, manager, fleet, timetable | `TransitCheck` | F4 | L |
| **J Towns and districts** | `Areas`: planner, brush, box, names, markets, reports | `AreaCheck` | F4 | L |
| **K Road edits** | Upgrade, reshape, add and remove lanes, bus lanes, clear traffic, parallel, grid, edits from an inspected road | `RoadEditCheck`, `AdvancedRoadCheck`, parallel half of `ParallelAndTurnCheck` | A, D | M |
| **L Highways and layouts** | `Roads/Highways`, `Layouts`: exits, entrances, slip roads, roundabouts, interchanges, turn lanes | `HighwayCheck`, `LayoutCheck`, turn half of `ParallelAndTurnCheck` | A | M |
| **M Clipboard** | `Roads/Clipboard` | `ClipboardCheck` | A | S |
| **N Cloud** | `Cloud`: sign-in, session, backup queue, cloud library, restore | `CloudCheck`, `CloudServerCheck`, rest of `SandboxCheck` | C | L |

### Wave 3: make it shippable

| Track | Work |
| --- | --- |
| **O Interop** | Web → iOS → Android → web with a named town, a scenario and a large bus town. A corrupt file and a file from a newer format. Run the replay check on arm64 and x86_64 Android |
| **P Speed** | Alderhaven on a low-end phone: step time, frame time, memory, zoom. Fix what misses |
| **Q Fit** | Tablets, foldables, landscape, split screen, large fonts, TalkBack labels, reduced motion |
| **R Release** | Production application ID, signing, Play internal testing, data safety form, a release job that records the Rust commit and save format |
| **S Docs** | `android/README.md` as the player and developer guide, the phone section of `docs/playing.md`, update the handoff |

O to Q can run together. R needs the owner's Play Console account.

## Rules for every track

- **The spec is the iOS README section** for that feature. Follow it on
  the emulator before calling the track done.
- **Port the checks first.** They are the tests that `AGENTS.md` asks for.
  Keep the same names and cases so a missing one is easy to spot.
- **Name the iOS commit you ported from** in the PR. iOS keeps moving.
  When an iOS PR changes behaviour, say in it whether Android needs the
  same change.
- **Stay in your folders.** Outside them, touch `Tools.kt` and nothing
  else. If a track needs a change to `Session`, the map views or the
  bridge, make it a separate small PR that lands first.
- **Keep text inline in English**, as iOS does. Add string resources when
  translation is planned.
- **No new Rust rules.** A missing bridge call is a small addition to
  `native`, with a Rust test, that both phones can use.
- Use one branch and worktree for each track, named like
  `feat/android-wave1-roads`, with subjects like
  `feat(android): draw streets by tap and drag`.

## Choices to confirm

| Choice | Recommendation | Why |
| --- | --- | --- |
| Oldest Android | 9 (API 28) | Covers nearly every phone in use and avoids old fallbacks for cutouts and haptics |
| Application ID | `com.playroadwright.dev` for debug | Matches iOS and the redirect Supabase already allows. Pick the store ID in track R |
| Google sign-in | Browser flow now | No new Google or Supabase setup. A native account picker can replace it later |
| Shared logic in Rust | Not yet | Kotlin ports, held to the web by `roundtrip.mjs`, are faster and leave iOS alone while it is still changing. Revisit once both phones are stable |
| Emulator test in CI | Not required at first | Host tests cover the logic. Emulators in CI fail for their own reasons |

## Risks

| Risk | Guard |
| --- | --- |
| Boxed float lists cost frames | The `Status` arrays are packed. Pack the `TownMap` arrays only if "Map, reading the TownMap" takes more than 50 ms on a phone |
| Release build breaks JNA | Shrinking on from F1, release APK run on the emulator in F1 |
| Canvas is slow on cheap phones | Static map lives in bitmaps. Batch vehicles if the benchmark says so. Track P |
| Tracks collide in shared files | Tool classes, `Tools.kt`, and the rule to land shared changes first |
| Android drifts from iOS | Ported checks, the shared round trip, the iOS commit in each PR |
| Results differ between chips | Replay check on both Android targets in track O |
| Big bitmaps on small heaps | Same pixel budget as iOS, release on `onTrimMemory` |

## Set up a Mac

Install Android Studio first. It puts the SDK in `~/Library/Android/sdk`.
Add the command-line tools in its SDK Manager, then run

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk
sdkmanager "ndk;30.0.16248370" "platforms;android-36" platform-tools emulator
sdk install java 21.0.13.1.2-amzn
sdk install gradle
```

The last two lines use [SDKMAN](https://sdkman.io). Gradle is only needed
once, to write the wrapper in F1. Then add to the shell profile

```sh
export ANDROID_HOME="$HOME/Library/Android/sdk"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/30.0.16248370"
export PATH="$PATH:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin"
```

These versions were current on 19 December 2026. F1 records the ones the
build needs in `android/README.md`.
