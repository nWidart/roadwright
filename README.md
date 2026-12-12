# Roadwright

**Build the roads. Watch the rush hour. Outsmart the traffic.**

[**Play Roadwright in your browser →**](https://nwidart.github.io/roadwright/) *(no install — runs locally in Rust + WebAssembly)*

![A growing city in Roadwright with motorway interchanges, neighbourhoods, and live traffic](docs/screenshots/city.png)

Every car in Roadwright is a real person with a home, a job, a daily schedule, and a memory of the streets. Open a new bypass and drivers slowly discover it and change their habits. Let a junction back up and residents write you letters pointing straight to the bottleneck ruining their morning drive.

Start with a quiet riverside hamlet and grow it into a city of thousands.

## Why play

- **Drivers who remember:** Follow any car to see its home, workplace, and usual route.
- **Road tools built to feel good:** Draw curves, grids, parallel streets, slip lanes, bridges, and one-click roundabouts or motorway interchanges (diamond, cloverleaf, partial cloverleaf, trumpet). Reshape roads and junctions in place with full undo.
- **Real junction control:** Wire lane-to-lane turns, place yield and stop signs, and tune traffic light phases with live queue and green-time readings.
- **A living town:** Balance homes, shops, offices, farms, mines, and factories. Keep freight moving, keep noisy highways away from homes, and spot jams with eight live overlays.

![Lane delay overlay showing a backup on a motorway off-ramp](docs/screenshots/overlay.png)

## Jump in

- **New town:** [Start a fresh map](https://nwidart.github.io/roadwright/) or play the classic [Hamlet](https://nwidart.github.io/roadwright/?map=hamlet). Share any map with `?seed=N`.
- **Scenarios:** Try [**River crossing**](https://nwidart.github.io/roadwright/?scenario=river), [**Freight district**](https://nwidart.github.io/roadwright/?scenario=freight), or [**Morning peak**](https://nwidart.github.io/roadwright/?scenario=peak).
- **Sandbox & saves:** Click **Sandbox** for free roads and every tool unlocked. Your towns autosave in the browser, and **Towns** lets you rename, switch, export, or import saves.

![A 5,600-resident city with a motorway ring road, cloverleaf interchange, and bottleneck indicators](docs/screenshots/interchange.png)

---

## Developing locally

Requires Rust (`wasm32-unknown-unknown`), `wasm-bindgen` (matching `wasm/Cargo.toml`), and Node.js.

```sh
cd app
npm install
npm run dev
```

Open `/admin.html` while `npm run dev` is running to tune `tuning/*.json`.

### Layout

- `sim` — Rust traffic, road, driver, and town simulation.
- `wasm` — WebAssembly bindings and undo history.
- `app` — TypeScript, Vite, and PixiJS frontend.
- `tuning` — JSON files for buildings, levels, and freight.
- `tools/browser-check.mjs` — Headless Chromium checks and screenshots.

### Checks

```sh
scripts/check.sh                              # Rust checks, build, and unit tests
npm --prefix app test                         # App unit tests only
npm --prefix app run smoke                    # Playwright smoke test
node tools/browser-check.mjs target/browser   # Full browser suite (add `shots` or `quick`)
node tools/benchmark.mjs target/benchmark     # Frame-time benchmark on a 5,600-person city
```

After changing Rust panel types, regenerate TypeScript bindings with `cargo test -p sim-wasm write_panel_types -- --ignored`. For headless simulation tools, see `cargo run --release -p sim --example headless`, `levels`, and `jam`.
