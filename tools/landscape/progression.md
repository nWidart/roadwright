# Progression during busy periods

Run with the [replay bindings](README.md) and a built web game.

```sh
node --test --test-concurrency=1 tools/landscape/progression.test.mjs
node tools/landscape/progression.mjs > target/progression.jsonl
(cd app && PORT=54340 ROADWRIGHT_SHOTS=1 ./node_modules/.bin/playwright test progression.spec.mjs --workers=1)
```

The two generated maps use the control layouts, ordinary money and the same
06:00 building schedule. Only the game awards levels. Each row gives the
simulation tick, the first unmet condition per trial and the evidence.
The replay samples demand every simulation second, then every step once
the new buildings have trips. It writes changes, window ends, reloads and
three-second streaks. Use `promoted` for actual awards. At 10 ticks per
second the game's floating-point hold reached three seconds on step 31.
The replay marks 30 consecutive passing samples in `passed`. It cannot
predict how later levels would play with different awards.

## Trial rules

- Keep the measured drive, all shops including the new batch, and measured
  junction loss. At Level 2 compare yesterday's 40% goal with the same
  share at new homes or workplaces. Count each current worker's latest
  shift after the grace period, including owed shifts without a departure.
  Drop records from former jobs. A deadline still ahead cannot be missed.
- From Level 5, compare 55% commute history and 45% live flow with 80% and
  20%. If only one source is available it supplies the whole reading.
- Independently try a busy period with at least four scheduled workers.
  Compare its on-time share to the level's flow target. Keep the existing
  placement, trips, satisfaction and flow requirements. Reject broken
  access and live flow below target even when the blend passes.
  The rolling trial uses the busiest four consecutive clock hours across
  latest shifts, including overnight windows. Ties use the earliest start.
  The completed trial uses the last sufficiently busy 06:00–10:00 or
  16:00–20:00 window, sampled after grace and kept for at most a day.
  That snapshot exists only in the replay. A cold reload has no snapshot.
  Office and production counts are subsets of the denominator.
- A missed deadline can mean a late trip or no arrival. These records
  cannot establish a particular road caused the delay. Departed workers
  and overwritten records can shrink the sample. Never treat a smaller
  denominator as proof of a repair.

## Results on the integrated save v30 build

| Seed | Level 2 yesterday | Current batch | Shops | Worst junction at Level 4 | Last observed level |
| --- | --- | --- | --- | --- | --- |
| 3733755443 | 24/24 | 15/15 | 5/6 | 9 s/min | 7 after 12 days |
| 2 | 13/18 | 8/8 | 5/6 | 2 s/min | 16 after 27 days |

The 80/20 trial agreed at all 22 three-second control readings. Both
busy-period trials disagreed once. At tick 24200 on 3733755443, Level 6
had 87/111 on time in the busiest window, including 41 office and 50
production shifts. The previous completed window had 77/101. Nine vehicles
were waiting. Live flow was 56.9%, the blend 71.8% and the target 66%.
The live reading first cleared the target again at tick 25140 with four
waiting. That took about 94 simulation seconds without an edit, after the
actual promotion. This measures recovery in the control, not the exact
time an alternate town would have promoted.

At Level 16 on seed 2 the morning had 356/381 on time and the evening had
no scheduled starts. The sparse test with two punctual night workers and
no lane sample passed the control and stalled both rush trials. All 11
reload probes agreed on the shift counts. In the compact network, changing
a green and adding a street preserved attendance through reload. The
keyboard test opened Workers from a repeated miss at the 22:00 mine shift.

Keep the existing thresholds and batches. The extra live cutoff can turn
into idle time, and the two scripted towns cannot establish whether players
find mature batches repetitive. A brief lull can still allow promotion.
Instead, from Level 5 the web card points to the workplace and shift with
the most workers missing two consecutive deadlines. The hint uses existing
records and disappears when evidence no longer supports it. No new goal,
save field, service requirement or reward. Human comprehension remains
untested.
