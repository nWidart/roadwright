# Generated towns after the balance trials

These are scripted observations on 0582d6dc. No players took part.
The first two checkpoints cover the [opening and repair](sessions.md)
and [shared junction](network.md). The last comparison asks whether a
repair still helps when an established town upgrades.

## Matched branches

Use the [network layout](network.md) on seed 3733755443. Main is b0f9335c
(v25). The feedback checkpoint is 8e28a61f (v26), before markets. It also
includes land recovery and junction checks, so it cannot isolate the effect
of presentation. The accepted combination writes v30.

For each layout, build once on main and load those same bytes in all three
versions. Also build from scratch on each newer version. After reload, let
one day pass, then try three independent branches for three days each.
The table lists unchanged lights, a 16-second east–west green and a new
road, in that order. Attendance uses completed calendar days. Deliveries
and admissions from outside the market cell use 06:00 boundaries. Peak
waiting is the highest townwide count sampled once a simulation second.

| Layout and source | On time | Expected each run | Loads | Admissions | Peak waiting |
| --- | --- | ---: | --- | --- | --- |
| Compact main | 165 / 167 / 165 | 174 | 54 / 49 / 54 | 74 / 72 / 74 | 4 / 4 / 4 |
| Compact upgraded to v30 | 165 / 166 / 165 | 174 | 46 / 45 / 46 | 78 / 82 / 78 | 4 / 3 / 4 |
| Compact fresh v30 | 165 / 167 / 165 | 174 | 36 / 36 / 36 | 74 / 70 / 74 | 4 / 4 / 4 |
| Regional main | 327 / 339 / 332 | 432 | 73 / 70 / 78 | 54 / 68 / 52 | 22 / 19 / 21 |
| Regional upgraded to v30 | 340 / 335 / 347 | 432 | 58 / 60 / 62 | 74 / 74 / 78 | 17 / 21 / 18 |
| Regional fresh v30 | 257 / 267 / 260 | 345 | 39 / 44 / 43 | 64 / 73 / 65 | 20 / 14 / 17 |

Both feedback sources matched main on the table measures. The compact
link cost $145 without improving attendance. In the upgraded regional
town, longer greens lost five punctual arrivals and the $290 crossing
gained seven. Missed rides were 3 / 4 / 2 against main's 0 / 0 / 1.
The crossing ended with $2,467 against $2,735 unchanged. In a fresh
regional town both repairs helped attendance, with the larger gain from
timing. Recheck the queue and service after an edit. Extending green
can make both worse.

The fresh regional town reached Level 6 with 131 people after nine days,
against Level 7 with 165 on main. It completed 95 deliveries against 135.
Different populations limit that comparison. Even holding the starting
town fixed, all three upgraded branches delivered fewer loads than main.
Do not infer a single cause from the combined rules.

## Decisions from separate trials

These use recorded experiments, including smaller fixtures. Only the
version comparison above runs every branch on both layouts from both
old and fresh saves.

* Keep land recovery and the optional street preview with text fallback.
  The terrain screen flagged 27 of 100 seeds geometrically. The separate
  [land checks](README.md#land-recovery) test placement and both recovery
  paths. A preview was available on 80 of 100 seeds. Neither sample
  establishes a player failure rate.
* Keep matched road reports and separate freight counts. The opening
  crossing led by eight punctual arrivals on Day 14 and trailed by one
  on Day 15. No matched commuter used it. Keep the queue location and
  avoid attributing townwide changes to a road.
* Keep [market guidance](README.md#regional-opportunities-and-job-trial).
  Admissions rose from 77 to 83 and 27 to 29. Defer voluntary job moves.
  One worker switched in a prepared vacancy test, but all 18 morning
  checks found no vacancies.
* Keep traffic exposure and show the freight route. A mixed shortcut
  peaked at 11 weighted passes against eight at the opening farm. The
  [bypass](README.md#freight-past-homes) kept six steel deliveries away
  from homes. Disconnection stopped all nine orders. Keep the requirement
  for actual service to resolve a complaint.
* Keep on-site production and environmental feedback with a supply risk.
  Late or missing orders rose from two to five of nine even with the
  bypass. Seed 2 waited 283.8 seconds for its first delivery. Prefer
  the [70% shop floor](README.md#staffing-and-environmental-fields) to
  60%. Admissions were 512 and 534 against 502 and 513.
* Keep the Level 6 steel buyer hint and existing batches. Moving the
  buyer earlier changed two batches and added five Level 5 jobs. Keep
  existing delivery pay. Two legs already paid $6 against $3 direct.
  Higher food yield overflowed capacity without shortening the 34.6
  seconds without recent food.
* Keep the [bus reference](README.md#comparing-commutes) and separate
  work and shopping outcomes. Direct service scored 1.219 instead of
  2.047 at the same 55.2 seconds. Infrequent service went unused.
  Shopping with transfers took four boardings for one admission. A full
  shop still allowed a return home. In the combined trial service gained
  two admissions but lost five punctual shifts of 174.
* Keep manual signals and existing clearance. Defer both optional modes.
  [Offsets](../../docs/signals.md) raised completions from 38 to 40 at
  196 m and reduced them from 38 to 36 at 294 m. Skipping lost two of
  42 completions at the second start and increased the longest side stop.
* Keep [progression](progression.md) and show repeated misses. The 80/20
  history trial agreed at all 22 passing readings. Both rush trials
  rejected one pass. Live flow recovered without an edit after 94 seconds.
  Two punctual night workers also stalled both trials. Keep existing
  batches pending evidence on repetition. Shadow scores do not simulate
  subsequent awards.
* Keep [grants and pay](incentives.md). The smaller grant removed $172
  without improving attendance. Higher marginal pay helped unchanged
  towns too. Reject both restoration bonuses. Deliberate repeat episodes
  could earn $150 or $200 in the shadow ledger. Keep private learning at
  1.0. Eight distinct drivers used the short street in three days.
  Factors 1.10 and 1.12 remain untested. These repairs were made immediately
  after reload, before the warm day used above.
* At Level 16 the $640 crossing left attendance at 1,309 of 1,419 and
  operating income fell from $2,473 to $2,416. Keep the earlier failed
  layouts at Levels 10, 13 and 14 in the [control record](README.md).
  The original five-day stall remains unreproduced.

## Ten starting tiles

Run `node tools/landscape/developing.mjs > target/developing.jsonl` with
the replay bindings. Each seed from 1 through 10 starts with $3,000 and
nine days of ordinary batches. All four layouts try the same parallel
streets around the starting site and stay on the original tile. Compact
places homes and jobs from the same end. Freight starts shops at the
opposite end from farms. Spread moves offices to that end too. Bus adds
a shift service on Day 5 to the spread layout. The first recurring
junction warning triggers an attempt to add lights at the centre.
The output includes each day's cash, loads, rides, queues and attendance.

| Layout | Final levels in seed order | Total deliveries | First successful signal edits |
| --- | --- | ---: | --- |
| Compact | 1 1 4 1 4 1 4 1 1 1 | 515 | 2 towns on Days 6–7 |
| Freight | 4 4 4 4 4 4 4 4 4 4 | 582 | 9 towns on Days 5–8 |
| Spread | 4 4 4 4 3 4 3 4 4 4 | 484 | 10 towns on Days 5–8 |
| Bus | 4 4 4 4 3 4 3 4 4 4 | 496 | 10 towns on Days 5–9 |

Final populations were 15 at Level 1, 65 at Level 3 and 96 at Level 4.
Seven compact towns filled the opening sites without meeting the
two-block drive goal. Separating shops from homes got all ten past it.
The bus layouts recorded 51 completed rides with the same final levels
as spread. Of 29 towns reaching Level 4, 27 had no legal copper mine
site on the attempted frontage. This script never buys land or moves
buildings. It tests the limits of a rigid design, not whether a seed
can be completed. See the separate land recovery checks for expansion.

## Reproduce the comparison

Use Node 22.12 or later and a checkout containing both historical commits.
From the root, build each archived package with its own sources and lock
file. Use fresh output directories. The current build uses replay counters.
Compare only measures shared with the two stock packages.

```sh
set -eu
sh tools/landscape/build.sh
for rev in b0f9335c 8e28a61f
do
  dir=target/final/$rev
  mkdir -p "$dir"
  git archive "$rev" Cargo.toml Cargo.lock sim wasm native tuning | tar -xf - -C "$dir"
  cargo build --locked --manifest-path "$dir/Cargo.toml" --target-dir target/final/build \
    -p sim-wasm --target wasm32-unknown-unknown --release
  wasm-bindgen --target web --out-dir "$dir/pkg" \
    target/final/build/wasm32-unknown-unknown/release/sim_wasm.wasm
done
node tools/landscape/versions.mjs > target/final/versions.jsonl
npm --prefix app run wasm
node --test --test-concurrency=1 tools/landscape/mature.test.mjs
node app/browser/landscape.mjs
bash scripts/check-cloud.sh
```

Expect 30 JSON lines and a successful exit. Each opening belongs to the
source version. Each branch checks the clock, money, level, population,
deck, roads, buildings, tiles, bus lines and bus history before advancing.
Older histories have zero shopping trips. The v25 reader must reject newer
saves. The script keeps the original bytes intact. Nine separate archived
v26–v29 fixtures also upgraded and reloaded on v30. Their old readers
rejected v30. Keep an untouched backup and a compatible reader for rollback.

All 14 [session cases](sessions.md) passed, including 168 real worker
steps across generated towns and excluded modes. Four mocked cloud cases
passed, including restoring seed zero alongside an intact active hamlet.
The separate mature test reached Level 16 with 549 people on Day 28.
After 2,400 steps, the reloaded planner and follower matched the
uninterrupted town byte for byte, with 444 of 473 shifts on time.
That test runs the planning API in process.

No live cloud account, frame-time
comparison or first-time player study was part of this check. The
four-of-five comprehension goal, unprompted design choices and recognition
of repairs remain open. Use the [playtest script](sessions.md) separately.
