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
