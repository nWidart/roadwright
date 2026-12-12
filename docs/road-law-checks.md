# Checking the driving rules

Use the [road code](road-code.md) for the original findings, the [source
index](law/README.md) for the legal texts and the current Walloon rules for
the game. The 2028 changes are separate. The game has turn-lane layouts,
two-lane roundabouts, divided highways and all four interchange layouts.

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

## Still to do

- Gates use the driveway start and stop speeds in `town/through.rs`.
  Treat them as through traffic when updating driveways (audit 1.1).
- Measure forced merges and approaches before changing the braking model.
  Check truck spacing on bridges and outside town (1.5–1.7).
- Make town slip-road priority visible and fix U-turns on amber (1.9–1.10).
- The rescue corridor applies as soon as traffic queues on a multi-lane
  carriageway (art. 9.8), even before the game adds emergency vehicles.
