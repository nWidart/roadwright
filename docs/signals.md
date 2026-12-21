# Reading a traffic light phase

Open **Junction → Traffic lights** and click a junction. The cards use
the last 120 simulated seconds, or as much as has run so far. The game
takes one sample at the start of each 0.1 s step, even with the dialog
closed. Pausing stops the clock and the samples together.

- **Waiting** counts vehicles below 1 m/s on an incoming lane with a
  turn this phase serves. **Peak** is the most waiting in one sample.
  A vehicle can count in several phases if they share its turn.
- **Green used** counts time when at least one vehicle moving at 1 m/s
  or faster occupies the junction on a turn that has green. Two crossing
  together count once. The percentage divides that time by the green
  observed for this phase. Amber, all red and turns clearing on red do
  not count. An idle green shows zero. Before the first green there is
  no percentage. A phase with no turns holds everyone on red.
- **Planned green** is the green duration divided by the full cycle.
  Each phase also takes 3 s of amber and 2 s of all red. Use the buttons
  to adjust the duration in 2 s steps, between 4 and 60 s.

Changing phases restarts the readings at that junction. Road and lane
edits, other traffic control changes and undo or redo of those edits
can change which turns are served. They clear readings across the map.
Loading a town also starts fresh. No readings are saved.

## Why there is no time saved estimate

In the matched traffic test, four cars drive east through a crossroads
ten seconds apart. Only the east-west green changes, from 15 to 30 s.
With the first car starting when the lights go up, average trip time
rises from 52.4 to 56.0 s. Starting the same stream 30 s later, it falls
from 50.0 to 44.0 s. Changing the cycle changes when cars meet the red.
Green share alone cannot tell a player whether a trip will get shorter.

Run `cargo test signal` for the measurements, matched trips and resets.

## Timing trials

Keep the existing editor and timings. Two experiments are available only
in tests. Run the full replay with
`cargo test -p sim --lib signal_matched_trials -- --ignored --nocapture`.
The short safety and counterexample tests run with `cargo test -p sim signal_trials`.

Each run sends the same traffic for 180 seconds, starting at 0 or 17 seconds
in a 34-second cycle. There are 30 eastbound vehicles including five buses,
17 westbound cars and five cars from each side street. Gates are 168 m from
the junctions. The paired lights are 98, 196 or 294 m apart at 14 m/s.
The alternatives are 12-second greens, an 18-second main green, medium
roundabouts with yield signs, and the two experiments below.

We count completed journeys 210 seconds after the first departure. All
vehicles eventually arrived. Each car stands for one driver. Buses run
without passengers or stops, so these counts measure vehicles. The five
bus times show variation in driving time alone. Passenger journeys and
timetable reliability still need a town trial.

The replay prints mean seconds below 1 m/s after first moving and the peak
number stopped, grouped by origin (eastbound, westbound, then the side
streets from west to east). It also prints the longest total stopped time
for any side-street trip. A green arrival is an eastbound vehicle first
reaching the last 10 m of the link on green. A queue can hold it farther
back. This measure alone cannot predict travel time.

### Offsetting two fixed lights

We aligned the straight movements using travel time at the speed limit.
We tried eastbound offsets with a trim of −2, 0 or +2 seconds, and the
reverse direction without trim. We set the clocks before admitting traffic.
The test refuses custom plans and crossovers.

| Link and start | Plan | Completed out of 57 | Eastbound green arrivals out of 30 | Mean stopped east / west (s) | Mean stopped on side streets (s) | Bus trip range (s) |
| --- | --- | ---: | ---: | --- | --- | --- |
| 196 m, 0 s | Fixed | 38 | 17 | 39.6 / 16.6 | 2.8 / 2.8 | 87.4–147.4 |
| 196 m, 0 s | Offset 14 s | 40 | 18 | 35.9 / 4.8 | 2.8 / 2.8 | 68.6–130.1 |
| 196 m, 17 s | Fixed | 39 | 15 | 34.1 / 11.9 | 3.2 / 4.1 | 70.4–132.9 |
| 196 m, 17 s | Offset 14 s | 43 | 20 | 28.1 / 4.5 | 3.2 / 4.5 | 49.2–115.5 |
| 294 m, 0 s | Fixed | 38 | 17 | 31.8 / 8.5 | 2.8 / 2.8 | 86.9–146.9 |
| 294 m, 0 s | Offset 21 s | 36 | 18 | 38.8 / 13.0 | 2.8 / 3.0 | 76.1–139.3 |

Both trims also lost completions at 294 m with the first start. At 98 m
with the second start, the 7-second offset raised green arrivals from 10
to 24 but dropped completions from 41 to 40. The evidence supports trying
different timings on a particular street. It gives no reliable default
for a one-click change.

### Skipping an empty approach

At an isolated crossing we checked every incoming lane at the start of
each green. If the next approach was empty and the previous one had traffic,
we repeated the previous green once. Each service kept 12 seconds of green,
3 seconds of amber and 2 seconds of all red. Even an empty approach received
its next green within 39 seconds of the end of its previous green.

At the first start, skipping and fixed lights both completed 40 of 52 trips.
At the second, skipping cut completions from 42 to 40. The longest side stop
rose from 8.4 to 14.0 seconds and the first bus took 53.4 instead of 33.4
seconds. A longer main green completed 47 and 49 trips, with a worst side
stop of 21.3 seconds on the second run. The roundabout completed 43 each
time but one side driver spent 179.4 seconds stopped. We kept clearance
unchanged throughout.
