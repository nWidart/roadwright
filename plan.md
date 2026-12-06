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
- Slip roads (done on the `ramps` branch): a one-way road drawn off or onto
  the side of a road, with the traffic, adds a lane beside it sized from the
  speed limit. Roads with more lanes one way are wider on that side. See
  `docs/ramp-research.md` for the research and what comes next: upgrading
  part of a road, snapping to lanes, dragging a junction after it is built,
  and modifier keys for snapping.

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

## Wave 4: fixes to the game's mechanics

A review of the mechanics found a strong core (drivers with memory and
habits) inside a thin frame: building costs nothing, the widest road is
always best, growth stops at a hard wall, the player is not told where the
problem is, and the goals end at 200 people.

What a run of the hamlet shows, with a player who only builds workshops
and no roads:

- The game starts with 12 people, so the first milestone (10) is reached
  before the player does anything.
- With no new work the town stops at 18 people within 2 minutes, and only
  the status chip "needs jobs" says why.
- 25 people come at 7 minutes, 50 at 38, 100 at 75. 200 needs road work.
- Near the slow-drive limit the town flips between growing and not
  growing without gaining anyone. The demo town sat at 317 people for 10
  days.

How other games do it: Transport Fever 2 grows towns by a sum of bonuses
and penalties and shows the sum; Cities: Skylines ties road noise to
traffic and speed; Mini Motorways shows trouble as a ring on the map where
it is; the route view of Cities: Skylines is its best liked traffic tool.
Pop-up advisors annoy players.

### Step 4a: growth that slows instead of stopping

- Remove the `SLOW_COMMUTE` stop in `Town::grow`. Multiply the move-in
  rate by a factor that is 1 up to `BEARABLE_COMMUTE` (1.5) and falls
  smoothly to 0 at `SLOW_COMMUTE` (2.2). Keep the end at 2.2: the measure
  lags by half a day, so a town overshoots the end of the falloff, and
  two tests already rely on 2.2.
- Slow drives also lower mood through `commute_cost`, and mood scales the
  rate. Accept that, since it is personal and shows in the inspector, and
  tune with it in mind.
- Grow where the roads are good. `free_site` picks its seed building at
  random; make it a weighted pick that favours homes whose people have
  good drives to work. Read `person.commute` only where it was measured
  (`mind.took` has the drive from home to work): it starts at 1, so a new
  household looks like a perfect commuter. Empty homes, homes not yet
  measured and other buildings get a middle weight. No weight is 0. The
  global factor sets how fast the town grows; the weights only set where.
- Make the measure honest. Count the wait at the drive, from the first
  try to set off: today a driver who finds no gap is not counted, so a
  jammed side street reads as fast. Count only drives to and from work in
  the town measure.
- The honest measure showed the demo town stuck above 2.2 although most
  drives to work take 1.5 to 1.9 times as long as alone. A few drives
  take 3.5 to 5 times as long: whole shifts pull out at once and some
  wait 7 minutes for a gap. Three fixes (decided by the user):
  - Patience at the drive: the longer a driver waits to pull out, the
    smaller the gap they take, and passing drivers now and then let one
    in.
  - A fairer town measure: average each drive's own ratio, capped (about
    4 times), so a few very slow drives do not outweigh many normal ones.
  - People leave work over a few minutes, not all at the same moment.
- Show one number. The status chip and the traffic score are the same
  value shown twice; keep one and mark where growth stops on it.
- Say how fast the town grows and why, as a short sum like Transport
  Fever 2: open jobs, happiness, drives. `Growth` gets a rate, and the
  status chip reads "Growing slowly: drives take long" before it ever
  reads "Not growing".
- "Needs jobs" says what to do: "Not growing: build a place of work".
- Tests first: growth slows as drives get longer and never stops at one
  number; new homes go up nearer homes with good drives; a driver who
  waits for a gap counts as slow; the demo town does not sit still for
  days.

### Step 4b: show where the time is lost

- Work out, when asked, the time lost at each junction: the delay of the
  lanes into it (`World::delay`) times the cars that use them. Nothing is
  kept per junction.
- A wasm call for the worst few junctions.
- On the map: a ring that fills over the worst junctions, as Mini
  Motorways does. No pop-ups.
- A short list of the worst junctions under the town status. A click
  moves the camera there; this needs a helper to centre the camera on a
  map point, which the app does not have yet.
- Tests first: a junction with a queue ranks above a quiet one; the list
  follows a road edit.

### Step 4c: road noise

- Fast, wide and busy roads make the homes beside them less happy, the
  way a factory does. Noise grows with the speed limit, the lanes and the
  cars that use the road (decided by the user), as in Cities: Skylines.
- A quiet street at 30 makes no noise. A busy boulevard hurts most; an
  empty one hurts less.
- Traffic changes all the time, so do not keep a noise figure that goes
  stale: work it out from a smoothed count of cars on each lane, kept by
  the world as it keeps each lane's delay.
- Refresh it in `look_round`, and call `look_round` from
  `Town::roads_changed` too: today a road that is taken away, or an undo,
  does not refresh the factory noise either.
- The building card says "A busy road is near: noisy". The mood overlay
  already shows it.
- The road tool shows the homes a new fast road would make noisy, as it
  shows the buildings it pushes back.
- Tests first: a home beside a boulevard is less happy than one beside a
  street; removing the road takes the noise away.

### Step 4c′: choices that are always right (on the branch of 4c)

Today "parks everywhere, many workplaces" is the best play, so a playtest
of pacing would measure that. Fix it before the playtest.

- Lower `PARK_FUN` to about 0.6, below `WANTS_OUT` (0.7), so people who
  live by a park still go out now and then.
- A workplace that stays empty for about 3 days closes.
- Do this on the same branch as 4c, after the road noise, or right after
  it. Road noise and the park both change `Town::mood`; tune happiness
  once, against one baseline.
- After 4c, give the Workshop a downside, since today it is always the
  safe pick: a little noise with a shorter reach than a factory's, or
  fewer jobs for the road it takes up.
- Tests first: a home by a park still makes some trips for fun; an empty
  workshop closes and growth falls back to the base rate.

### Step 4d: drivers trying a new road

- Count the drivers who drive a new road for the first time and those who
  then make it their usual way. `Mind::learn` already knows a first
  drive.
- For a while after a build, a label on the new road says "3 drivers
  tried it, 1 now uses it", or "Nobody has tried it yet: drivers don't
  know it".
- Upgrading a road gives it new lane ids, so every driver forgets it and
  takes it to be 1.3 times slower. `upgrade::rebuild` should hand on what
  drivers knew of the old lanes to the new ones.
- Tests first: a driver who knew a road still knows it after an upgrade;
  the counts go up as drivers try a new road.

### Step 4e: goals that last (after a playtest)

- Start the milestones above the hamlet, so the first one is earned.
- Each milestone needs a number of people and a lowest traffic score, so
  the score matters.
- A choice of two rewards at some milestones, as Islanders and Mini
  Motorways do.
- Junction tools become rewards. Lights, signs and roundabouts are open
  from the start today. Unlock yield and stop signs at 25, lights at 50
  and the roundabout at 100, when queues first appear.
- Town goals or challenge maps for when the unlocks run out, such as
  "drives under 1.5 times as long as alone with 300 people".
- Keep a headless pacing example for the hamlet, so each change to the
  milestones is measured.

### Step 4f: people who act

- `hire` picks jobs by straight-line distance. Pick by time on the road.
- `home_with_room` fills the oldest home first. Fill the one nearest work.
- Nobody ever leaves. Someone bored for two days moves out, so bad traffic
  costs more than a stall. Unlocks stay, through `most_people`.
- Someone with a bad drive to work now and then changes job, so a road fix
  shows as people changing their lives.
- Tests first, with one against a spiral: people who leave should calm the
  town (fewer people, fewer cars, faster drives). A headless test shows
  that a jammed town shrinks a little and then settles, and does not keep
  emptying.

### Step 4g: the town next door

Nothing comes from outside the map, so wide and raised roads solve no
problem the player cannot avoid by building less.

- A node at the edge of `maps::hamlet` and of the demo map, joined to a
  neighbouring town.
- Through traffic: drivers with a `Mind` and no home in town, who follow
  the same rules as everyone.
- Commuters who live outside and work in town.
- The traffic grows with the town's people, so the pressure grows too.
- The milestones past 200 people come here, so raised roads have a
  problem to solve.
- Tests first: drivers passing through learn their routes as people in
  town do; a wider road at the edge cuts their drive time.

### Step 4h: keep clear of a junction you cannot leave

Step 4a found that a driver whose drive opens onto a queue that crawls is
never let out, and waits for most of a day. Every rule that lets them out
locked the demo town up within a week. The lock-up is in the junctions:
cars drive into a junction whose way out is full, stop inside it, and the
cars that give way to them stop too.

- A car does not drive into a junction unless there is room for it on
  the lane it leaves by, as drivers are told to keep a box junction
  clear.
- Then let a waiting driver out of a crawling queue: the car behind holds
  back while the car ahead still moves, at any speed, and gives up when it
  stops over the drive.
- Tests first: a junction whose way out is full stays clear and the
  crossing traffic keeps moving; a driver at a door in a queue that
  crawls at about 1 m/s gets out; the demo town runs 16 days with no
  lock-up and no wait to pull out longer than a few minutes.

### Order

1. 4a, 4b and 4d at the same time, each in its own worktree. 4a and 4d
   both touch `town.rs`, so merge one and rebase the other.
2. 4c, then 4c′, on one branch. 4c needs the count of cars on each lane
   that 4b adds.
3. 4h, after 4a.
4. 4f.
5. A playtest, then 4e.
6. 4g.

### Progress

- Change branch `wave-4-mechanics`. 4a, 4b, 4c, 4c′, 4d, 4h and 4h′ (hard stops
  that 4c's extra outings showed) merged; head 5a919f6.
- Known, left for later:
  - A driver does not follow a car still crossing the junction onto
    their way out; one stress seed brakes at 9.7 m/s² from it.
  - The longest wait to pull out is 4 to 13 minutes in the demo town,
    depending on the seed, and crosses the demo test's 900 s limit on
    some seeds.
- 4f merged on change branch `wave-4f-people`. In the 16-day demo town,
  34 people move out and 42 change job; the town falls from 292 to about
  260, the mean drive from about 175 s to about 95 s, and happiness rises
  from 0.38 to 0.53. Drives stay at about 2.3 times an empty road, above
  `SLOW_COMMUTE`, so the demo town does not grow again. The hamlet does
  not change. The "moved out" and "changed job" lines in the town's
  numbers have not been seen in the browser check yet, as a short run
  does not reach them.

## Fixes from a review of the screens

A review of the game's screens found too many numbers always on show, a
crowded phone layout, panels that piled up, labels that ran into each
other, and a tool strip that only explained itself on hover. Change
branch `ui-review`, joined with `wave-4-mechanics` at ddc2f4e on
`step/ui-integrate` and merged into `wave-4-mechanics`: a compact
glance of the town that opens its numbers, numbered rings where drivers
lose time, a paused look, one panel on the right at a time, a caption
that names the draw mode and level, and hints that fade once a tool is
known. The glance shows how long drives take next to empty roads and
warns once growth starts to slow.

Left for later:

- Closing a building card by switching tools plays two sounds at once,
  and so does picking a speed while paused. The sound work owns these.
- The junction panel sits at a fixed height from the top, and a long
  inspector text can run under the tool bar on a phone.

### Later: roads that drivers cannot get onto

A new road reads "Not joined to the town yet" when no road leads from it
to a building. The search follows roads both ways, so a road that can
only be reached the wrong way down a one-way street counts as joined, and
reads "Nobody has tried it yet". That is still true, but it does not say
why. A better check would follow the lanes and turns that drivers use,
both from a door to the road and from the road to a door, and give the
case its own label, such as "Drivers can't get onto it: one-way".

Do it when there is a reason: the playtest before 4e shows players
confused by one-way streets, or 4f needs to know which roads drivers can
reach.

## Made-up maps

Each time the page loads, the game makes up a new map from a seed, as
Islanders makes a new island: the land and the lanes change, and the
hamlet's twelve buildings stay the same, so the start plays the same.

- `dice::Rng` gives numbers from a seed; the town moved to it.
- `terrain::country` makes the land: a river that springs from a mountain
  and runs right across, half the time into a lake, more mountains and
  lakes kept clear of the hamlet, and woods. Same blobs and rivers as the
  built-in map, so nothing new to draw.
- `maps::made_up` lays a hamlet like the built-in one on a bank of the
  river: a bowed main street and two lanes off it, built with the road
  tool's own checks. A map is only kept when every lane is on dry land,
  every building stands and most land round it is dry; otherwise the next
  country is made up. Nearly every seed passes at the first try.
- The town's numbers name the map, with a link to play it again
  (`?seed=N`) and one to a new map. `?map=hamlet` is the built-in map,
  which the browser check plays.

Next:

- More than one town. The town next door of step 4g can be placed by the
  seed, at the edge of the map at first. A map with several real towns
  joined by country roads is a later level, and needs edges to the map.
- Let the hamlet pick its site: today `terrain::country` picks it, and
  `maps` checks the room round it. Move the choice to `maps` once there
  is a second kind of town to place.

## Wave 5: a reason to play on

Two research reports (2026-12-06) looked at how other games keep players
and what would fit this one. The town has pressure now, but no build is a
choice and no reward has value: roads cost nothing, and the widest road
is always best.

What other games show:

- Trafficity gives a batch of buildings at each level. Its players stop
  in the middle, not at the end: about half reach level 10 and 1 in 15
  reaches level 25. They complain of numbers they cannot read and of
  money that is never explained.
- Mini Motorways and Islanders give a choice of two at a threshold.
- Against the Storm: once a town is stable, the game must push the player
  out of it or they get bored.
- Transport Fever 2: money stops mattering late in the game.
- Cities: Skylines: players mod the limit on map tiles away, and the
  upkeep on tiles in the second game was disliked.
- Townscaper: loved as a toy, with a steady complaint that there is
  nothing to aim for.

Decided by the user:

- A road budget paid by the day (step 5b), not a cap on roads.
- No map tiles to unlock. Bare land makes traffic easier, since the
  player can spread out, and it gates space without adding a problem.

The order below is a proposal; the user has not yet agreed to it.

### Step 5a: save and load

Nothing lasts today: only the hints and the mute switch are kept, and
the sim cannot be written out. A reload loses the town. `?seed=N` gives
the same land again, but not the roads or the people.

- Write out and read back the road graph, the junction controls, the
  town and what each driver remembers.
- Save by itself now and then, and when the page closes.
- Tests first: a town that is saved and loaded runs on the same as one
  that was not.

### Step 5b: the day's pay (decided by the user)

A day lasts 240 seconds (`DAY`), so a four-minute loop is there and not
used: build, watch the rush, get paid.

- At midnight a short card shows the share of workers who got to work on
  time, the best and the worst junction, and the metres of road the crew
  earned.
- Roads cost metres. Wide and raised roads cost more. Taking a road away
  gives some back, and undo gives all of it back.
- The pay follows real people who arrive on time. A new road pays only
  once drivers have learnt it, so the time habits take is the time the
  road takes to pay for itself.
- The road tool shows the cost beside the length chip.
- A floor on the pay, so a jammed town can still build its way out.
- A free-build switch for players who only want the sandbox.
- No money, taxes or upkeep. Metres of road are the only thing to spend.
- Tests first: a town where more workers arrive on time earns more; a
  road costs by its length, lanes and level; undo gives the metres back;
  a jammed town still earns the floor.

Step 4e changes with it: a milestone asks for a share of workers on
time, which a player can read, in place of a lowest traffic score.

### Step 5c: letters from residents

- Up to three open letters from named people, written from one person's
  real drive: "Rosa: my drive to the factory takes 3 times as long. 14
  people share my road."
- A click shows that person's home, work and usual way.
- Fixing the drive pays metres and a thank-you.
- A letter never runs out and never costs anything. A letter whose
  writer's home is pulled down goes away and pays nothing.
- Pins on the map, no pop-ups.
- Tests first: a letter comes from a person whose drive is slow; it is
  answered when that drive gets fast enough; pulling the home down does
  not answer it.

### Step 5d: the gate at the edge (changes step 4g)

Step 4g as written is only pressure, which a player would rather avoid.

- People from outside come in through a gate building at the edge of
  the map, placed by the seed.
- Through drivers who cross in good time pay a toll in metres, so the
  player wants them. The toll falls as the crossing gets slower than an
  empty road. When the main road jams they learn the side streets, and
  the noise there makes people move out.
- Match and market days stand on a calendar, three days ahead, with no
  pop-ups. Visitors do not know the town: a new `Mind` takes every lane
  to be 1.3 times slower (`UNFAMILIAR`), so they keep to the road that
  looks fastest and miss the bypass the locals learnt.
- A signpost, placed by the player, teaches strangers a way.
- The day's card grades the day: "84% arrived before kick-off".
- Tests first: a visitor keeps to the main road where a local takes the
  bypass; a signpost sends visitors down its road; a faster crossing
  pays a higher toll.

What the research for this step found:

- No other game makes through traffic a reward that the player seeks:
  it is always a problem to keep out. So the gate starts shut, and the
  player opens it when they want the toll.
- Through traffic on streets of 30 km/h makes no noise in the code
  today: only roads faster than 40 km/h are heard (`QUIET_SPEED`). The
  list above took it that side streets get loud. That needs a rule of
  its own.

The step is built in eight smaller steps, in this order:

- 5d-1, gates on the map: two gates in every town, shut, saved with it.
- 5d-2, through drivers: people who cross from one open gate to the
  other.
- 5d-3, the toll in bands: metres paid at midnight for crossings in
  good time.
- 5d-4, the gate on the page: the gate drawn on the map, with a switch
  to open it.
- Then a playtest.
- 5d-5, match day: visitors who do not know the town.
- 5d-6, the calendar on the page.
- 5d-7, signposts: strangers follow them.
- 5d-8, the signpost tool.

### Later

- A choice of two new places of work, each with its own pattern of
  trips, such as one early shift or an evening crowd.
- A road closed for a day, taken on by choice, that breaks habits:
  drivers who found another way keep it.
- Challenge towns: a broken town, a budget of metres and a goal, with a
  medal. They need step 5a.
- New kinds of trip as the town grows: a school run, lorries, a night
  out. Lorries need a length for each vehicle.

### Progress

- 5a is built. The town is kept in the browser every 30 seconds and when
  the page is hidden or closed, and opens again at the plain address.
  - A kept town is only replaced when the player says so. A town on a
    map from a link, or on the new map after a town did not open, says
    that it is not kept once the player builds in it, with a button to
    keep it instead.
  - A town that crashed the game as it opened is not opened again by
    itself: the game starts a new map and offers "Try again".
  - The lanes and the junctions are not saved: they are built again
    from the roads. The undo history is not saved.
  - Known, left for later: two tabs write over each other; a save
    changed by hand that still passes its checksum is not checked
    further; Safari is not tried.
- 5b is built, on top of 5a. Roads cost metres of road, and midnight
  pays for the workers who got in on time.
  - The pay is saved with the town: the metres, how the last day went,
    how each shift of the day that is running went, and the free-build
    switch. A new town starts with free build off and the starting
    budget.
  - What each change to the roads cost is not saved, as the undo history
    is not: after a load there is nothing to undo.
  - A save from before the pay does not open: the game is not released,
    so old saves are not read.
- 5c is built: the letters in the simulation, and their pins on the page.
  - Someone writes as they get to work from a drive that took 2.5 times
    as long as alone on the roads and lost them 30 s, if their drive to
    work before it was as many times as long too. Nobody writes on the
    first day. Three letters are open at most, one from each writer and
    no two about the same junction, and a new one waits half a day after
    the last was written or answered.
  - Two drives to work running that take no more than twice as long as
    alone answer a letter. It pays 60 m of road at once, nothing with
    free build on, and leaves a thank-you that is shown for a day and
    tells how long the drive took and takes now.
  - A letter goes away, unpaid, when its writer leaves town or leaves
    the job: their home or their place of work comes down, they move
    out, or they take a job with a quicker drive.
  - A letter tells who wrote it, where they work, how slow the drive
    was, where the slow stretch of their usual way is and how many
    others take it. Often that stretch is the lane they pull out into:
    the wait at the drive is the most common hold-up. Just after a
    change to a road of the writer's way, until the next step, a letter
    has no slow stretch: its pin belongs at the home.
  - The letters, the thanks and each person's last drive to work are
    saved with the town.
  - On the page a letter is an envelope on the map with its tip on the
    slow stretch, the same size at every zoom. The pointer or the
    keyboard on it shows its line, and a press with Look picks it: the
    inspector tells the letter and how far it is from an answer, and the
    map shows the writer's home, their work and their usual way as
    dashes. A tool that builds takes no notice of a pin. The glance
    counts the letters, and a press on the count goes to the next in
    turn. An answered letter leaves a heart at the writer's home for its
    day, and a press on the heart holds its line in the note. The
    inspector of a letter closes when the letter is answered or goes. The
    keyboard never stays on a pin or a heart that goes: it moves to the
    count, or to the glance. There is no list of letters with the town's
    numbers: three at most, and the count goes round them.
  - The browser check opens towns that the simulation runs outside the
    browser to a little short of a letter and of a thank-you
    (`tools/letter-towns.mjs`), since no town writes one soon enough.
  - People plan their day round the next shift. After work someone goes
    out only if they have the time for it before that shift starts: the
    drive there, the shortest stay at the place, the drive home and the
    drive to work. For the drives out and home they go by a guess from
    what they remember of the roads, which fades and follows a change
    to the roads, so a jam met once does not keep them in for good.
    Someone bored for most of a day goes out whatever the time, if the
    outing would end it: another day and they would move out. Someone
    who gets home after the time to set off still goes in, late, while
    an hour of the shift is left, but not on the day they took the job.
    Each person keeps the shift they set off for, and is early or late
    for that one, however long the drive takes. It is saved, and the
    saves are at version 4.
  - Before this, nearly 9 in 10 missed shifts came after an evening
    out: in the evening jam the drive out and home took most of a day,
    and people were at work 5 days in 10 in the grown hamlet and 4 in
    the demo town. Now 7 to 8 and 6, with the towns about as large as
    before, and hardly anyone moves out of a hamlet. The demo town left alone
    shrinks and settles as its test asks in 9 of 10 towns that differ
    by one building; it did in 7 of 10 before.
  - A drive to work that set off once its shift had started does not
    count as a quick drive for a letter, and does not change how long
    its driver allows for the way: the rush is over by then.
  - Measured after that on 130 letters, each tried with six changes at
    the jam and with none: with a change, 52 in 100 are answered within
    three days, 80 within five and 89 within eight; left alone, 6, 15
    and 20. A roundabout at the jam is the change that most often earns
    a thank-you, 72 in 100 within eight days. Lights earn one least
    often, 26 in 100.
  - Known, left for later: a thank-you within three days of a change is
    still short of 2 in 3, and a letter left alone is answered within
    eight days 1 time in 5. In the demo town 1 evening out in 4 is
    still taken with no time for it, by people who have been bored for
    most of a day. How long people allow for the drive to work is
    as it was: it is what the drive takes at the rush, and a cap on it
    makes more people late. The check still gets its answer by pulling
    down what was built since the first hamlet: its letter is about the
    wait to pull out of a drive next door to work, and a roundabout
    does not answer that.
  - Known: the hamlet as it starts writes no letters, since every drive
    in it is quick. They begin once the town has grown a rush hour.
    Names repeat in a town of more than 32 people.
- 5d-1 is built, in the simulation only: nothing of it shows on the
  page yet.
  - Every town has two gates. In the hamlet and on a made-up map they
    stand across the main street, 8 m from its west end and 8 m from
    its east end. In the demo town they stand across the ring, half way
    up its west and its east side.
  - A gate is not a building (`town/gate.rs`). No tool pulls it down,
    and a road built over it leaves it where it is.
  - A gate stands across its road, on 8 m across and 4 m along: the
    width of a street with its kerbs. Nothing can be built there while
    the road stands, so a town whose gates are shut plays just as a
    town with no gates. Once the road is gone, nothing is built on the
    gate either: not by hand, not by the town as it grows, and a
    building pushed back by a wider road does not land on it.
  - A gate that stood beside its road, as a building does, was tried
    first. It took ground that homes go up on, so a town that grew near
    it grew another way, and tests of the letters no longer passed,
    with the gate on either side of the road.
  - The town keeps no door for a gate. The door is worked out from the
    roads when asked: the place nearest the gate on the nearest road on
    the ground whose middle is within 10 m. So a gate whose road is
    taken away has no door, and has one again when a road is built in
    reach or the change is undone. A bridge or a ramp over a gate is not
    its road. Where roads meet in the middle of a gate, the door is on a
    two-way road before a one-way road, then on the road most in line
    with the gate.
  - Each gate leads to a town next door with a name. The name follows
    from where the gate stands, so the same map always has the same
    neighbours, and the two gates of a town never lead to one town.
  - A gate is shut or open, and starts shut. Open does nothing yet.
  - The gates are saved with the town, open or shut. The saves are at
    version 5.
  - Known, left for later: a road much wider than a street is wider
    than its gate. A gate with no road joins any road within 10 m, and
    the road tool does not snap to it. A gate has one door, so of a pair
    of one-way roads at a gate, one in and one out, it serves only one.
- 5d-2 is built, in the simulation only (`town/through.rs`).
  - Through drivers live outside the town, half beyond each gate. Each
    comes in through the gate they live beyond in the morning and
    leaves by the other, and comes back in the evening. They set off at
    a time of their own between 6:00 and 9:00, as the town drives to
    work, and between 14:30 and 18:00, as it drives home. Someone still
    on the road at their evening time does not come back that day.
  - Each has a `Mind` of their own and chooses a way by the residents'
    rules, so they learn a way round a jam and keep their habits when a
    road on their way is split or made wider. A `Mind` knows a trip by a
    key of its choosing: a resident by the two buildings, a through
    driver by the gate they come in through. Gates have no handle, and
    giving them one would change the handles of the town.
  - There is 1 through driver for every 8 people in the town, at least
    3 (`through_drivers_for`). The number is fitted when the gates are
    opened and at the start of each day. Fewer go first from those who
    are not on the road.
  - They only cross while both gates are open. A gate that shuts lets
    those in town finish, and nobody new sets off. A gate whose road is
    gone, or with no way to the other gate, sends nobody until it has
    one again; a driver whose car went with its road is out of town, and
    their crossing is not noted.
  - A gate now has a way through to the other (`Gate::way_through`): a
    road in reach of it with a lane that leads to a road at the other
    gate, and the first road there that it leads to. Roads are tried
    nearest first, and the first pair with a way wins: on two-way roads
    that is one search for a way. A gate has no inside or outside of its
    own, so "into town" means "towards the other gate", worked out from
    the roads when asked. On two-way roads the way through is from door
    to door. Of a pair of one-way roads, drivers come in by one and
    leave by the other. It is worked out at most once a step for each
    gate. A crossing then costs that search and the two of choosing a
    way, as a resident's drive does.
  - They are not people of the town: not in the census, the glance,
    growth, the day's pay or the letters, and they have their own dice.
    Their cars are cars: they are heard on a fast road as any car is,
    and make no noise on a slow street, as no car does.
  - Each crossing that ends is noted for the day (`Town::crossings`):
    who, from which gate, how long it took with the wait at the gate,
    and how long it would take alone on the roads. Nothing is paid yet.
  - A new road that only joins the gates is joined to the town while
    both gates are open.
  - They are saved with the town, with their minds and the crossings of
    the day. The saves are at version 6. A save made just after a road
    edit took a through car away loads, as one with a resident's car
    does.
  - Measured with the gates shut and open, day by day, in the hamlet
    that grows round the east end of its main street (6 days) and in the
    demo town (4 days). On time is the share of workers on time at
    midnight; the drives are times as long as alone, sampled each hour.

    | Town | Gates | On time | Residents' drive | Crossings a day | Crossing |
    |---|---|---|---|---|---|
    | Hamlet | shut | 100, 64, 25, 27, 29, 32% | 0.9 to 2.7 | none | none |
    | Hamlet | open | 100, 79, 20, 14, 37, 28% | 1.2 to 2.3 | 4 to 15 of 3 to 7 drivers | 1.0 to 3.6, about 1.7 by day 5 |
    | Demo | shut | 91, 19, 7, 10% | 1.1 to 3.3 | none | none |
    | Demo | open | 80, 19, 9, 15% | 1.3 to 3.1 | 7 to 17 of 30 to 36 drivers | 1.2 to 3.4 |

  - A town with its gates open grows a little differently, as any small
    change does, so day by day the two are not the same town. Open gates
    cost the hamlet a few people at first (57 against 78 by day 3).
  - Known, left for later: a crossing of the demo town takes 117 s
    alone, half a day by the clock, and three times that in its jam, so
    most of its through drivers are on the road at midnight and cross
    once a day at most. Someone who could not come back in the evening
    still comes in from home the next morning.
- 5d-3 is built, in the simulation and the bindings: nothing of it
  shows on the page yet.
  - At midnight each crossing of the day that ended pays a toll in
    metres of road: 2 m if it took up to 1.5 times as long as alone on
    the roads, 1 m up to 2.2 times, nothing slower. The bands are those
    of residents' drives: `BEARABLE_COMMUTE`, a drive that costs no
    happiness, and `SLOW_COMMUTE`, a drive so slow nobody moves in. The
    bands and the metres are in `budget.rs` (`Crossings`,
    `TOLL_IN_GOOD_TIME`, `TOLL_IN_FAIR_TIME`).
  - The toll is paid on top of the pay for the workers, so the floor
    still holds and open gates never pay less than shut ones. Free build
    pays no toll, as it pays nothing else; the crossings are still
    counted.
  - The day's record (`Day`) holds the crossings that ended, how many in
    good and in fair time, and the toll. `earned` is all the day paid,
    the toll with it. A crossing counts on the day it ended, and a
    driver who crossed both ways counts twice.
  - The number of through drivers follows the roads. After a day on
    which at least 8 crossings in 10 were in good time, one more comes;
    after a day with fewer than half, one goes, down to
    `through_drivers_for` the town and no lower. A day with no
    crossings changes nothing. The extra is saved with the town, and
    the saves are at version 7.
  - The page gets it all from `Sim.last_day`, which now gives 8 numbers.
  - Measured over 8 days with the gates open, roads costing metres,
    left alone and with one change made as day 2 begins: in the grown
    hamlet the main street made two lanes each way at 50 km/h, and in
    the demo town the street across it at y = 300, the way most through
    drivers take, the same. Each list is day 1 to day 8. Pay is the
    pay for the workers, without the toll; share is the toll's share of
    all the day paid.

    | Town | Roads | Crossings | In good time | Slow | Toll, m | Pay, m | Share | Drivers |
    |---|---|---|---|---|---|---|---|---|
    | Hamlet | left alone | 6 6 12 13 9 12 10 9 | 100 100 66 61 33 66 30 22% | 0 0 33 15 66 33 40 44% | 12 12 16 19 6 16 9 7 | 87 to 108 | 5 to 17% | 3 4 8 9 9 8 8 7 |
    | Hamlet | main street wider | 6 8 13 18 18 21 22 18 | 100 100 53 77 94 71 50 66% | 0 0 38 0 0 0 18 33% | 12 16 15 32 35 36 29 24 | 87 to 118 | 12 to 26% | 3 4 9 9 9 11 11 11 |
    | Demo | left alone | 13 17 21 6 24 10 22 28 | 92 29 0 16 12 20 27 46% | 0 35 80 83 87 80 68 42% | 25 16 4 2 6 4 13 29 | 100 to 151 | 2 to 18% | 30 36 38 38 36 35 34 34 |
    | Demo | street across wider | 13 27 32 22 19 36 46 41 | 92 18 9 40 63 50 52 80% | 0 22 59 22 15 41 10 2% | 25 26 16 26 28 39 65 73 | 103 to 151 | 13 to 39% | 30 35 36 36 35 34 33 32 |

  - A change on the way through raises the toll within five days in
    both towns: about twice the toll from day 4 in the hamlet, and two
    to five times from day 4 in the demo town. Left alone, the demo
    town's crossings are mostly slower than 2.2 times as long as alone
    from day 3 on, as 5d-2 found, and pay 2 to 13 m a day: the toll is
    there to be won by building, not by waiting.
  - The number of drivers mostly follows the number of people. The
    extra adds one or two in a week, as few days reach 8 in 10.
  - Known, left for later: the extra has no top, so a town whose
    crossings stay quick gains a driver every day, until they jam it.
- 5d-4 is built: the gates on the page (`app/src/gate.ts`,
  `wasm/src/gate.rs`).
  - On the map each gate is two posts across its road with a red and
    white bar between them: down across the road while the gate is shut,
    swung up beside the road while it is open. Past the gate the road
    goes on for 60 m and fades into the grass, so the player sees that it
    leads somewhere: it grows more see-through, so it fades into
    whatever ground it crosses. Out of town is away from the other gate.
  - By each gate stands a road sign on a post, the same size at every
    zoom: the name of the town it leads to with an arrow the way out,
    and under it "shut" on red and white stripes or "open" in yellow.
    The board is grey while shut and green while open. The sign is a
    button over the map, as the pin of a letter is: the keyboard reaches
    it, and the pointer goes through it to the map.
  - A press on the sign or on the gate itself, with Look in hand, or
    Enter on the sign, picks the gate. The inspector names the town it
    leads to, says open or shut, and has a switch, "Gates open". Shut, it
    says in one line what opening does. Open, or once a crossing has
    ended today, it counts today's crossings and how many were in good
    time, "up to 1.5 times as long as on empty roads", with the toll so
    far, and how many through drivers there are. While open the map
    shows the usual way through of the drivers who come in by that gate,
    as dashes, as a letter shows its writer's way to work.
  - The switch opens or shuts both gates together: through drivers need
    both, and two switches would let the player open one gate for
    nothing. It is a plain setting, as free build is, and not a change
    to undo. It is saved with the town. Like building, it is a change
    that makes a town opened from a link the town the browser keeps.
  - The day's card has one more line on a day with crossings: "3 of 3
    crossings in good time: toll 6 m."
  - The simulation gained two small things for the page:
    `Town::crossings_today`, counted as midnight counts them, and
    `Town::usual_way_through`, the way most through drivers from a gate
    keep to. It makes no search for a way, only checks that each lane
    still leads to the next, and the page asks again only when the roads
    or today's crossings change.
  - The canvas no longer takes the cursor Pixi writes on it, which won
    over the page's own: the hand over a pin or a sign shows now.
  - Taken from other games: Cities: Skylines draws its outside
    connections as a road that runs on off the edge of the map with an
    arrow, so the road past the gate goes on and fades; real toll booths
    and level crossings use a striped boom that is down or up, which
    reads at a glance without words; and direction signs name the next
    town with an arrow, which is what the sign by the gate is.
  - The browser check has a part of its own (`tools/gate-check.mjs`,
    `gate` after the folder).
  - Known, left for later: a road built on past a gate is drawn over the
    faded road, which stays under it. Each gate has its own sign and its
    own usual way, but one switch.

### Turned down

- Map tiles to unlock (decided by the user).
- Money with taxes and upkeep.
- A game that can be lost. People who move out already punish bad
  traffic.
- Starting again from nothing, as roguelites do. The hamlet is the
  weakest part of the game, and interchanges only matter late.
- Roadworks that take time to build. They tax the road tool.
- Achievements and daily quests. They sit outside the sim.
