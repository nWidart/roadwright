# Roadwright architecture and native app handoff

Based on [web source at 6521e7d](https://github.com/nWidart/roadwright/tree/6521e7d), 13 December 2026.
This document records the v0.3.0 baseline and the plan made at that point.
The [iOS prototype](../ios/README.md) now implements the first offline editor
and JSON transfer. The [Android app](../android/README.md) only shows the
bridge running so far. See [the Android plan](android-plan.md) for the
order of work.

**Build two native clients around the existing Rust simulation.** Players should
be able to build a town offline, sign in later and move it between web, iPhone
and Android. Keep the game loop on the device. Share the rules, save format,
accounts and backup service. Use native screens, input and rendering on mobile.
Capacitor and a WebView wrapper are out of scope.

**First deliverable**

Open a real web export on a phone, draw one road, save,
relaunch offline, then open the result in the web game. Prove that round trip
before building the full tool palette or connecting production accounts.

## What runs where

```text
Browser                             iOS and Android (planned)
TypeScript + PixiJS                  Swift + Kotlin, native map views
IndexedDB                            App-private saves and upload queue
       |                                      |
   wasm-bindgen                         UniFFI bindings
       |                                      |
       +----------- Rust sim on device -------+

Each client independently calls the same Supabase project over HTTPS
    Auth         sign-in, session and user ID
    Storage      private JSON backups in towns
    Postgres     storage policies and town_backups() history
```

Cloudflare Pages serves the static web build. It never advances a simulation.
Mobile builds bundle their own engine and assets. There is no game server,
Docker service or separate mobile database to deploy for this design.

| Area | Existing implementation | Mobile work |
| --- | --- | --- |
| Rules and simulation | [sim](../sim/src/lib.rs) owns roads, drivers, junctions, town growth, budgets and persistence. | Link the same crate and [tuning files](../tuning). Keep units in metres and seconds. |
| Web adapter | [wasm](../wasm/src/lib.rs) wraps the simulation and adds editor state, undo, previews and display data. | Move reusable logic into shared Rust modules as features need it. Keep browser types in the web adapter. |
| Native adapter | [roadwright-native](../native/src/lib.rs) exposes a game handle with a mutex around the world and town. | Expand the API in small increments. There is no mobile renderer, road tool or store project yet. |
| Presentation | [Browser app](../app/src) handles input, camera, drawing, menus, audio and browser storage. | Build platform views. Use the [design system](design-system.md) and [player guide](playing.md) as references. |
| Online services | [Auth and backups](../app/src/towns/cloud.ts) use Supabase directly. | Match the protocol below and test it with a separate development project. |

## Starting the native work

The existing bridge can create a generated map from a 32-bit seed, advance
up to a 16-bit step count, report tick, people and vehicle counts, save binary
bytes and restore a game. Restore returns no handle for invalid bytes. See
the actual calls in [Swift](../native/check.swift) and [Kotlin](../android/game/src/test/kotlin/com/playroadwright/game/BridgeTest.kt).
These examples exercise the host library. They do not launch a mobile app.

Run from the repository root on macOS with Xcode and Rust. For Kotlin, see
[the Android guide](../android/README.md).

```sh
cargo test -p roadwright-native
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
scripts/native.sh
```

[The script](../scripts/native.sh) generates bindings under `target/mobile`,
runs the Swift example and builds arm64 iOS device and simulator libraries.
`scripts/android.sh` runs the Kotlin example and builds the Android
libraries. Regenerate bindings and libraries from the same
commit. Package the iOS libraries and generated header/module map for Xcode,
and the Android shared library, generated Kotlin and JNA runtime for Gradle.
Keep generated files out of source control.

On 13 December 2026 the Rust bridge tests, Swift and Kotlin host checks,
arm64 iOS builds and Android Rust check passed on macOS at this baseline.
The Android NDK was unset. Android linking and on-device behaviour remain
unverified.

### Proposed client design

- Use SwiftUI for iOS menus and Jetpack Compose for Android menus. Embed a
  dedicated map surface. Choose a renderer after measuring a representative
  town on both platforms. Start with a top-down map and leave 3D for later.
- Give one simulation worker ownership of each game. Queue input in order,
  advance fixed simulation ticks in batches and pause when backgrounded.
  Keep UI work off the simulation thread. Bound catch-up after a long pause.
- Add a bulk map snapshot for terrain, roads and buildings, then a smaller
  update for moving vehicles. Send stable IDs, coordinates and a revision.
  Avoid per-car calls across UniFFI. Invalidate affected geometry on edits.
- Start with preview, commit, cancel and undo for one road. Reuse snapping,
  cost and legality checks from [the editor](../sim/src/editor.rs) and
  [web road tool](../wasm/src/road_tool.rs). Keep preview and commit on the
  same simulation revision. Test dragging, tap-to-place, pinch and cancellation.
- Use app-private files plus a transactional index such as SQLite for local
  slots and pending uploads. Persist a complete new revision before retiring
  the previous one. Save during play and on backgrounding. Resume pending
  work on launch or reconnect. A network failure must never block local play.

## The save contract

There are three different identifiers. A local slot identifies a town on this
device. A backup ID identifies the history of a linked copy. A revision
identifies one saved state of that copy. The Supabase user ID owns that history.

**The UniFFI bytes are only the inner game.** Exchange the JSON written by
[townFile](../app/src/towns/file.ts), not an IndexedDB record or compressed
local bytes. Use a real export as the first fixture.

| JSON field | Meaning |
| --- | --- |
| `map` | The string `hamlet` or an unsigned 32-bit seed. Load the saved world, even if the generator changes. |
| `camera` | `null` to fit the map, or finite `x`, `y` and positive `zoom`. |
| `people`, `name` | Nonnegative integer population and optional town name, up to 48 UTF-16 code units on web. |
| `game` | Standard Base64 of the raw [Rust save](../sim/src/save.rs). Its first four bytes are the little-endian format number. |
| `designs`, `boarding` | Optional integer arrays for building appearance and bus boarding. Preserve their order and update them with edits. |

At this baseline Rust writes format 24 and reads 8 through 24. Consult
`VERSION` and `OLDEST` for later builds. The app release number is separate.
The bridge still needs APIs for the presentation fields and scenario metadata.
See [web restore](../app/src/towns/session.ts) for how the side data is applied.
A screenshot, account token, undo stack and local slot key do not travel in a save.

Validate imports before touching the active town. The web file picker caps
input at 64 MiB. Check the wrapper, decode and load into a disposable game,
compare population and trial-step that copy as in [the web checker](../app/src/towns/town-check.ts).
Keep the original bytes for the actual restore. On corruption or a newer format,
preserve the file, offer export and explain whether an update is needed.
Store rollout delays make this important even when all clients share one engine.

## How backup and recovery work

1. Save locally first. New towns, copies and imports created while signed in
   get a new backup ID bound to that user. Existing active and named towns
   stay local until the player chooses **Upload**. Sandbox play stays temporary.
2. Persist the intended owner and revision alongside the save. Before retrying,
   compare the signed-in user ID with the owner. Never reassign queued work on
   account change. A successful response for an old revision must not mark a
   newer edit as uploaded or re-enable a stopped backup.
3. Call the authenticated `public.town_backups()` RPC. It returns `path`,
   `saved_at` and `details`, newest first. If the ID and revision already
   exist, reconcile the local receipt. Otherwise upload a fresh JSON object
   into private bucket `towns` at `<user UUID>/<random UUID>.json`.
   Use `application/json`, at most 50 MiB, with metadata `id`, `revision`,
   `title`, `people`, `format` and `build`. Never overwrite another revision.
4. Mark **Local + cloud** only after confirmation. The client keeps the latest
   three versions per backup ID and format. Keep older formats available for
   devices that cannot upgrade yet. See [retention rules](../app/src/towns/cloud-save.ts).
5. **Restore** downloads a revision into a new, unlinked local slot. The player
   chooses **Upload** to start a new history for that copy. Two devices can
   diverge. Show both histories and let the player choose. There is no automatic
   merge or silent replacement. **Stop backup**, sign-out and local deletion
   leave remote objects intact.

For example, upload West from the web, restore it on a phone and rename it West
Mobile. Edit and upload West Mobile. The browser should now show two histories.
Restoring West Mobile must leave the original West playable. If sign-in fails,
use JSON export and import for the same transfer.

## Accounts and operations

- Production uses Supabase project `ienrycujfilsxgwsejfk` and Google Cloud
  project `roadwright`. User records live in Auth. Save files and metadata
  live in Storage. An empty public Table Editor is expected. Review the
  [migration and ownership policies](../supabase/migrations/20261213000100_town_backups.sql)
  and run [access tests](../supabase/tests/access.sql) on a disposable project.
- Use the Supabase user UUID across platforms. Keep only the project URL
  and publishable key in clients. Store mobile sessions in Keychain or
  Keystore-backed storage. Never ship service-role keys, provider secrets
  or deployment credentials. Keep local towns visible after sign-out and
  explain this on shared devices.
- Web uses Google OAuth with PKCE. Google's registered callback is
  `https://ienrycujfilsxgwsejfk.supabase.co/auth/v1/callback`. For mobile,
  use the system browser and PKCE with a verified return link for each app.
  Allowlist those exact destinations in Supabase. Test cold launch, warm
  resume, cancellation, expired sessions and the same user ID on all clients.
  See [Supabase mobile redirects](https://supabase.com/docs/guides/auth/native-mobile-deep-linking)
  and [Google setup](https://supabase.com/docs/guides/auth/social-login/auth-google).
- Before public rollout, confirm domain ownership, HTTPS, Google branding and
  audience, choose bundle and package IDs, and review Apple sign-in, account
  deletion and store privacy disclosures. Apple login is not enabled by this
  plan. Decide how to link identities before offering a second provider.
- The web project uses Cloudflare Pages Direct Upload at
  [play.playroadwright.com](https://play.playroadwright.com/) for the game and
  [playroadwright.com](https://playroadwright.com/) for the website.
  Browser storage is isolated per origin. Keep the last
  [GitHub Pages build](https://nwidart.github.io/roadwright/) available for
  exporting or backing up towns. See [hosting and release steps](hosting.md).
- Work through PRs into protected `main` using Conventional Commits. Only run
  **Release** when requested. It publishes the web build and changelog.
  Native signing, beta distribution and store submission need separate
  release jobs. Record the shared Rust commit and save format in each build.

## Delivery and acceptance

| Milestone | Evidence to hand back |
| --- | --- |
| 1. Engine and local play | Run both host checks, then demonstrate the first deliverable on a physical device. Record the device, build and frame times. |
| 2. Interoperability | Repeat web → iOS → Android → web with a named town, a scenario and a large town with buses. Check camera, designs, boarding, population and the next simulation ticks. Test a corrupt file and an unsupported version. |
| 3. Account and recovery | Use two test accounts. Interrupt uploads, switch accounts, reconnect and restore an earlier version. Verify isolation, retry, retention, sign-out and no loss of local edits. |
| 4. Store readiness | Test background termination, storage exhaustion, update from an older app and independent web/mobile rollout. Complete signing, privacy review and beta testing on both platforms. |

Run `scripts/check.sh` for core, web and replay checks, then
`scripts/check-cloud.sh` for simulated authentication and backups.
[Replay](../scripts/replay.mjs) compares the Rust example with WASM for
16 game days and 32 seeds. It does not exercise a phone, the full JSON
wrapper or real OAuth. Keep those as separate acceptance checks.
