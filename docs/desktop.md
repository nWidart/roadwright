# Desktop improvements

Work in order. Keep the existing building panel, deck and town saves.

1. [x] Fix trip reports, mission search, directed access and large-grid cost.
2. [x] Show actual progress and pause during rewards.
3. [x] Guide new players, reduce HUD height and test laptop widths.
4. [x] Give early trips a purpose and a reward. Follow people and measure changes.
5. [x] Show demand, queues, road use, environmental effects and fertile soil.
6. [x] Preview moves and road changes, refuse unsafe edits and support undo.

## Later desktop work

- Save slots, export and import with a validation preview.
- Settings, shortcut remapping and searchable help.
- A visible sandbox start and historical graphs for trips, queues and money.
- Scenarios with rivers, separate freight districts, commuter peaks and regional links.
- More resident stories about shops, noise, freight and alternate routes.

## What the numbers mean

- The access overlay checks the routes needed by each building. A route
  can exist before anyone has taken it. The trip count needs an arrival.
- Road use counts vehicles present. Exits per minute count vehicles that
  leave the end of a lane. A car that pulls in at a house counts only
  while it is on the road. Mean delay uses recent completed lane travel.
- Waiting counts vehicles below 1 m/s with a turn ahead. Each phase counts
  those its movements serve. One vehicle can have green in several phases.
  Green share shows the effect of editing seconds on the cycle. It does
  not predict how much time a driver will save.
- The commute comparison uses repeat trips in this session since the last
  edit. It cannot tell which change caused a difference.

## Editing

Pick **Move** in an existing building panel, then click its new site. The
plot stays put until confirmation. Moving is free, like returning and
replaying the card. The same people keep their homes and jobs. Trips to
the new door have to be measured again. Let incoming traffic finish first.

Pick **Reshape** (K), then click a road to bend it or a junction to move
all its arms. The second click pays the preview price. Escape and right
click cancel. Use undo and redo for the whole change. Reshape works on
ground roads with room around them. Move frontages first. The tool refuses
new crossings, gates, rings, added slip lanes and custom junction controls.

The design follows the in-place changes and guides in
[Cities: Skylines II road tools](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/road-tools)
and the [building panel relocation command](https://www.reddit.com/r/CitiesSkylines2/comments/1m3lw1j/).
The existing Roadwright previews show the price or reason for refusal.

## Repeating the checks

After running `scripts/check.sh`, run these from the project root.

- `node tools/desktop-check.mjs` checks both directions, disconnected
  roads, a street converted to two-way, undo, redo and two early solutions.
- `node tools/desktop-check.mjs --pacing` plays through Level 4 with the
  normal budget and uses an earned tile to reach the eastern mountain.
- `node tools/desktop-check.mjs --editor` checks a home move, a bend and
  moving a T-junction, including refusals and history.
- `node tools/desktop-check.mjs --bench` measures release WASM in Node.
  It includes reading the mission and building reports, without drawing.
- With the preview running as described in the README, use
  `node tools/browser-check.mjs /path/to/empty-folder desktop` for the
  muted desktop cases. Omit the last argument for the whole game check.
