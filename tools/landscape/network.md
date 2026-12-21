# Market, freight and shift service checkpoint

Run from the root with the [replay bindings](README.md) and current web
bindings. The browser test uses the built game and a fresh browser profile.

```sh
node --test --test-concurrency=1 tools/landscape/network.test.mjs
node tools/landscape/network.mjs > target/network.jsonl
node tools/landscape/network.mjs --cold > target/network-cold.jsonl
STOCK=1 node tools/landscape/network.mjs > target/network-stock.jsonl
(cd app && ./node_modules/.bin/playwright test network.spec.mjs --workers=1)
```

Each JSON line records one town, including the opening and all three
branches. Start seed 3733755443 with normal money and build each new batch
at 06:00. Stop adding buildings after five days for the compact town and
nine for the larger town. Both have a Food market and lights at (45, 0).
The regional town also has a named western neighbourhood and buses from
(−140, 0) to (80, 0). Fleet sizes are 3, 2, 3 and 1 from 04:00, 11:00,
16:00 and 23:00. The five-second interval is unchanged. The two towns
differ in size and layout. Compare interventions within each town.

Reload identical bytes for each branch. Let a day pass to rebuild commute
history. Then keep both greens at 12 seconds, extend east–west green to
16 seconds, or keep the original lights and add a western road. The compact
link joins two streets for $145. The regional crossing costs $290.
No thresholds change. The optional cold run edits immediately after reload.

## Integrated observations

On 42d4ee82 with save version 30, the compact town had 65 people and the
regional town had 131. The table covers three days starting at 06:00 on
Day 7 and Day 11 respectively. Attendance uses completed calendar days.
Deliveries, visits, completed rides and missed rides use 06:00 windows.
A visit means admission at the market from outside its cell. Peak waiting
is the highest townwide count sampled once per simulation second.

| Town | Change | On time | Deliveries | Market visits (by bus) | Rides | Missed | Peak waiting |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Compact | None | 165/174 | 36 | 74 (0) | 0 | 0 | 4 |
| Compact | Longer green | 167/174 | 36 | 70 (0) | 0 | 0 | 4 |
| Compact | Link | 165/174 | 36 | 74 (0) | 0 | 0 | 4 |
| Regional | None | 257/345 | 39 | 64 (1) | 8 | 4 | 20 |
| Regional | Longer green | 267/345 | 44 | 73 (2) | 10 | 1 | 14 |
| Regional | Crossing | 260/345 | 43 | 65 (2) | 12 | 4 | 17 |

Longer green improved regional attendance, but the north–south peak rose
from 10 to 14 in the end-of-window signal histories. Each history covers
only the last 120 seconds. The crossing had the most completed rides.
None of its repeat commuters used the new road in the midnight reports.
The compact link cost money and showed no attendance gain. These are
scripted observations of one seed. Demand and routes changed after edits.

Two West residents held jobs in Square and six arrivals from West were
recorded across three windows in each regional branch. There were 20, 22
and 18 admitted visits from West respectively. Bus boardings include
return legs. The first schedule tried from (−115, 0) completed no rides
in the immediate unchanged branch. We kept that negative result separate
and chose the line above to exercise both commuting and shopping.

Buses and delivery vehicles appeared within seven metres of the junction.
Samples establish presence, not a count of individual journeys. Yara's
noise letter still showed a Farm to Small commercial route after all three
regional runs. The desktop inspector showed the route across the lights.
At 390 px the original inspector covered the route. Show freight route
now folds the text and frames the route. Show letter restores the text. The farm alternated between waiting for workers, producing
and a blocked exit. With three jobs assigned, the shop allowed four
customers with zero or one staff present and five with two or three.

## Reload checks

The first daily report after loading at 06:00 omitted deliveries before
the reload. The regional report showed 12 of 15 and the compact report
10 of 12. Continuous play counted all deliveries. Cumulative counters
and attendance agreed. The fix restores completed and partial daily counts
from the saved delivery payments. The first report now includes all 15
and 12 deliveries respectively. The test compares each run's `firstDay`
totals against the independent counter. The next
three complete days agreed with the independent midnight counters in all
six branches. In the cold run no repeat commute comparison was available
for the immediate edit. The warm run retained it. Human comprehension
and long-term outcomes remain untested.
