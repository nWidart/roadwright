# Generated web session checks

Run from the root after installing the app dependencies and Playwright Chromium.
Build the stock bindings from the same commit as the web modules.

```sh
npm --prefix app run wasm
node --test --test-concurrency=1 app/test/generated.test.mjs app/test/ahead.test.mjs
PORT=54305 node app/browser/landscape.mjs
```

The last command starts its own loopback Vite server and one muted Chromium
page in fresh storage. It bypasses the renderer and starts the web session
directly. Only local requests are allowed. Keep the exit status with the
session rows. A failed assertion can follow the last row.

The opening uses the [control](README.md) layout for seed 3733755443 and
waits at most 600 ticks for traffic. The library imports this moving town.
A second copy exercises local storage after a restore, without a cloud
account or network transfer. Seed zero stays in its own named slot through
sandbox play and both paid and free all-tools copies. Compare its original
key, map and uncompressed game bytes at the end. The hamlet and each
scenario must keep generated rules off.

Each session runs two six-step batches in a real driving worker. The second
continues without another save. Check the worker's mode at each decision,
apply each reply in order and compare the resulting save with direct steps.
This forces a small worker run regardless of the live vehicle threshold.
The separate ahead tests cover request scheduling.

## Checkpoint record

Repeat on each integrated build. Keep the commit, save version, enabled
rules, seed, layout, rejected edits, timeouts and raw results together.
Never use a personal town. Keep old synthetic files unchanged when checking
a new reader. Check older readers on disposable copies only.

1. After the opening changes, compare a first journey and repair with main.
   Record the first arrival and the next action. Check the original problem
   and its location again after the edit.
2. After the signal changes, share one junction between freight, a market
   and a shift bus. Split one save into waiting, retiming and bypass runs.
   Repeat with a compact town without buses. Compare two peaks and a third
   day, including attendance denominators, deliveries, rides, letters and pay.
3. After the balance trials, repeat each candidate alone and the accepted
   combination against main and feedback alone. Keep failed layouts and
   weaker outcomes. Record the decision for each candidate.

Separately exercise full rendering, keyboard focus, touch, reduced motion,
cloud restore and migration. Automated runs provide no first-time player
observations. Ask unfamiliar players to improve a journey of their choice.
Record who benefited, what worsened and what they would try next, without
suggesting a repair. Report the actual participant count.

## Opening and repair checkpoint

On integrated A (`2a64d0c6`), the muted Chromium checks in
`journey.spec.mjs` and `road-report.spec.mjs` passed all ten cases.
The session harness passed 14 cases with save version 26. These were
scripted observations. No first-time players participated.

On seed 3733755443 both the text prompt alone and the optional $350
preview led to placing a street, then a home prompt. Previewing spent
nothing. The council opening left the reason for waiting unclear.
The new card showed Yara's 08:00 shift, Follow worker and Run fast.
On desktop it marked the two-block arrival and still showed “Waiting
for a shift” without naming the remaining building. At 390 px the
aiming cursor said “No connection” over the suggested street. On seed 2
the preview failed safely. The explanation went only to the screen reader.
The visible button stayed unchanged. Keep the text route available.

At 1280 × 717 the Level 8 goals pushed the daily queue below the visible
part of the left column. Scrolling revealed the queue. After midnight
we drew the $290 crossing, continued past Level 9 and read the next card.
It showed 169 repeat commutes, 11 faster, averaging 33.5 s before and
32.6 s after. The road label showed two freight passes. Enter opened the
focused report. It showed 12 slower, 10 missing and zero of those 169
commuters on the crossing. The townwide average alone cannot explain
who used the new road. The pre-edit reference also picked a new 00:06
queue of three instead of the previous day's displayed peak of seven.
Keep the displayed problem available for comparison across midnight.

For the matched comparison, start at 06:00 on Day 13 instead. Use
`Sim.generated`, enable generated play, build the control layout for
12 days and pass the live source to `compare` to retain observations.
A cold reload alone loses the comparison history. The first work arrival
at 14.4 simulation seconds and the split at Level 8 with 244 people and
$4,643 matched the control. Both runs promoted at 14:50. Of 212 scheduled
workers, 175 arrived on time in both runs on Day 13. The crossing led
189 to 181 on Day 14 and trailed 181 to 182 on Day 15. No repeat commuter
was recorded on the crossing in these three windows. Do not attribute
the short-lived attendance difference to direct use by those commuters.

### Follow-up checks

The updated card sits above the mission list. The browser test checks
that the queue is fully visible without scrolling and that its time,
turn and count stay in the comparison after the crossing. The card now
labels townwide results and shows how many repeat commuters used the
edited roads. In a second browser run, zero of 170 did. The map recorded
three freight passes. The clock kept running until the test paused it,
so the sample differs from the first browser run.

The touch hint now says where a street can start on an empty map. A
failed preview leaves visible guidance. The arrival card identifies
other buildings still waiting for a trip. All ten browser cases passed
again. Human comprehension remains untested.
