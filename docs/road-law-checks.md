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
```

The hamlet starts with a food factory, a shop and residents. Each town runs
four days. At each interchange, one vehicle tries to enter from each arm
every four seconds for three minutes. Destinations rotate. Every fifth
wave is heavy freight. Count arrivals at three minutes, then allow up to
ten minutes for the remaining traffic to clear. A blocked start is skipped.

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

## Through traffic (audit 1.1)

A car waits for a gap at the gate and enters at the speed the road and
traffic allow. It leaves at the other gate without slowing to park. The
toll compares the crossing with a drive that allows time for junctions
but none for pulling out or parking. The [gate tests](../sim/src/town/through.rs)
cover a queue, a bend, a lower limit, a stop sign and a saved road edit.

## Still to do

- Measure forced merges and approaches before changing the braking model.
  Check truck spacing on bridges and outside town (1.5–1.7).
- Make town slip-road priority visible and fix U-turns on amber (1.9–1.10).
- The rescue corridor applies as soon as traffic queues on a multi-lane
  carriageway (art. 9.8), even before the game adds emergency vehicles.
