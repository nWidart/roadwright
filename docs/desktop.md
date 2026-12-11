# Desktop improvements

Work in order. Keep the existing building panel, deck and town saves.

1. [x] Fix trip reports, mission search, directed access and large-grid cost.
2. [x] Show actual progress and pause during rewards.
3. [x] Guide new players, reduce HUD height and test laptop widths.
4. [x] Give early trips a purpose and a reward. Follow people and measure changes.
5. [x] Show demand, queues, road use, environmental effects and fertile soil.
6. [ ] Preview moves and road changes, refuse unsafe edits and support undo.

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
