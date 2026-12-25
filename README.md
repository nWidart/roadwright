# Roadwright

**Build a town where every driver remembers the last rush hour.**

Draw the first street in a riverside hamlet and grow it into a city of thousands. Design motorway interchanges, run bus lines and find out why everyone takes the same left turn at eight in the morning.

[**Play Roadwright in your browser →**](https://play.playroadwright.com/) · No download or account needed

[![A 3D view of traffic passing homes, shops and factories in Roadwright](docs/screenshots/city.png)](https://play.playroadwright.com/)

## About the game

You’ve just opened a bypass. It’s a beautiful stretch of road. It’s also empty.

In Roadwright, drivers pick routes from the streets they know. Give them a few commutes to discover the shortcut. Then follow a car all the way from home to work and see where the queue has moved.

When a resident writes to you about a miserable commute, their letter takes you straight to the trouble spot. Sometimes the fix is a second bridge. Sometimes it’s five more seconds of green.

### From a single turn to a cloverleaf

Trace a curve along the river, drop in a roundabout or thread slip roads between motorway decks. Zoom in to decide which lanes can turn, watch the queues at each light and adjust the timing as traffic rolls through.

![A 3D view of a cloverleaf interchange beside the river](docs/screenshots/interchange.png)

### Run the morning service

See where people live and work, put stops along their route and run extra buses at shift change. Give buses a lane of their own to skip the queue, or link two routes at a shared stop so workers can change buses. Watch the queue at the shelter as the first bus pulls in.

![A bus on a curved street lined with shops, offices and houses in 3D](docs/screenshots/bus.png)

### Keep the shops stocked

Follow a load of grain from a farm to a food factory, then watch the delivery van head into town. The quickest route cuts right past a row of homes. Can you keep the shelves full and the heavy traffic out of residential streets?

## Choose your first town

Start small in [**Hamlet**](https://play.playroadwright.com/?map=hamlet), roll a fresh map or open **Sandbox** for free roads and every tool unlocked. For a quicker challenge, jump straight into a scenario.

- [**River crossing**](https://play.playroadwright.com/?scenario=river) — Get six residents to work on the opposite bank.
- [**Freight district**](https://play.playroadwright.com/?scenario=freight) — Deliver six loads from the eastern farms to shops in the west.
- [**Morning peak**](https://play.playroadwright.com/?scenario=peak) — Get eight office workers to their desks on time in a single day.

Play on desktop or phone. Regular towns autosave in your browser. Sandbox towns last for the current tab.

Choose **Sign in with Google** on the main menu to back up new towns, copies and imported saves automatically. In **Cloud saves**, use **Upload** on an older local town or **Upload save** for an exported JSON file. Wait for **Local + cloud** before switching devices. **Restore** creates a separate local copy. Choose **Upload** on that copy to start its own backups. **Stop backup** leaves earlier cloud versions available.

[**Play now →**](https://play.playroadwright.com/) · [Player guide](docs/playing.md) · [Controls](docs/playing.md#keyboard-controls) · [Phone & offline play](docs/playing.md#playing-on-a-phone)

---

<details>
<summary>For developers · Local setup, project layout and tests</summary>

## Developing locally

Requires Rust (`wasm32-unknown-unknown`), `wasm-bindgen` (matching `wasm/Cargo.toml`), and [Bun](https://bun.sh) 1.5 or newer.

```sh
cd app
bun install
bun run dev
```

Open `/admin.html` while `bun run dev` is running to tune `tuning/*.json`.

### Layout

- `sim` — Rust traffic, road, driver, and town simulation.
- `wasm` — WebAssembly bindings and undo history.
- `app` — TypeScript, Vite, and PixiJS frontend.
- `tuning` — JSON files for buildings, levels, and freight.
- `app/site` — The public website at [playroadwright.com](https://playroadwright.com/), with a gallery, mobile previews, development updates and policies.
- `app/browser` — Playwright specs and game fixtures.
- `app/test` — Unit tests, including the simulation’s WebAssembly bindings.
- `tools` — Browser check launcher, frame-time benchmark and the [launch film](tools/launch-film/README.md).

### Marketing website

Run `bun run --cwd app wasm` once, then `bun run --cwd app site:dev` to work on the site.
The development server shows the site at its root. Play links open the live game.
To publish patch notes or a platform update, [write a Markdown post](docs/hosting.md#development-posts).

For a release preview, run `bun run --cwd app build`. Use `bun run --cwd app site:preview`
for the public site and `bun run --cwd app preview` for the game. See the
[hosting guide](docs/hosting.md) for the two domains and save recovery. Run
`bun tools/browser-check.mjs target/site site shots` to check the pages and capture screenshots.

### Measured PR reports

Commit first and run from the project root. Choose the report that fits
the change. Each builds the merge base with `origin/main` and HEAD in
temporary folders and leaves the HTML report and raw data under `target`.

```sh
git fetch origin main
bun tools/measured-review.mjs performance
bun tools/measured-review.mjs traffic
bun tools/measured-review.mjs saves
```

- **Performance** runs the Alderhaven benchmark twice per build in muted
  Chromium. Keep the machine idle and plugged in. Allow about ten minutes.
  Frame times include rendering and browser scheduling. Treat small changes
  as noise and repeat surprising results. Set `PORT` if 4173 is busy.
- **Traffic** plays the same Cloverbank and Millwater saves for 50 days
  per build. Expand the hourly rows to compare rush hours. Jam streaks
  follow one lane across day boundaries. Daily counts start at the saved
  hour. On-time workers come from the last completed game day.
- **Saves** opens five synthetic base saves in the new build and runs the
  branch's storage, library, mock cloud and replay checks. On a Mac it
  includes the Swift host round trip. A failed check leaves a report and
  gives the command a nonzero exit status. Read the console for details.

Inspect the HTML first. With `github/gh-pr-artifact` installed in GitHub CLI,
use the printed folder and the PR number. Only the HTML is uploaded.

```sh
bun tools/measured-review.mjs traffic publish target/traffic-review-XXXXXX 123
```

### Checks

```sh
scripts/check.sh                              # Rust checks, build, replay and unit tests
bun scripts/replay.mjs                        # Compare native and WASM saves after building
bun run --cwd app test                        # Unit and WASM tests after building
(cd app && bun run playwright install --no-shell chromium)  # Once per machine
bun run --cwd app smoke                       # Playwright smoke test
(cd app && bun run playwright test)           # All browser tests
(cd app && bun run playwright test -g "Slip roads") # One test by title
bun tools/browser-check.mjs target/browser    # Default gameplay checks
bun tools/browser-check.mjs target/browser quick shots
bun tools/benchmark.mjs target/benchmark      # Frame-time benchmark on a 5,600-person city
```

Give `test` part of a file name to run that file alone, as in `bun run --cwd app test levels`. Bun stops a test after five seconds unless told not to, so pass `--timeout 0` if you call `bun test` yourself.

After building, run `ROADWRIGHT_SOAK=1 bun run --cwd app test playtests` to check 50 days in Cloverbank and Millwater. The check samples lane delays every simulation second and checks deliveries, on-time workers, bus use and traffic flow.

Playwright starts a preview of the built game if needed. The default gameplay checks cover the town, day card, letters, short roads, brush and interchanges. `quick` covers the town with less simulation time, short roads and the brush. Add `shots` to save screenshots in the output folder.

To run one group, pass `town`, `desktop`, `library`, `settings`, `scenarios`, `sandbox`, `letters`, `card`, `short`, `brush`, `interchanges` or `site` instead of `quick`. The benchmark needs a running preview (`bun run --cwd app preview`). Both commands mute Chromium. Set `PORT` to change the preview port from 4173 or `CHROME` to use a local Chrome executable.

Use `libm` for trigonometry and exponential decay in the simulation. For a direction in radians, use `curve::unit_vector` so every platform rounds the same way. This keeps `glam` free to use the native square root for vector lengths. The replay check compares native and WebAssembly saves after each of 16 demo days and at the start of 32 seeded maps.

After changing Rust panel types, regenerate TypeScript bindings with `cargo test -p sim-wasm write_panel_types -- --ignored`. For headless simulation tools, see `cargo run --release -p sim --example headless`, `levels`, and `jam`.

See [Releases and hosting](docs/hosting.md) for Conventional Commits, publishing a version, native clients and moving towns between devices.

</details>

Build the [offline iOS prototype](ios/README.md) to draw streets with taps and drags and exchange JSON towns with the browser.

See the [native app architecture and handoff](docs/native-handoff.md) for the shared Rust engine, mobile work plan and cross-device save contract.

## Visual reviews on GitHub

For a visible change, pick a Playwright test in `app/browser` and the names
it passes to `shot()`. Commit first. The script builds the common ancestor
with `origin/main` and the committed HEAD in temporary folders. It runs each
revision's own tests in muted Chromium. Use a matching test and the same
town, camera and viewport on both sides. Check the pictures for differences
in timing before drawing conclusions.

```sh
git fetch origin main
scripts/visual-review.sh shots '@short' short-1-link-preview short-2-link-built
scripts/visual-review.sh video '@brush' brush-4-stroke-preview brush-5-stroke-done brush-6-undone
```

Each command prints a fresh folder under `target`. Video needs FFmpeg with
libx264 and a filter matching one single-page test. Aim for 10–30 seconds.
Use a test title to narrow the filter. For a test new to the branch, set
`AFTER_ONLY=1`. Pictures without a matching baseline are marked “After only”.
Set `PORT` to a free port if 4173 is busy.

Inspect the images and clip. Edit `review.md` to describe the change and
any limits of the demonstration. Only share synthetic game data. With
GitHub CLI signed in, install the extension once and use the printed folder
and your PR number below.

```sh
gh extension install github/gh-pr-artifact
scripts/visual-review.sh publish target/review.XXXXXX 123
```

This updates your `visual-review` artifact in the PR's Artifacts tab.
Include all the evidence you want to keep in one report. Capture again
after a new commit. See [GitHub's preview instructions](https://docs.github.com/en/pull-requests/how-tos/review-pull-requests/adding-artifacts-to-a-pull-request)
if the tab is missing.
