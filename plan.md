# Plan: from sandbox to traffic game

What the game has today:

- Every road has one lane each way. The two road types differ only in speed
  limit (30 and 50).
- The sim can already handle one-way roads (`Segment.backward: Option`), but
  the UI has no tool for them.
- Junctions use give-way rules only: faster road first, then priority to the
  right. There are no traffic lights or signs.
- There is no goal, progression or unlocking. Happiness only drives town
  growth.
- The editor snaps to straight lines and set angles.

Two ideas set the order below:

- **Pressure comes first.** A traffic game is fun when traffic is a problem
  the player can see and then fix. Milestones give the game a loop and make
  each later tool a reward.
- **Multi-lane roads are the foundation.** Lane management, wide roads,
  highways and useful traffic lights all need more than one lane each way.

## 1. Pressure and milestones

- Show a congestion overlay, commute times and a town traffic score.
- Make long commutes cost happiness, which slows growth.
- Unlock tools and roads at population milestones (10, 25, 50, ...). No
  research tree and no second currency for now.
- Unlock one-way roads first. The sim supports them; they need a tool in
  the UI.

## 2. Multi-lane roads

- Give each segment a number of lanes in each direction: roads from 1+1 to
  3+3, and one-way roads with 2 or 3 lanes.
- Make lanes modular. Each lane is its own part of the graph, with
  lane-to-lane connections. A wide road can split into narrower roads lane
  by lane (the 3 lanes of one direction become a 2-lane road and a 1-lane
  road), and narrow roads can join into a wide one. This is how players
  build on-ramps, off-ramps and lane drops.
- Let cars change lanes with MOBIL, which pairs with the IDM car-following
  model the sim already uses. A lane that ends forces its cars to change
  lanes before the end.
- Add an upgrade-in-place tool: drag over a road to change its type.

## 3. Lane management

- Turn arrows for each lane at a junction, set automatically and changeable
  by the player.
- Cars choose their lane before a junction from their route.
- A driver in the wrong lane fails to merge or takes a detour. This fits
  the driver-psychology pillar.

## 4. Junction controls

- Traffic lights. `junction::conflict` already says which movements clash,
  so a phase is a set of movements that do not. Phases are made
  automatically; a simple editor sets their timing.
- Stop and yield signs that override the default priority.
- A roundabout tool that builds a one-way ring whose entries yield to the
  ring. It needs one-way roads and yield signs.

### Junction tool (decided by the user)

- Every junction starts as a default junction: priority rules and the
  default lane links.
- The Junction tool turns a junction into a controlled one and opens a big
  junction panel. It shows every lane-to-lane connection as a coloured
  curve. Drag from one lane to another to add a connection; right-click to
  remove one. This replaces the separate Lanes tool.
- Traffic light phases open in their own larger modal. Each phase is a card
  with a schematic of the junction, lights to toggle, a duration, move
  controls and delete, plus an "Add phase" card.

## 5. Building tools

- Grid tool: drag a rectangle to place a block of streets.
- Parallel road: a new road at a fixed distance from one that exists.
- Guide lines that extend from existing roads, beside the length and angle
  chips the editor already shows.

## Tool bar that scales

- Labels beside every icon in the options strip will not fit once many
  roads, junction tools and buildings unlock.
- Make icons the main buttons, with a fast tooltip or popover that gives
  the name, the key, a short stat line and why an item is locked.
- Use a drawer or flyout when a category has too many items.
- The same goes for the buildings (cottage, home and the rest).
- Research how other games do this before building it.

## 6. Bridges and elevation

- Roads at different heights: grade separation in the editor's crossing
  checks, drawing order, slopes on terrain, and ramps.
- This is the most expensive item and is only essential for highway
  interchanges, so it comes last, as a late milestone reward.

## How the work runs

Steps that touch different parts of the code run at the same time, each in
its own worktree and branch, and merge into `main` when they pass the checks
in the README.

- **Wave 1 (done, `main` at 48cfbad):** step 1 (town, score, milestones,
  one-way tool), step 2 (lanes, lane changes, splits and merges in the sim,
  wide road types) and step 5 (grid, parallel and guide tools).
- **Wave 2 (done, `main` at 034634e):** the tool bar that scales, the
  upgrade-in-place tool with buildings pushed back, step 3 with the gesture
  that draws splits and merges, and step 4 with the junction panel and the
  phases dialog.
- **Fixes after wave 2:** road edits that pull down buildings with no undo,
  automatic light phases that warn about themselves, and undo for junction
  changes.
- **Wave 3 (done):** the fixes after wave 2, and step 6 with two raised
  levels, ramps, and roads that pass over each other.
