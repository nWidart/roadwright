# Roadwright

A traffic game for the browser. You lay out the roads of a small town and put
up its workplaces and its places to have fun. Homes go up by themselves where
there are jobs to move here for. Every car is a person with a home, a job and
habits, who picks a route from what they remember of the roads.

The name is a working title.

## Layout

- `sim`: the simulation, in Rust. Roads, cars, drivers and the town.
- `wasm`: the bindings that the browser calls.
- `app`: the game in the browser. TypeScript, Vite and PixiJS.
- `tools/browser-check.mjs`: plays the game in headless Chrome and takes
  screenshots.

## You need

- Rust with the `wasm32-unknown-unknown` target.
- `wasm-bindgen` on the command line, the same version as in
  `wasm/Cargo.toml`.
- Node.js.

## Run it

```sh
cd app
npm install
npm run dev
```

Each time the page loads, the game makes up a new map. The numbers of the
town name the map; open `?seed=N` to play map N again, or `?map=hamlet` for
the first hamlet, the map the browser check plays.

## Check it

```sh
cargo fmt --check
cargo clippy --all-targets
cargo test
cd app && npm run build
```

For the browser check, serve the built game and give the script a folder for
its screenshots. Add `quick` for a short run.

```sh
cd app && npx vite preview --port 4173 --strictPort
node tools/browser-check.mjs /path/to/a/folder
```

To watch a town without the browser:

```sh
cargo run --release -p sim --example headless
```
