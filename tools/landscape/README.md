# Generated town controls

See the [final comparison and trial decisions](decisions.md) for the three builds.

Run from the root with Node 22.12+ and the web build prerequisites. Build
again after changing the simulation or tuning. Output is one JSON object per
command. The tests pin the integrated game. Run the commands separately
on experimental branches and keep differences, including failed builds of a
town, in the review.

```sh
sh tools/landscape/build.sh
node --test --test-concurrency=1 tools/landscape/control.test.mjs
node tools/landscape/replay.mjs control > target/control.json
node tools/landscape/replay.mjs late > target/late.json
node tools/landscape/replay.mjs screen > target/screen.json
```

The replay feature adds counters to the test build only. They reset on
read and load and never enter a save. To cross-check the regular bindings,
run `npm --prefix app run wasm` then prefix a replay command with `STOCK=1`.
That output omits journeys, work arrivals, first work time, shoppers and job
changes. Missing fields mean unobserved, never zero.

## Reading the results

Both towns start with normal money and finite batches. The builder lays
ordinary streets, buys tiles and places each new batch at 06:00. Edits take
zero simulation time. Each opening row counts roads, buildings, tiles and
refused site probes separately from watchSeconds. These are scripted actions.
They cannot tell us how long a player thought. A rejected edit ends its
branch with a reason. A timeout keeps the history.

Each run reloads the same synthetic snapshot at start.clock, edits once,
then waits through equal 06:00 to 06:00 windows. No demand is forced after
the split. Compare people, assignments and workers in each row. Workers
and onTime come from the completed calendar day (payDay), as do grants
and operating cash from the ledger. Other counts cover the observation
window. Journeys count resident arrivals by all modes, including returns.
Work arrivals are a subset. Shoppers got in. Deliveries reached a destination.
Rides are completed bus journeys, boardings count legs, and missed counts
missed rides. Do not add these to journeys.

FirstRoad and firstWork use seconds since town creation. LastActive is
the first one-second sample with the entire batch placed and active in
that window. Promotion uses the exact simulation step and the rounded
game clock. Run promotion seconds start at intervention. Daily times
start at from. Peak lane delay includes memory. Its location is the lane
end. PeakWaiting counts slow vehicles with a turn ahead across town.
Recurring records the first advised junction seen in two consecutive
windows, including the lane evidence. A continuous queue can qualify.

Import `control(sample)` or `lateTown(40, sample)` from replay.mjs to stream
the comparisons. The callback receives the plan name, zero-based window,
[flow %, maximum lane delay in seconds, satisfaction %, level, waiting vehicles],
elapsed seconds in that window and lane end. Use `compare(save, plans, windows,
sample)` for new pairs. Supply synthetic Sim.save() bytes and a map of names
to synchronous edit functions that throw on refusal. Wait is automatic.
Use `observe(sim, queues, sample)` for one day without edits, passing the
same Map between days. Its callback receives the last three arguments above.

## Integrated controls

The staffed town on seed 3733755443 enters Day 13 at Level 7 with 209
people and $4,415. Waiting and buying the crossing both promote at 09:10.
Attendance is 154 then 153 of 183 in both branches. The last peak lane
delay is 79.6 seconds without the crossing and 114.5 with it. Seed 2
reaches the split on Day 28 with all 12 new buildings active. Both branches
promote on the next step. The third payroll is 436 of 473 without the
crossing and 440 with it. The stock and replay builds agreed on both
starting states and all seven promotion times.

## Historical control before staffing (8e28a61f)

Seed 3733755443 reaches Day 13 at Level 8 with 244 people and $4,643.
All 3,600 one-second readings of the original four fields matched the
review. Waiting and spending $290 both promoted at 14:50. Waiting missed
72% flow on 85 of 88 preceding samples. The crossing improved Day 14
attendance from 181 to 189 of 212, then recorded 181 against 182 for waiting on Day 15.

The screen uses only mountain bounds on seeds 1 through 100. Five seeds
flag the fixed west, south, southwest purchases. Twenty-seven flag at
least three distant neighbours around a distant start. These are geometric
exclusions. The screen does no placement, travel or progression testing.

Seed 2 is an independent reconstruction. The review supplied no edit
sequence for the late town. Earlier attempts stalled at levels 10, 13
and 14. Spreading later batches across three eastern streets reached
Level 16 on ordinary roads. On Day 29 at 06:00, 549 people had 473 jobs
and 10 of 12 new buildings were active. The $640 road at x = 400 and
waiting both reached Level 17 after 25.7 seconds (08:30). The latest
payroll 3.13 days in was 439/473 with the road and 431/473 without.
The reported 413 versus 393 and five-day stall remain unverified. The
layout, demand history and exact intervention time could differ.

## Land recovery

After building the replay bindings, run
`node --test --test-concurrency=1 tools/landscape/land.test.mjs`.
The four seed 2 runs use normal money and earned building batches. They
buy west, south and southwest, then exchange the empty southwest tile or
take an advance with buildings on every purchased tile. Both paths run
with and without a save and reload. The clock reports the first morning
check after promotion.

Run `cargo test -p sim town::land --lib` for the separate terrain checks.
The 27 seeds from the geometric screen use Level 4 fixtures to check real
road and mine placement. They do not measure how often players get stuck.
A survey samples existing streets and possible new street sites. It checks
the actual footprint and street rules. A verified site may still need a
road back to town. An empty survey can miss a tight site.

## Road report

In the replay build, the five branches also receive the same last completed
commutes and previous day's queue from the source town. Waiting starts an
observation without an edit. A normal save or reload carries no report.
The report compares the last trip to work for each resident, home and job
against that same combination after the edit. Both averages use only these
pairs. Missing counts baseline trips without a repeat, including people who
changed jobs. New counts arrivals without a baseline resident. Unmatched
counts returning residents whose home or job changed. Used counts repeat
drivers whose completed trip included the edited road or junction approach.

RoadNotes captures the labels one second before the end of the window.
A freight or bus pass counts once on leaving the first piece of a continuous
traversal. A trip that exits and re-enters can count again.

Queues are sampled once a simulation second. The report keeps the largest
queue of at least two slow vehicles on a turn seen in two or more samples
of the calendar day. A continuous queue qualifies. A turn that has gone
keeps its former location. Each row at 06:00 includes the previous calendar
day's peak and loads, while repeat trips can include arrivals since midnight.

## Regional opportunities and job trial

After building the regular web bindings, run `node tools/landscape/regions.mjs`.
The two generated towns use normal budgets and batches. At Level 3, reload
the same save twice and paint just the supplied shop's cell. All homes stay
outside. Compare ordinary shopping with a Food market for three 06:00 windows.
Work arrivals count completed trips from home during this session. Visits
count admissions from those homes for any shopping purpose. Neither measure
counts assignments. Missed shifts refer to the last completed calendar day.

Initial results with 58 jobs in each town were as follows.

| Seed | Shop | Incoming assignments each morning | Work arrivals each day | Admitted shoppers by day | Missed shifts by day |
| --- | --- | --- | --- | --- | --- |
| 3733755443 | Ordinary | 3 | 3 | 26, 26, 25 | 0, 2, 2 |
| 3733755443 | Food | 3 | 3 | 25, 30, 28 | 0, 2, 1 |
| 2 | Ordinary | 3 | 3 | 9, 9, 9 | 2, 2, 3 |
| 2 | Food | 3 | 3 | 10, 10, 9 | 2, 2, 2 |

No workplace stood empty and the home and job pairs stayed the same in
these windows. These small samples include ordinary visits. A market does
not guarantee more visitors every day. The separate Rust two-bank test
follows one shopper from work through admission to their return home.

Before changing job matching, nine morning samples on each seed found
zero vacancies at all 18 checks, with 13 to 144 jobs. These snapshots
cannot exclude short openings between checks. Keep regular hiring unchanged.
Run `cargo test -p sim --lib job_trial` for the separate experiment with
a deliberately available job and two missed shifts on generated land.
One worker moved to a shorter round trip and one stayed at the shop.
The trial uses current service estimates and requires a fallback both ways.
It does not predict service at the next shift. It never runs in normal play.

## Freight past homes

Run `cargo test -p sim --lib freight_alternatives -- --nocapture`.
The fixture places buildings and workers directly on seed zero to isolate
the roads. It bypasses deck and placement rules. Three midnight samples
gave the following results. The last column values the roads in each layout.

| Layout | Trucks past home | Ore delivered | Steel delivered | Late or missing orders out of 9 | Noise complaints | On-time shifts | Roads |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Original rules | 8 | 8 | 8 | 2 | 0 | 46/46 | $1,400 |
| Shortcut | 7 | 7 | 6 | 5 | 1 | 47/47 | $1,400 |
| One-way and slow detour | 0 | 6 | 4 | 5 | 0 | 47/47 | $1,880 |
| Fast bypass | 0 | 6 | 6 | 5 | 0 | 47/47 | $1,880 |
| Disconnected | 0 | 0 | 0 | 9 | 0 | 47/47 | $1,400 |

The control counts completed freight trips along the street. The other
rows measure passes at the home. The fixture includes extra roads for
workers to reach the producers. Under the original rules an assigned job
was enough to make goods. Requiring staff on site increased late or missing
steel orders from two to five in nine checks, even with the bypass.
The bypass still kept all six steel deliveries away from the homes.
From the same saved complaint, the bypass delivered six loads and earned
one unpaid thank-you after a day. Cutting the link left the complaint open
after two days. Both runs reloaded every half day.

The shortcut peaked at 11 weighted passes in a minute. Counting trucks
alone missed the mixed traffic. A car counts as one, a van as 1.5, a bus
as two and a heavy truck as four. The opening farm peaked at eight, still
quiet. An empty fast road keeps a smaller background noise cost.

## Comparing commutes

Run `cargo test -p sim --lib compare_service_on_the_same_street -- --nocapture`.
One worker reached work in every case. The bus replaced one estimated car
trip on each of the three services used. The last column times a separate
car on the street. Funding covers the observed trip, while operating cost
covers the whole day.

| Service | Riders | Door to door (s) | Ratio to empty car | Ratio under new rules | Daily cost | Funding | Other car (s) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| None | 0 | 29.0 | 1.075 | 1.075 | $0 | $0 | 28.2 |
| Direct | 1 | 55.2 | 2.047 | 1.219 | $240 | $9 | 28.2 |
| Transfer | 1 | 53.1 | 1.969 | 1.168 | $600 | $9 | 33.6 |
| Infrequent | 0 | 29.0 | 1.075 | 1.075 | $240 | $0 | 31.3 |
| Bus lane | 1 | 57.2 | 2.121 | 1.259 | $240 | $9 | 28.3 |

The reference changes the score. Travel times stayed the same in both runs.
The worker skipped the infrequent service. The lane was slightly slower
than the direct service in this example. One worker cannot establish a
townwide effect. A grant alone cannot answer a letter. The worker must
reach work on time twice in a row within twice the reference time, without
a late start or missed service.

## Shopping by bus

Run `cargo test -p sim --features replay --lib transit::tests::shopping`.
The supplied shop is 340 m away. A direct return trip and a return trip
with transfers each gave two door arrivals, one admission, $6 in fares,
no commuter funding and no work arrivals. The transfer case took four
boardings. When the shop filled before arrival the passenger still got
home, with no admission. An earlier shopper took one of 16 seats on a
full departure, leaving one worker waiting. The queue stays in arrival order.

Before the staffing changes, seed 3733755443 at Level 3 compared the same
06:00 save with and without two buses from (−115, 0) to (80, 0) at a
five-second interval. The Food market covered the shop at (80, 17).
Over three days there were 186 admissions with service, four by bus,
and 187 without. On-time shifts were 168 of 174 with service and 171
without. No one was left behind in this run. Demand changed between
branches, so this sample cannot isolate a cause for the difference.

## Staffing and environmental fields

Build the web bindings and run `node app/browser/landscape.mjs` for session
and driving-worker checks. From the app directory, run
`node browser/environment.mjs` for the live map, then repeat with
`--synthetic` for controlled overlaps. The live check includes a reload
of a developed town, an opening without an air source, a move, cancelling
a preview, selecting a plot filter and returning to the field. The
unfiltered map must keep buildings visible. A road estimate fills as
vehicles pass after reload. Home histories persist through the reload.

The following nine-day checks start from a generated town and use
`layout.mjs` to build each new level at the start of the day. The control
includes shopping by bus but no lines were built. The combined run adds
production shifts, shop staffing and environmental fields.

| Seed | Rules | First delivery (s) | First promotion (s) | Day 9 level | People | Completed deliveries | Admissions |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2 | Control | 120.3 | 156.4 | 6 | 131 | 119 | 513 |
| 2 | Combined | 283.8 | 156.4 | 7 | 165 | 92 | 544 |
| 3733755443 | Control | 30.1 | 242.3 | 7 | 165 | 135 | 528 |
| 3733755443 | Combined | 136.7 | 242.3 | 6 | 131 | 95 | 474 |

Farm staff were first observed at 170 and 75 seconds respectively.
Seed 2 received no delivery in the first 240 seconds. Both openings
still reached Level 2 at the same time as their controls. Later growth
diverged, so the raw totals cover different numbers of people and shops.

The shop-only trial with a 60% minimum capacity gave 502 and 513 admissions.
Keeping at least 70% gave 512 and 534 with the same daily levels as the
original controls. Full staffing restores the catalogue limit. Workers
waiting for their shift do not raise capacity. A shift ending never sends
existing customers away. Repeating the three-day market comparison with
all changes gave 174 admissions including three by bus, against 172 without
service. On-time shifts were 167 of 174 with service and 172 without.
No one was left behind in either of the two bus trials.
