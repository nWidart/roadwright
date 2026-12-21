# What a repair earns

Keep the $3,000 start, $80 safety net, existing grant schedule, shift pay
and route choice. Show the difference between perfect and actual shift pay
on the daily card and latest statement. Older statements keep dollar totals
but lack shift counts. The comparison skips free days and the partial first
day. Changes in costs and pay can have many causes.

Run from the root with the [replay bindings](README.md). Use the stock web
build for the browser check.

```sh
node --test --test-concurrency=1 tools/landscape/incentives.test.mjs
node tools/landscape/incentives.mjs > target/c11.jsonl
cargo test -p sim --lib freight_alternatives -- --nocapture
cargo test -p sim --lib a_shop_that_lost_its_supply
cargo test -p sim --lib a_steel_shortage
(cd app && PORT=54341 ROADWRIGHT_SHOTS=1 ./node_modules/.bin/playwright test economy.spec.mjs --workers=1)
```

## Matched repairs

Use the [network](network.md) layouts on seed 3733755443 and the Level 16
control on seed 2. Split each synthetic save at 06:00 and edit immediately
after reload. Compare three calendar statements, starting with the day of
the edit. Cash and private drives use 06:00 boundaries. Operating income
excludes construction, purchases, relief and one-off grants.

| Layout | Price | Extra upkeep per day | On time without / with repair | Operating income without / with |
| --- | ---: | ---: | --- | --- |
| Compact link | $145 | $3 | 165 / 165 of 174 | $945 / $936 |
| Regional crossing | $290 | $6 | 256 / 263 of 345 | $630 / $604 |
| Level 16 crossing | $640 | $12 | 1,309 / 1,309 of 1,419 | $2,473 / $2,416 |
| Short street past a detour | $110 | $3 | 5 / 28 of 39 | $287 / $388 |

The regional gain earned $7 against $18 more upkeep. Both regional branches
spent $403 on bus service. The crossing collected $21 in fares and $12 in
transit funding. Other receipts changed too. The short street came closest
to paying for itself in three days. It saved 290 m per direct trip.

## Separate funding trials

Adjust cash in the replay immediately after a promotion or midnight.
The original statement remains in report. Delta records the adjustment,
and operating includes extra shift pay only. These trials cannot test a
change in the order of settlement or a different relief calculation.

* Cut grants from Level 6 by a quarter, rounding the cut down. This took
  $172 off one $690 grant. Regional cash after the crossing fell from
  $1,907 to $1,735 with the same attendance. Compact never reached the
  cut. Reject for now. There was no better repair or service outcome.
* Pay $2 instead of $1 after 50 punctual shifts. Regional operating income
  rose to $736 without the crossing and $717 with it. Compact earned $15
  extra either way. Defer. The unchanged town benefits too and the
  crossing still loses money. These scripts cannot measure player choices.

All ordinary branches could buy their links immediately. Separately set
cash to $80 after the edit and keep its upkeep. Count full days until the
balance covers a second purchase. Compact could replace $145 in one day.
Regional needed two days for $290, three for a $910 raised crossing and
eight for a $2,351 diamond. Smaller grants gave the same waits. Higher
marginal pay took one, three and seven days. The regional line ran out of
funds and stayed paused in all stress runs. Saving this fast sacrifices
service. The diamond actually built on open ground at (180, 820). External
connections cost extra. A separate purchase on the original site priced
two $40 approaches, $195 and $135 ramps and a $500 deck. Daily network
upkeep rose from $82 to $100.

## Restoration rewards

Reject both $75 and $100. The freight test reloaded every half day. A
$480 bypass restored quiet with six deliveries in one day. Cutting the
road left the complaint open after two days and two deliveries. The shop
test required a real receipt after reload and clearing traffic. Food did
not resolve missing steel. Current bonuses for both stories are zero.

The separate shadow ledger models those outcomes and no payment for
demolition, undo, a border change, a wrong product or quiet without service.
One payment would leave $405 or $380 of bypass cost before upkeep. At $80
cash even $100 would not cover the $290 crossing. The same episode cannot
pay again after JSON reload. A new episode at the same place after three
days can still represent the same deliberate fault. The model paid $150
or $200 across two episodes for each problem. There is no durable way here
to tell them apart. These are synthetic claims, separate from the game's
service tests. No reward, save field or eligibility rule ships.

## Private adoption

Keep 1.0. The replay samples actual home-to-work car arrivals, matching
person, home and job. It checks travelled segments against the edit. It
excludes other origins, shopping, buses, through traffic and freight.
None of the first three links above carried a sampled direct commute.
That says nothing about other users.

On the detour layout, six, five and seven distinct drivers used the new
street on successive days. Six were new on day one and two more on day
two. All eight had completed the same commute before the edit. Removing
the street refunded $77. In the next day eight direct drives finished
elsewhere, including three previous users. The other five were unobserved
on that direct trip. No claim about their next route. The existing pattern
gave no reason to try 1.10 or 1.12. Human recognition remains untested.
