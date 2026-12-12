# Checking the driving rules

Use the [road code](road-code.md) for the original findings, the [source
index](law/README.md) for the legal texts and the current Walloon rules for
the game. The 2028 changes are separate. The game has turn-lane layouts,
two-lane roundabouts, divided highways and all four interchange layouts.

## Phase 1

- **Stop and yield (audit 1.4).** B5 still requires a stop. Once stopped,
  a driver has the same priority as at B1. The ordinary rules settle a
  conflict, including a left turn across oncoming traffic. See the
  [junction tests](../sim/src/world/controls_tests.rs).
- **Freight (1.3).** The game treats trucks as over 7.5 t and cars and
  vans as under 3.5 t. Trucks aim for at most 90 km/h on motorways and
  60 on ordinary country roads. Article 11.3.2° also exempts marked roads
  with at least two lanes each way. On those and divided expressways
  trucks keep their usual 70.2 km/h on a 90 road. The game treats a
  one-way country road with two or more permanent lanes as one side of
  an expressway, even if built separately. Extra turn lanes do not count.
  [Driving tests](../sim/src/world/country_tests.rs) cover cruising,
  slowing in advance and deciding whether to change lane.
- **Property (1.2).** A driveway needs a ground road other than a
  motorway. After an edit or when opening an old town, a building can
  turn to another nearby road. If none fits, the building stays with its
  occupants and has no road access. Through gates are unchanged. See
  [building tests](../sim/src/town/tests/buildings.rs).
- **Motorways (1.8).** The [road tool](../wasm/src/tests/highways.rs)
  allows continuations, splits, merges and crossings on separate levels.
  Older junctions stay in place. The game derives B1 at a ramp joining
  motorway traffic from the live roads. It keeps ordinary lights and
  stop signs off the motorway. The street end of the ramp still takes
  ordinary controls. See [interchange tests](../sim/src/interchange/tests.rs)
  and [Walloon sign placement rules, art. 8.3.4 b](https://www.codedelaroute.be/fr/reglementation/download/1976101105~j6siwtihko?tab=region-wallonne#page=18).

## Traffic sample

Run this on both versions with the same tuning.

```sh
cargo test -p sim --lib traffic_baseline -- --ignored --nocapture
cargo test -p sim --lib long_demo_sample -- --ignored --nocapture
```

The second run lets the demo grow for 16 days. Check the time by which
95% and 99% of trips finish (p95 and p99) alongside the longest trip.
Only completed trips count towards those times. The oldest unfinished
trip is reported separately so a stuck driver still shows up.

To check a saved town for two days, run

```sh
cargo run --release -p sim --example jam -- app/src/towns/playtests/level-100.json 480
```

This includes drivers already on the road when the town was saved.
Trip times start when they set out. Arrivals, emergency ticks and
entries without room count only the 480 seconds after loading.

The baseline runs each town for four days. The hamlet starts with a food
factory, a shop and residents. At each interchange, one vehicle tries to
enter from each arm every four seconds for three minutes. Destinations
rotate. Every fifth wave is heavy freight. Count arrivals at three
minutes, then allow up to ten minutes for the remaining traffic to clear.
A blocked start is skipped.

These are the samples on `55ceb87`, before changing the rules. Trip times
are seconds for completed trips, including those that finish after demand
ends. An emergency tick is a tenth of a second when at least one driver
brakes harder than 6.5 m/s², the threshold in the demo town test.

| Map | Arrived | By 180 s | Mean | Longest | Peak vehicles | Peak braking (m/s²) | Emergency ticks |
|---|---:|---:|---:|---:|---:|---:|---:|
| Hamlet | 95 | — | 15.8 | 29.1 | 7 | 1.99 | 0 |
| Demo | 1493 | — | 98.8 | 555.0 | 270 | 6.00 | 0 |
| Diamond | 148 | 48 | 130.6 | 309.7 | 101 | 6.00 | 0 |
| Cloverleaf | 148 | 100 | 54.9 | 166.3 | 52 | 9.59 | 3 |
| Partial cloverleaf | 148 | 61 | 103.2 | 225.0 | 89 | 8.88 | 3 |
| Trumpet | 115 | 78 | 53.9 | 136.4 | 40 | 18.43 | 34 |

Ten hamlet trips were deliveries. At the end of day four, 4 vehicles in
the hamlet and 218 in the demo town were still driving. All interchanges
cleared and no driver entered a junction without room. The trumpet already
had emergency stops. Investigate these when tuning merges.

A separate crossroads check puts two stopped drivers opposite one another
with one B1 and one B5. It swaps the signs and repeats from every direction.
The left turner entered first in four of eight cases. This measures a
particular priority error, not the frequency of all violations in a town.

## Phase 1 results

The straight driver went first in all eight sign arrangements. The two
towns matched the figures above, including the ten deliveries. The four
interchanges cleared all 559 vehicles that started, with no emergency
ticks or entries without room. The cloverleaf had one fewer arrival at
180 seconds. The other three had the same counts as before.

| Layout | By 180 s | Mean (s) | Longest (s) | Peak vehicles | Peak braking (m/s²) |
|---|---:|---:|---:|---:|---:|
| Diamond | 48 | 130.7 | 309.7 | 101 | 6.00 |
| Cloverleaf | 99 | 55.1 | 166.3 | 52 | 6.00 |
| Partial cloverleaf | 61 | 103.3 | 225.5 | 89 | 3.28 |
| Trumpet | 78 | 54.0 | 136.4 | 40 | 4.45 |

The ramp driver used to disappear from the view of a driver moving
into the right lane until the merge was complete. Now drivers follow
the vehicle joining their lane from the time it passes the yield line.
The [regression test](../sim/src/world/tests/benchmarks.rs) covers this
traffic mix on the four layouts. It does not cover every custom merge.

## Phase 2

### Driveways and gates (audit 1.1)

Residents and deliveries use the side of the road where the building
stands. They wait for a gap in each lane they cross. Drivers waiting to
turn left into a driveway queue in the left lane. A turn starts up to two
lane widths before the door. After a minute waiting, a driver can try to
come back on the other side. The [driveway tests](../sim/src/world/tests/driveways.rs)
cover both directions, queues and short trips. The turn off the road is
still implicit. Cars leave the map at the door.

Save version 11 keeps the driveway on the route so a car can finish
its trip even if the resident leaves town. It also keeps whose turn it is
at a lane drop. For older saves the game uses the destination building
if it still exists. Those saves have no record of the last zipper merge.

A car waits for a gap at the gate and enters at the speed the road and
traffic allow. It leaves at the other gate without slowing to park. The
toll compares the crossing with a drive that allows time for junctions
but none for pulling out or parking. The [gate tests](../sim/src/town/through.rs)
cover a queue, a bend, a lower limit, a stop sign and a saved road edit.

### Following and changing lanes (1.5–1.6)

Two [trucks](../sim/src/world/tests/trucks.rs) leave 50 m outside town
and 15 m on raised roads in town, including their ramps. The game uses
the larger distance on bridges outside town. A car or van in between
breaks the pair. Drivers account for these gaps before entering a lane.

In the 28 m mandatory lane change and 33 m impatient pull-out tests,
the following driver now brakes at most 2 m/s². A voluntary change keeps
the 1 m/s² limit. These are tuning choices. A stationary driver can
still let another vehicle in.

### Junction approaches and results (1.7)

At an unsignalled junction a driver slows for someone with priority
whose exit is blocked. Within 10 m the driver continues if the exit is
still blocked. This distance is a tuning choice. In the [crossroads
test](../sim/src/world/tests/priority.rs) the driver on the left took
priority in 2 of 12 cases, down from 10. The two remaining cases were
when the exit opened at 5 m and 1 m.

An override counts when an approaching driver goes first only because
the driver with priority holds back for someone too close to stop.
The full sample had 4 overrides in 5,815 entries, compared with 2 in
5,773 before phase 2. The focused result did not carry over to the
whole sample. Keep the collision precaution and track this separately.

| Map | Arrived | By 180 s | Mean (s) | Longest (s) | Peak vehicles | Peak braking (m/s²) | Overrides |
|---|---:|---:|---:|---:|---:|---:|---:|
| Hamlet | 95 | — | 16.7 | 36.4 | 6 | 5.88 | 0 |
| Demo | 1438 | — | 99.9 | 546.6 | 267 | 6.00 | 3 |
| Diamond | 148 | 48 | 131.5 | 310.0 | 101 | 6.00 | 1 |
| Cloverleaf | 148 | 99 | 55.1 | 166.3 | 52 | 6.00 | 0 |
| Partial cloverleaf | 148 | 61 | 103.3 | 225.5 | 89 | 3.28 | 0 |
| Trumpet | 115 | 78 | 54.0 | 136.4 | 40 | 4.45 | 0 |

All six runs had zero emergency ticks and no entries without room.
The demo had 55 fewer arrivals in four days and 231 vehicles still on
the road. The hamlet had ten deliveries and four vehicles still driving.
All 559 interchange trips cleared. The town runs include a fix for shop
workers who could choose their own shop for an outing and stay at work.

## Phase 3

### Slip roads and amber lights (1.9–1.10)

A slip road that joins an existing lane gets a visible B1. Away from
motorways, the player can replace it with a stop sign or take it down.
Without a sign, priority to the right applies. A split or a slip road
with its own lane gets no automatic B1. Save version 12 puts signs at
old merges once and remembers removals. The [sign tests](../wasm/src/forks.rs)
check which road the player picks, undo, redo and reloading.

On a road with one lane each way, a U-turn now swings farther into the
junction, even without lights. A driver can wait inside on a shared
green, let oncoming traffic pass, then clear the junction. At the line,
the driver stops on amber if able to brake comfortably. The [signal
tests](../sim/src/world/controls_tests.rs) also cover a blocked exit and
a driver too close to stop.

### Rescue corridor (art. 9.8)

In a queue on a road with several lanes in the same direction, drivers
in the leftmost lane keep left and the others keep right. The game
looks across lanes and along continuous pieces of the same road. It
stops at turns, junctions and changes in lane count.

Drivers in the same lane move fully aside within a bumper gap of 7.5 m
at up to 2 m/s. The movement fades over the next 8 m or by 5 m/s.
Two trucks get 5 m beyond their usual 50 m or 15 m gap where it applies.
For vehicles side by side the effect fades by 3 m/s. A very slow pair
can still look like a queue. Cars pulling out or parking affect their
neighbours gradually. Cars move up to 0.7 m, vans 0.6 m and trucks
0.5 m. These are tuning choices. The [corridor
tests](../sim/src/world/tests/rescue_corridor.rs) cover drawing and
picking vehicles. Routes and lane changes stay the same.

### Traffic sample

Compared with phase 2, the demo completed 36 more trips in four days.
The mean fell by 0.7 s but the longest trip grew by 13.7 s. There were
217 vehicles still driving. Overrides rose from 4 in 5,815 entries to
7 in 5,793 across all six runs. All eight signed crossroads tests gave
the expected driver priority. No run had an emergency tick or an entry
without room. All 559 interchange trips cleared.

| Map | Arrived | By 180 s | Mean (s) | Longest (s) | Peak vehicles | Peak braking (m/s²) | Overrides |
|---|---:|---:|---:|---:|---:|---:|---:|
| Hamlet | 95 | — | 16.7 | 36.4 | 6 | 5.88 | 0 |
| Demo | 1474 | — | 99.2 | 560.3 | 270 | 6.00 | 6 |
| Diamond | 148 | 48 | 131.5 | 310.0 | 101 | 6.00 | 1 |
| Cloverleaf | 148 | 99 | 55.1 | 166.3 | 52 | 6.00 | 0 |
| Partial cloverleaf | 148 | 61 | 103.3 | 225.5 | 89 | 3.28 | 0 |
| Trumpet | 115 | 78 | 54.0 | 136.4 | 40 | 4.45 | 0 |

### Future rules (1.11)

New and reloaded towns use the current rules. Run the separate trial with

```sh
cargo test -p sim --lib future_ -- --include-ignored --nocapture
```

In this trial, drivers aim for at least two seconds behind the vehicle
ahead where the posted limit exceeds 50 km/h. This is a following
target. A driver cutting in can briefly reduce the gap. On motorways
with three or more lanes, trucks avoid the leftmost lane and may use
the third lane of four. With these two changes, 101 vehicles cleared
the cloverleaf in three minutes, up from 99. The other three counts
stayed the same. All 559 trips finished without emergency braking.

The [roundabout tests](../sim/src/world/future_roundabout_tests.rs)
try lane choices on actual routes. Drivers taking the first exit keep
right. Those on an inner lane for a later exit wait until they pass the
first exit before moving right. This check runs only in tests. Before
switching rules, recheck the [effective date and texts](law/README.md),
apply the roundabout checks to live drivers and update article numbers.

## Checking the slowest trips

The baseline for this follow-up is `07a5c0d`. As well as the longest
trip, count completed trips over 300 seconds. A change can shorten the
worst trip and still leave a long queue of drivers waiting to arrive.

| Demo run | Arrived | Mean (s) | p95 (s) | p99 (s) | Longest (s) | Over 300 s | Oldest unfinished (s) |
|---|---:|---:|---:|---:|---:|---:|---:|
| 4 days | 1474 | 99.2 | 269.2 | 411.3 | 560.3 | 54 | 299.5 |
| 16 days | 7006 | 94.5 | 216.1 | 322.3 | 637.1 | 88 | 394.5 |

### Giving way and changing lanes

When the exit of a driver with priority starts clearing, approaching
drivers keep slowing until a car length from the line. They still use
10 m if the queue cannot close up enough to make room. A driver too
close to stop safely can still go first. The [crossroads tests](../sim/src/world/tests/priority.rs)
check the order of entry and how hard each driver had to brake.

Before moving over into a clear lane, drivers check the queue beyond
the turn they would take. The [passing test](../sim/src/world/tests/merging.rs)
moves the queue close to the join, then far enough away to pass safely.

These changes alone brought the four-day maximum down to 503.5 s, but
the 16-day maximum rose to 1164.9 s. A driver missed a turn into a
driveway, tried to turn back and spent another 326 s on one stretch
of the detour. Keep both runs when checking changes to detours.

### Queues, detours and driveways

Drivers choosing a detour account for queues forming on the roads ahead.
A driver who cannot find a gap for a U-turn or a left turn into a drive
tries another way after 30 s. If the exit fills up, the 60 s wait for
room includes time already spent at the line. Time spent at a driveway
does not count at the next junction. These are tuning choices.

A driver checking for room beyond a junction now allows for someone
who may stop to turn across traffic into a drive, even while that person
is still crossing the junction. The [driveway tests](../sim/src/world/tests/driveways.rs)
cover both sides of the road and the point where it is too late to stop.

### Combined results

| Demo run | Arrived | Mean (s) | p95 (s) | p99 (s) | Longest (s) | Over 300 s | Oldest unfinished (s) |
|---|---:|---:|---:|---:|---:|---:|---:|
| 4 days | 1534 | 90.6 | 214.9 | 305.5 | 404.4 | 17 | 242.1 |
| 16 days | 7240 | 91.6 | 204.6 | 288.5 | 611.0 | 58 | 164.6 |

At the two cutoffs, 231 and 228 vehicles were still driving, up from
217 and 224. Over 16 days there were 149 spells longer than a minute
below 0.5 m/s, down from 229. The [demo test](../sim/tests/demo_town.rs)
checks both completed and unfinished trips against a three-day limit.

Across the six standard runs there were 2 priority overrides in 5,899
entries, down from 7 in 5,793. Both were in the demo. In the separate
16-day run there were 13 in 15,404, down from 15 in 14,875. Drivers
still go ahead when it is too late to stop safely. No run recorded an
emergency tick or an entry without room. All 559 interchange trips
finished. The counts at 180 s stayed the same. The longest diamond
trip rose from 310.0 to 330.1 s.

The saved towns are a separate stress test. None recorded an entry
without room in 480 s. Emergency braking still occurs in three towns.

| Level | Arrivals before | Arrivals after | Emergency ticks before | Emergency ticks after |
|---|---:|---:|---:|---:|
| 5 | 287 | 258 | 0 | 0 |
| 10 | 539 | 604 | 2 | 4 |
| 18 | 815 | 892 | 1 | 6 |
| 25 | 1028 | 1159 | 2 | 0 |
| 100 | 4364 | 4724 | 168 | 29 |

In the first 80 s of levels 18, 25 and 100 the largest change in
rescue corridor offset in a single step was 0.137 m. No step exceeded
0.2 m. This measures the offset alone, excluding ordinary lane changes.
