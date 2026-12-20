# Belgian road law for the game: reference and audit

The audit below describes the game on 11 December 2026. Its examples and
proposed tests record the original findings. See [the implementation
notes](road-law-checks.md) for what has changed since then, the tests that
cover it and how to measure traffic before and after a change.

The owner wants the whole simulation to follow Belgian road law by
default, for what is built now and for what comes later. This doc does
three things:

1. It lists the rules a driving game needs, by topic, with the article in
   the code in force and in the new code that replaces it in 2028.
2. It says, for each rule that matters to the game, whether the sim
   follows it, breaks it, or has nothing of it yet.
3. It puts the findings in order: the breaks, worst first, each written
   up as a step of its own; then what each planned feature needs so that
   it follows the law from the start.

[`road-rules.md`](road-rules.md) was the first pass: eleven rules the sim
needed then, each with research and a plan, all of it now built. Where a
rule is covered in depth there, this doc points to it and does not repeat
it. The official texts are in [`law/`](law/README.md).

## How to read this doc

- **1975** is an article of the Royal Decree of 1 December 1975, the
  Code de la route, in force until 31 December 2027:
  [French](law/1975-code-de-la-route.fr.md),
  [Dutch](law/1975-wegcode.nl.md).
- **2028** is an article of the Royal Decree of 3 June 2024, the federal
  Code de la voie publique, planned for 1 January 2028 (see the [date note](law/README.md)):
  [French](law/2024-code-de-la-voie-publique.fr.md),
  [Dutch](law/2024-code-van-de-openbare-weg.nl.md).
- **WAL**, **VL** and **BXL** are articles of the regional codes that come
  in with it: [Wallonia](law/2025-wallonia-code.fr.md),
  [Flanders](law/2024-flanders-verkeersreglement.nl.md),
  [Brussels](law/2024-brussels-code.fr.md). From 2028 the speed limits
  live there, not in the federal code.
- Where the regions differ, the game takes Wallonia's numbers, as the
  country road at 90 km/h already does (see 3.10). A region setting is not
  worth adding unless the owner wants Brussels towns at 30.
- Each rule ends with one of:
  - **Follows**: the sim does it today. The code and a test are named.
  - **Breaks**: the sim does what the law forbids, or misses what it
    asks. Section 1 has each one written up.
  - **Not yet**: the game has none of it. Section 2 says what it needs.
  - **Not for the game**: the rule is about something the game does not
    show, such as licences or seat belts. Section 4 lists these.

Code is named by file and function, not by line, so the names stay right
as the files change.

## 1. Breaks, worst first

Worst means seen most often, by the most players, and furthest from what
a real driver does. Each is written so that it can be its own step, with
the test that proves it first.

### 1.1 Drivers cross lanes into and out of drives without giving way

**The law.** Coming out of a property and going into one are manoeuvres:
the driver gives way to all other road users (1975 art. 12.4; 2028 art.
14 §1, 4°). A driver who turns left gives way to oncoming traffic (1975
art. 19.3.3°; 2028 art. 19 §3, 4°).

**The sim.** A door has a road and a place along it, but no side
(`route::Door`). A trip may start and end on either side of a two-way
road: `route::way_between` tries the kerb lane of each way. So:

- Traffic keeps right, so on an east-west street the eastbound lane is
  on the south side. A driver leaving a building on the north side,
  bound east, joins the eastbound lane. `World::spawn_at_with` checks
  only the lane they join. They cross the westbound lane without looking
  at it.
- A driver arriving from the east at a door on the south side slows to
  `PARKING_SPEED` in the westbound lane and leaves the road there. They
  never wait for a gap in the eastbound lane they would cross.

Cars that leave the road vanish, hiding the conflict. The frequency has
not been measured.

**Change.**

- Give a door a side. Work it out when asked, from where the building
  stands against the middle of its road, so a road edit cannot leave it
  stale (AGENTS.md). A gate has none: its road goes on out of the map.
- Pulling out to the far side is crossing: the driver waits for a gap in
  every lane they cross as well as the one they join, as a driver
  crossing from the stem of a T does.
- Pulling in on the far side is a left turn off the road: the driver
  stops in their lane, level with the door, until the oncoming lanes have
  a gap, as `Traffic::must_give_way` has a left turner do at a junction.
  Those behind queue, or pass where there is a lane to pass in.
- On a one-way road, a driver bound for a door on the left moves to the
  left lane first (1975 art. 19.3.2°b; 2028 art. 19 §3, 3°).

**Tests.**

- `a_driver_pulling_out_to_the_far_side_waits_for_a_gap_in_the_near_lane`.
- `a_driver_turning_into_a_drive_on_the_left_gives_way_to_oncoming_traffic`.
- `a_driver_waiting_to_turn_into_a_drive_holds_up_those_behind_and_none_crosses_their_path`.
- The demo town and the hamlet still run their days with no lock-up and
  no hard stops (`demo_town_traffic_flows_without_emergency_stops`).

This changes flow: busy streets will lose some speed to drivers waiting
to turn in. Measure the hamlet and the demo town before and after.

### 1.2 Buildings open onto motorways

**The law.** Vehicles may join or leave a motorway only where it is built
for that (1975 art. 21.1, last paragraph; 2028 art. 24 §1). Nobody stops
or parks on a motorway (1975 art. 21.4.4°; 2028 art. 21, 1°, i).

**The sim.** A building takes the nearest road within `door_reach` as its
road (`graph.nearest_segment` in `town.rs`), whatever kind it is. A home
built beside a motorway has its door on it: its people pull out onto the
motorway from a standstill and stop on it at the end of each trip.

**Change.** A building may not take a motorway as its road. The Build
tool says why, as it does for other places it refuses ("No road it may
open onto"). A building already beside one, as in an old save, takes the
next nearest road, or has none and says so. Gates keep their motorway:
the road goes on out of the map, so drivers there are passing through,
not stopping.

**Tests.**

- `a_building_beside_a_motorway_does_not_open_onto_it`.
- `a_building_between_a_motorway_and_a_street_opens_onto_the_street`.

### 1.3 Trucks drive faster than their limits outside town

**The law.**

- On a motorway, vehicles over 3.5 t: 90 km/h (1975 art. 11.2.1°a; 2028
  art. 24 §2, 1°).
- On other roads outside a built-up area, vehicles over 7.5 t: 60 km/h,
  unless the road has two lanes each way (1975 art. 11.3.2°; WAL art. 7
  §1, 4°; BXL art. 8, 2°). From 2028 Flanders sets no such limit for
  trucks (VL art. 12 §1, 2° gives 90), so there the road's 70 holds.

**The sim.** A vehicle wants the road's limit times its class's
`VehicleClass::speed_factor` (`vehicle.rs`, used in `Traffic::decide`). A
truck's factor is 0.78: 94 km/h on a motorway at 120, and 70 km/h on the
country road at 90. Both are over the limit. Vans (0.9) count as under
3.5 t, so their limits are a car's.

**Change.** Give each class a top speed by where it drives, and take the
lower of that and its share of the road's limit:
`VehicleClass::top_speed(area, lanes_each_way)`. For a truck: 90 on a
motorway, 60 on any other road outside a built-up area unless it has two
lanes or more each way, no cap in town. Buses, when they come, get 90 on a motorway and 75
on other roads outside town (1975 art. 11.3.1°).

**Tests.**

- `a_truck_keeps_to_90_on_a_motorway`.
- `a_truck_keeps_to_60_on_a_country_road`.
- `outside_town_trucks_keep_to_the_two_right_lanes` keeps passing.

### 1.4 A stop sign outranks a yield sign

**The law.** A B1 (yield) and a B5 (stop) give the same right of way: the
driver gives way to everyone on the road they come onto (1975 art.
12.3.1(a); 2028 art. 65, signs B1 and B5). A B5 only adds the stop at the
line (1975 art. 76.1; 2028 art. 76). Between two drivers who both come
from signed roads, the usual rules decide.

**The sim.** `Controls::standing` gives 0 behind a stop sign and 1 behind
a yield sign, and `Controls::gives_way` lets the higher go first. The test
`a_sign_makes_its_road_give_way` asserts "A stop sign on the other road
outranks the yield sign". Case: a priority road with a side road on each
side, one with a B5 and one with a B1, as is common where one side has a
poor view. A driver from the B5 side going straight across and one from
the B1 side turning left meet in the middle. The law has the left turner
give way to the oncoming driver (1975 art. 19.3.3°). The sim has the
driver from the stop give way.

**Change.** `standing` gives a stop sign the same rank as a yield sign.
The stop itself stays (`me.give_way.stopped` in `Traffic::must_give_way`).

**Tests.** Change the line in `a_sign_makes_its_road_give_way`, and add
`a_stop_and_a_yield_sign_facing_each_other_leave_it_to_the_usual_rules`.

### 1.5 Trucks follow each other too closely outside town

**The law.** Outside a built-up area, vehicles over 7.5 t or longer than
7 m keep at least 50 m between each other (1975 art. 18.2; WAL art. 14,
second paragraph, for over 7.5 t). On bridges, those over 7.5 t keep 15 m
between each other (1975 art. 18.1; WAL art. 14; VL keeps the same rule).

**The sim.** Every class follows with the same IDM time gap, 1.5 s
(`IdmParams::default` in `idm.rs`). A truck behind a truck at 70 km/h
keeps about 31 m; standing in a queue on a bridge, 2 m.

**Change.** When a truck follows a truck, `Traffic::leader` shortens the
gap it sees by what the law asks beyond the IDM gap: 50 m outside town,
15 m on a bridge (a road above level 0). It is worked out from the two
classes and the road, nothing is kept.

**Tests.**

- `outside_town_a_truck_keeps_50_m_behind_another_truck`.
- `on_a_bridge_trucks_stand_15_m_apart`.
- In town, a truck behind a truck keeps the usual gap.

### 1.6 Some lane changes and pull-outs make others brake hard

**The law.** A lane change and pulling out of a property are manoeuvres:
the driver gives way (1975 art. 12.4; 2028 art. 14 §1, 1° and 4°), and
may go only without risk of an accident (1975 art. 12.5; 2028 art. 11
§1). The only lane change that is no manoeuvre is the zipper (1975 art.
12bis; 2028 art. 12 and art. 14 §3, 1°f). The law makes no exception for
a driver who needs the lane.

**The sim.**

- A free lane change asks the new follower to brake no more than
  `give_way_braking`, 1 m/s² (`mobil.rs`). A change the driver must make
  to reach their lane allows `safe_braking`, 4 m/s²: hard braking.
  `road-rules.md` 2.10 kept this on purpose.
- A driver who has waited `PATIENCE` (30 s) to pull out takes a gap that
  makes the one coming up brake at `FIRM_BRAKING`, 3 m/s²
  (`World::spawn_at_with`).

**Change.** The following braking thresholds are game tuning, not legal limits.
A driver who must change lanes slows and waits for a gap
that asks no more than the comfortable 2 m/s² of the new follower. If
none comes before the end of the lane, they follow the arrow of their
lane and find a new way, as step 1 of `road-rules.md` already makes them
do at the line. A driver who has waited long to pull out may take a
smaller gap, but not one that asks more than comfortable braking. Being
let out by a driver who stops for them (`letting_out`) stays: that
driver gives up their right of way by choice.

**Tests.**

- `a_driver_who_must_change_lanes_makes_no_one_brake_harder_than_comfortably`.
- `an_impatient_driver_pulls_out_only_where_the_one_coming_can_slow_comfortably`.
- Flow on the demo map is measured before and after: this costs some
  throughput where lanes drop.

### 1.7 A driver who comes on too fast takes the right of way

**The law.** A driver must always be able to stop for an obstacle they
can foresee (1975 art. 10.1.3°; 2028 art. 10 §2), and take double care
at a junction (1975 art. 12.2). A driver from the right at a junction
with no sign is such an obstacle. One who must give way may go only
without risk (1975 art. 12.5; 2028 art. 11 §1).

**The sim.** Drivers slow for bends, turns and lower limits (`Traffic::pace`)
but not for a junction where they must give way. In
`Traffic::must_give_way`, between one who holds back and one who "came on"
too far to stop comfortably, the one coming on goes first, whoever has
the right of way, unless a sign or a U-turn says otherwise. Case: at a
crossroads of equal roads, a driver from the right stands at the line
waiting for room ahead; room opens as a driver from the left arrives at
50 km/h, 15 m out. The driver from the left goes first.

**Change.** First measure it: count, as `enters_without_room` counts its
case, how often a driver who came on goes before one with the right of
way. If it is rare, keep the rule as the last resort it is. If not, a
driver who has no right of way over a road on their right slows on the
approach so that they can stop comfortably at the line.

**Test.** `a_driver_from_the_left_does_not_take_the_right_of_way_from_one_who_holds_back`,
once the change is decided.

### 1.8 Junctions on a motorway at grade

**The law.** A motorway is joined and left only where it is built for that
(1975 art. 21.1; 2028 art. 24 §1), nobody crosses it by the links across
its middle (1975 art. 21.4.1°; 2028 art. 24 §4, 1°), and drivers on it may
not drive slower than 70 km/h unless a sign says so (1975 art. 21.2).

**The sim.** The road tool lets a street meet or cross a motorway at any
node, and the junction tool puts lights on one (`can_have_lights` looks
only at the number of roads). Motorway drivers then stop at a red light
or turn off into a street from the main carriageway. A one-way road that joins in the
direction of the traffic, as a slip road does, is lawful; the road
authority test for a perpendicular T did not cover such forks.

**Change.** The road tool refuses to cross a motorway at grade, or to
join it except by a one-way road at a fork (a slip road leaving or
joining). The junction tool offers no lights on a motorway. A level or a
bridge is the way across, as the Layouts tool's interchanges will offer.

**Tests.** `a_street_cannot_cross_a_motorway_at_grade` and
`a_two_way_road_cannot_join_a_motorway` in `editor.rs`;
`no_lights_on_a_motorway` in `controls.rs`.

### 1.9 Rules with no sign to show them

**The law.** Without a sign, priority to the right decides (1975 art.
12.3.1). A slip road that joins a road from its right has the right of
way over it, unless it carries a B1.

**The sim.** `junction::gives_way` has a driver who joins from a slip road
straight into a lane of a road give way to those on the road, with no
sign. The road authority leaves forks alone (`authority::sign_junction`),
so no B1 is drawn there. On a motorway, 2028 art. 11 §2, 2° makes this
the law itself; in town it is a sign the player cannot see or take away.
The behaviour is the right one for a slip road; only the sign is missing.

**Change.** The road authority puts a yield sign on a slip road where it
joins a road in town, as it does at a T onto a faster road, and the rule
in `junction::gives_way` then holds only for motorways.

**Test.** `a_slip_road_that_joins_a_town_road_gets_a_yield_sign` in
`authority.rs`.

### 1.10 A U-turner on a narrow road goes on amber

A known break from `road-rules.md` (2.5): a U-turner at lights
on a road with one lane each way has no room to wait inside the
junction, so they go on amber from the line (1975 art. 61.1.2°; 2028 art.
57). It needs a wider turn path for U-turns. Low: U-turns at lights on
narrow roads are rare.

### 1.11 Breaks that start in 2028

Recheck these when the new rules take effect. Keep the current truck lane
restriction in the meantime, even if a future rule would be less strict.

- **Two seconds behind.** On roads above 50 km/h, the gap to the vehicle
  ahead is at least what it drives in 2 s (2028 art. 10 §3). The 1975 code
  asks only for a "sufficient" gap (art. 10.1.2°). The sim keeps 1.5 s
  (`IdmParams::time_headway`) on every road. Test:
  `above_50_kmh_drivers_keep_two_seconds_behind`. This lowers what a
  boulevard or motorway lane carries; measure it.
- **Trucks out of the left lane.** On a motorway with three or more
  lanes, trucks keep out of the leftmost lane (2028 art. 24 §3), where the
  1975 code keeps them to the two right lanes (art. 21.3). On a four-lane
  motorway this allows the third lane. Change the test in
  `world/country_tests.rs`.
- **Rings with more lanes.** A driver may use a lane other than the right
  one only if they do not leave by the first exit, and may not move into
  the right lane of the ring before passing the first exit (2028 art. 27
  §1). See `road-rules.md` 2.4.
- **Article numbers.** Every comment and test that names an article needs
  the new number. The table in section 5 maps them.

## 2. What the features to come need

### 2.1 Planned features first

In the order of `plan.md` and the road builder's agreed order.

**Layouts: junctions with turn lanes.** The ready-made crossroads and T
will paint lanes with arrows.

- Lane arrows bind at the junction (1975 art. 77.1; 2028 art. 77 §1):
  follows, through `lanes.rs` and `Traffic::decide` (see `road-rules.md`
  2.10).
- A solid line between lanes with different arrows before the junction
  (1975 art. 72.2; 2028 art. 74 §2): follows, `lanes.rs`
  (`a_solid_line_parts_lanes_with_different_arrows_before_a_junction`).
- Lights with arrows: an arrow applies to its way only (1975 art. 61.1;
  2028 art. 57). The phase plan in `controls.rs` follows lanes' arrows
  (`lights_follow_the_arrows_painted_on_the_lanes`). A layout's own
  phases should give the left-turn lanes a protected arrow where it has
  them.
- A layout dropped on a junction puts a B1 on the side roads, as the road
  authority does, so a T with turn lanes on a main road does not fall
  back on priority to the right.

**Layouts: highway interchanges** (diamond, cloverleaf, partial
cloverleaf, trumpet).

- Fix 1.2 and 1.8 first: an interchange is where they show most.
- Joining traffic gives way to the motorway, and the zipper does not apply
  at a motorway entry (1975: B1 on the slip road; 2028 art. 11 §2, 2°):
  follows (`a_road_that_joins_a_motorway_gives_way_to_it`).
- A cloverleaf's weaving lane is lane changes both ways in a short
  stretch; each is a manoeuvre (1975 art. 12.4). With 1.6 fixed, drivers
  who find no gap drive on and come back round, as real drivers do.
- No U-turn on a motorway (1975 art. 21.4.2°; 2028 art. 24 §4, 2°):
  follows (`a_motorway_has_no_u_turn`).
- Trucks keep right on three lanes or more (1975 art. 21.3): follows.
- The ends of the ramps where they meet a town road are ordinary
  junctions: a diamond's two ramp ends need signs or lights, and the
  layout should put them up.

**Layouts: roundabouts** (small, usual, two-lane). Entries yield to the
ring (1975 art. 2.39 and 12.3.1; 2028 art. 11 §2, 3°): follows
(`roundabout_entries_yield_to_the_ring`). A two-lane ring follows the 1975
code; from 2028 it needs 1.11's lane rule. The edge case since fixed (an entering driver stopped dead when a ring driver crawls to
let an inner-lane driver out) is a flow bug, not a law question. One
point of law helps: the inner-lane driver who moves out is making a
manoeuvre (1975 art. 12.4) and gives way, so no ring driver has to slow
for them.

**Levels and bridges.** Trucks keep 15 m apart on bridges (1975 art.
18.1): see 1.5. Nobody parks on a bridge or under one in the roadway
(1975 art. 24, 5°; 2028 art. 21): matters once parking comes. Ramps and
bridges add nothing else.

**Pair mode** (two one-way roads 12 to 24 m apart).

- A driver never uses the left carriageway (1975 art. 9.2; 2028 art. 9
  §2): follows, since each carriageway is one-way.
- The gap in the middle where a road crosses is two junctions close
  together. A driver who crosses the first half and waits in the gap
  must not block the first road (1975 art. 14.2; 2028 art. 15): follows
  today only if the gap is long enough for a car. The pair tool should
  keep the gap at least one car length plus margin, or treat the two
  halves as one junction.
- Away from motorways, a U-turn through the gap in the middle is lawful:
  a manoeuvre that gives way to all (follows, `junction::gives_way`).
- From 2028, outside a built-up area a road with two lanes each way and
  a physical middle may have 120 km/h without being a motorway (WAL art.
  6 §2, 1°; VL art. 8, 1°; BXL art. 7, 1°a). In the game, the speed comes
  from the road kind, so nothing changes.

**Reshape tool.** No rule of the road.

**5d-5, match day: visitors.** Visitors drive by the same rules as
residents. If they park near the ground rather than vanish at a door,
they need parking (2.2).

**5d-7 and 5d-8, signposts.** Direction signs (F-series) are indications,
not orders (1975 art. 71; 2028 art. 69): a driver who ignores one breaks
no rule. Nothing to check, as long as a signpost never stands in for a
sign that is an order, such as a no entry.

**Later: a road closed for a day.** A closed road is a C3 sign, "no entry
both ways" (1975 art. 68; 2028 art. 66), often with "except local
traffic", and a signed detour (F41, 1975 art. 71; 2028 art. 69). The sim
needs a closed mark on a road that routes leave out (`route.rs`), that
drivers already on it may still drive off, and that turns at its ends
refuse (`lanes.rs`, `Traffic::decide`). Drivers who live on it may still
use it if the owner chooses "except local traffic".

**Later: new kinds of trip.**

- *Lorries*: the trucks are there; fix 1.3 and 1.5. Signs that bar trucks
  (C23, or a weight limit C21: 1975 art. 68; 2028 art. 66) need routes by
  class (`route.rs`).
- *A school run*: see school surroundings and school streets in 2.2.
- *A night out*: at night drivers use dipped headlights (1975 art. 30;
  2028 art. 44); nothing changes in how they drive.

**The town next door.** Country roads between towns pass the signs that
end and start a built-up area (F1 and F3, 1975 art. 2.12). The speed
changes there, which `Traffic::pace` already slows for in good time. The
game works out the area from the road's kind (`catalogue::area`), so a
road at 50 between two towns counts as in town; that is lawful, as a C43
can set 50 outside a built-up area.

### 2.2 Other things not yet in the game

What each needs so that it follows the law from the start, and where it
hooks in.

**Parking and stopping.**

- Where it is forbidden: on a pedestrian or cycle crossing and 5 m before
  it, within 5 m of a junction, within 20 m of lights where it hides
  them, on a motorway, in tunnels and under bridges, across a drive, by a
  bus stop (1975 art. 24 and 25; 2028 art. 21 and 22). Parking on the
  right side, in the direction of traffic (1975 art. 23; 2028 art. 20).
- Leaving or entering a parking place is a manoeuvre (1975 art. 12.4;
  2028 art. 14 §1, 4°).
- Needs: a parking lane kind (`lanes.rs`, `catalogue.rs`), places on it
  that respect the distances above (worked out from the junctions and
  crossings when asked), and a park-and-pull-out that gives way, built
  on the drive logic of 1.1 (`World::spawn_at_with`, `Route.stop`).

**Buses.**

- In a built-up area, drivers let a bus pull out from its stop once it
  signals, braking if needed (1975 art. 39; 2028 art. 11 §3, 3°).
- Bus lanes (F17) are for buses and the vehicles the sign names. Others
  may use one only to go round an obstacle, to turn at the next junction,
  or to cross it to reach a drive or a parking place (1975 art. 72.5;
  2028 art. 69, F17).
- Bus lights (1975 art. 62ter; 2028 art. 60).
- Speeds: 1.3.
- Needs: a `VehicleClass::Bus` (`vehicle.rs`) with stops along fixed
  lines; a rule in `Traffic::decide` that the driver behind a bus at its
  stop yields to it; a lane kind that only some classes may use
  (`lanes.rs`), read by `Traffic::lane_change` and by routes.

**Trams.**

- Everyone gives way to rail vehicles (1975 art. 12.1; 2028 art. 11 §3,
  1°). Trams are passed on the right, moving or stopped (1975 art. 16.9;
  2028 art. 17 §8). Tram lights are their own signals (1975 art. 63).
- Needs: tracks in the road (`graph.rs`, `catalogue.rs`); a first rule in
  `junction::gives_way` above all others, as the U-turn rule is now;
  trams as vehicles that never yield except to lights.

**Priority vehicles (emergency) and the rescue corridor.**

- With blue lights and siren, everyone clears the way, gives way and
  stops if needed (1975 art. 38; 2028 art. 11 §3, 2°). The driver of the
  priority vehicle may go through red at a moderate speed without
  endangering anyone (1975 art. 37; 2028 art. 32 §2).
- In a queue on a road with two or more lanes one way, drivers form a
  rescue corridor: the left lane keeps left, the others keep right (1975
  art. 9.8; 2028 art. 13).
- Needs: a class with a flag (`vehicle.rs`); a top rule in
  `Controls::right_of_way` and `junction::gives_way`; an exception in
  `Traffic::stops_for_lights`; a sideways shift in the lane, which the
  `shift` field of `Motion` could carry, and the drawing of it.

**Pedestrians.**

- Drivers give way to pedestrians on a zebra crossing or about to step
  onto it (1975 art. 40.4.2; 2028 art. 11 §3, 5° and art. 34). At lights,
  turning drivers let those already crossing finish (same articles).
- A turning driver gives way to pedestrians crossing the road they turn
  into (1975 art. 19.5; 2028 art. 19 §1, 2°).
- A driver crossing a footway, as out of a drive, gives way to those on
  it (1975 art. 12.4bis; 2028 art. 11 §3, 4°).
- No overtaking a car that slows or stops for a crossing (1975 art.
  17.2.5°; 2028 art. 18 §1, 5°).
- Needs: crossings as places on a road (`graph.rs`), worked out from the
  road, not stored per junction; walkers as a light-weight queue at each
  crossing; a hold in `Traffic::decide` like the stop for lights; a
  pedestrian phase in the plan of `controls.rs` (1975 art. 61; 2028 art.
  61).

**Cyclists, mopeds and motorcycles.**

- A turning driver gives way to cyclists going straight on in the same
  road, on a cycle track or not (1975 art. 19.4; 2028 art. 19 §1, 1°).
- At least 1 m to the side when passing a cyclist in town, 1.5 m outside
  (1975 art. 40ter; 2028 art. 37).
- Cyclists may turn right or go on at red where a B22 or B23 says so (1975
  art. 67.3; 2028 art. 65).
- Cycle zones: 30 km/h, and cars may not overtake cyclists there (1975
  art. 22novies; 2028 art. 18 §2; WAL art. 6 §4, 2°).
- Needs: a slow, narrow class (`vehicle.rs`); cycle tracks as lanes only
  they use (`lanes.rs`); in `junction::conflict`, a right turn across a
  cycle track; passing that keeps the side distance, in `mobil.rs` and
  `idm.rs`.

**Level crossings.**

- Never enter one if you would have to stop on it (1975 art. 20.4; 2028
  art. 23). Stop when the lights flash red or the barriers move (1975 art.
  20 and 64; 2028 art. 23 and 62). No overtaking on an unguarded one
  (1975 art. 17.2.1°; 2028 art. 18 §1, 1°).
- Needs: rail lines and a crossing piece (`graph.rs`, `catalogue.rs`); the
  crossing as a node with its own signal, which `room_to_leave` and
  `stops_for_lights` in `world.rs` already nearly cover.

**Tunnels.** No parking in them (1975 art. 24, 5°; 2028 art. 21); dipped
lights on (1975 art. 30; 2028 art. 44); no U-turn where signed. Trucks
with dangerous goods are barred by sign (C24, 1975 art. 68). The game has
levels above ground only; tunnels would follow the same rules as
bridges in the sim.

**Zone 30, school surroundings and school streets.**

- Zone 30: 30 km/h in the whole zone, between the signs F4a and F4b
  (1975 art. 22quater); from 2028 a zone sign Z1 with a C43 (2028 art. 71
  §5). The game's Street at 30 already drives as one.
- School surroundings (A23 with F4a, 1975 art. 2.37): a zone 30 by a
  school entrance.
- School streets: closed to motor traffic at set times; those allowed in
  drive at walking pace (1975 art. 22undecies; 2028 art. 31; WAL art. 6
  §6).
- Needs: a zone painted over roads, or a road kind, setting the limit
  (`catalogue.rs`); for school streets, the closed mark of "a road closed
  for a day" (2.1) on a timetable.

**Residential and meeting zones (woonerf), pedestrian zones, play
streets.**

- Meeting zone: 20 km/h, pedestrians may use the whole road, parking only
  where marked (1975 art. 22bis; 2028 art. 26; WAL art. 6 §5).
- Pedestrian zones and play streets: walking pace, motor traffic only by
  exception (1975 art. 22sexies and 22septies; 2028 art. 29 and 30).
- Needs: road kinds with their limit (`catalogue.rs`). Until pedestrians
  exist, a woonerf is only a 20 km/h street.

**Narrow passages.** B19 and B21 say who goes first where a road narrows
to one lane (1975 art. 67.3; 2028 art. 65). The game has no single-lane
two-way road; if one comes, it needs these signs in `controls.rs`.

**Indicators, brake lights and the horn.** Drivers signal turns, lane
changes and pulling out (1975 art. 13 and 19; 2028 art. 14 §2 and 19), and
show brake lights (1975 art. 10.2). None of this changes the sim; drawing
it would help players read the traffic. The page could show a blinker on
any car whose next turn is a left or right one, from `route_ahead`.

**Weather.** Drivers adapt their speed to the weather (1975 art. 10.1.1°;
2028 art. 10 §1) and trucks may not overtake on wide roads in rain (1975
art. 17.2.6°; 2028 art. 18 §1, 7°). The game has no weather, and none is
planned.

## 3. The rules by topic

### 3.1 Which rule wins

- **Police, then lights, then signs, then the rules.** 1975 art. 6; 2028
  art. 6. Working lights cancel priority signs at the same place (1975
  art. 6.3). New code: the same order, with signallers next to the
  police, and B22 kept under lights (2028 art. 6). **Follows**: signs
  count for nothing at a node with lights (`Controls::standing`,
  `lights_and_a_sign_on_the_priority_road_cancel_its_mark`). Police and
  signallers: not for the game.

### 3.2 Right of way

- **Priority to the right.** 1975 art. 12.3.1; 2028 art. 11 §2. Give way
  to the driver from the right, whatever the road's width or speed, and
  at a T too. Not inside a roundabout, and not to one coming the wrong
  way down a one-way road. New code: the same, and it now also says in
  so many words that one who enters a roundabout or a motorway gives
  way. **Follows**: `junction::gives_way`; tests
  `equal_roads_give_way_to_the_right_and_left_turns_to_oncoming`,
  `at_a_t_junction_with_no_sign_the_stem_from_the_right_goes_first`,
  `equal_roads_give_way_to_the_right_whatever_their_speed`. History in
  `road-rules.md` 2.1.
- **Priority holds after stopping.** 1975 art. 12.3.1 has no "first to
  arrive"; the order of stopping only breaks a deadlock. **Follows**:
  `Traffic::gives_way_to`;
  `a_driver_from_the_right_goes_first_though_one_on_the_left_stopped_earlier`,
  `four_drivers_arriving_together_do_not_wait_for_ever`.
- **Giving way means no risk.** 1975 art. 12.5; 2028 art. 11 §1. One who
  gives way goes on only when it is safe, given the others' place, speed
  and distance. **Follows** at junctions (`Traffic::must_give_way`, the
  clear times and `SAFETY_TIME`); **breaks** in two cases: 1.6 and 1.7.
- **Earth roads and footpaths.** 1975 art. 12.3.1(b); 2028 art. 11 §2,
  1°. A driver coming out of one gives way to all. The game has no such
  roads: not for the game today.
- **Manoeuvres give way to all.** 1975 art. 12.4; 2028 art. 14. Lane
  changes, U-turns, reversing, pulling out of or into a property or a
  parking place. New code: lists "joining or leaving the traffic" and
  moving over where a lane ends by a sign; says that turning, overtaking
  and the zipper are not manoeuvres. **Follows** for U-turns and free
  lane changes (see 3.7, 3.4); **breaks** for drives (1.1) and some lane
  changes and pull-outs (1.6).
- **Crossing a footway or cycle track.** 1975 art. 12.4bis; 2028 art. 11
  §3, 4°. **Not yet** (no footways in the sim).
- **Priority roads.** 1975 art. 12.3.1(a) with signs B9, B11, B15, B17 in
  art. 67.3; 2028 art. 11 and 65. Side roads carry B1 or B5. **Follows**:
  `Controls::gives_way_to_a_priority_road`, the road authority in
  `authority.rs`; `side_roads_give_way_to_a_priority_road`,
  `a_road_that_crosses_slower_roads_becomes_a_priority_road_from_end_to_end`.
  See `road-rules.md` 2.2.
- **Rail vehicles first.** 1975 art. 12.1; 2028 art. 11 §3, 1°. **Not
  yet** (2.2, trams).
- **Priority vehicles.** 1975 art. 37 and 38; 2028 art. 11 §3, 2° and art.
  32. **Not yet** (2.2).
- **Buses leaving a stop.** 1975 art. 39; 2028 art. 11 §3, 3°. **Not
  yet** (2.2).
- **Pedestrians and cyclists on crossings.** 1975 art. 40 and 40ter; 2028
  art. 11 §3, 5° and 6°. **Not yet** (2.2).

### 3.3 Signs and markings

- **Stop (B5) and yield (B1).** 1975 art. 12.3.1(a), 67.3, 76.1 and 76.2;
  2028 art. 11, 65 and 76. Stop at the solid line at B5; at B1 stop at the
  line of triangles if needed. **Follows** for the stop
  (`a_stop_sign_brings_drivers_to_a_stand_with_no_one_about`); **breaks**
  on rank (1.4).
- **Priority road (B9) and its end (B11).** 1975 art. 67.3; 2028 art. 65.
  **Follows** (3.2).
- **No entry (C1) and one-way roads (F19).** 1975 art. 68 and 71; 2028
  art. 66 and 69. **Follows**: lanes run one way and routes never use
  them the wrong way (`graph.rs`, `route.rs`). The signs are not drawn.
- **Turn bans (C31) and no U-turn (C33).** 1975 art. 68; 2028 art. 66. The
  player removes a way through a junction in the junction panel, which
  does the same as a C31. **Follows** in effect; no sign is drawn. No
  C33: U-turns are lawful wherever no sign or solid line forbids them.
  The sim allows them by its lane rule at dead ends, where streets meet
  and where a road only runs on, but not at slip roads or where the lane
  beside a slip road starts or ends (`road-rules.md` 2.7). The player can add one
  anywhere in the junction panel.
- **Speed limit sign (C43).** 1975 art. 68; 2028 art. 66. Every road
  kind's limit stands in for a C43 or a zone. **Follows**.
- **No overtaking (C35, C39).** 1975 art. 68; 2028 art. 66. **Not yet**: no
  road needs it, as no road lets a driver pass in the oncoming lane.
- **Roundabout (D5).** 1975 art. 2.39 and 69; 2028 art. 27 and 67.
  **Follows** (3.8).
- **Motorway (F5, F7) and built-up area (F1, F3).** 1975 art. 2.3, 2.12
  and 71; 2028 art. 2 and 69. The road kind says where a road runs
  (`catalogue::Area`). **Follows**.
- **Lane arrows (F13 signs, and arrows painted on the road).** 1975 art.
  77.1; 2028 art. 77 §1. Binding at the junction. **Follows**: `lanes.rs`,
  `Traffic::decide`; `arrows_on_a_lane_decide_where_it_leads`,
  `a_driver_in_the_wrong_lane_follows_its_arrow_and_finds_a_new_way`.
- **Solid and dashed lines.** 1975 art. 72.2 and 72.3; 2028 art. 74. Never
  cross a solid line; a dashed one may be crossed to change lanes, pass,
  turn left or make a U-turn. **Follows**: solid lines only where lanes
  part before a junction, and drivers do not cross them
  (`no_lane_change_across_the_solid_line_before_a_junction`). The middle
  line of two-way roads is dashed.
- **Stop lines.** 1975 art. 76; 2028 art. 76. **Follows**: drivers stop at
  the end of the lane (`STOP_MARGIN`).
- **Danger signs (A).** 1975 art. 66; 2028 art. 64. Warnings only: not for
  the game, beyond what a driver can see in the sim.

### 3.4 Lanes and lane changes

- **Keep right.** 1975 art. 9.3.1; 2028 art. 9 §2. **Follows**: a small
  bias in town, a strong one outside (`MobilParams::keep_right`,
  `back_right`); `outside_town_drivers_move_back_right_after_passing`.
- **Free lane choice in a built-up area.** 1975 art. 9.4; 2028 art. 9 §2,
  last paragraph. **Follows** (`catalogue::Area::Town`).
- **Several queues in dense traffic.** 1975 art. 9.5; 2028 art. 9 §3. New
  code: no longer limited to roads with four lanes or more. **Follows**:
  below `DENSE_TRAFFIC` lanes run free outside town.
- **Not the left carriageway.** 1975 art. 9.2; 2028 art. 9 §2. **Follows**
  (each carriageway is a one-way road).
- **A lane change gives way.** 1975 art. 12.4; 2028 art. 14 §1, 1°.
  **Follows** for free changes
  (`a_free_lane_change_does_not_make_the_driver_behind_brake_more_than_gently`);
  **breaks** for changes the driver must make (1.6).
- **Signal in good time.** 1975 art. 13; 2028 art. 14 §2. Nothing to
  check in the sim; not drawn (2.2).
- **Turn from the right lane, or the left.** 1975 art. 19.6; 2028 art. 19
  §2 and §3. Where lanes run free, turn right only from the right lane and
  left only from the left one. **Follows**: the default arrows in
  `lanes.rs` (`at_a_crossroads_of_wide_roads_the_kerb_lane_turns_right_and_the_inner_one_left`).
- **No lane change inside a junction.** Follows from the lane rule of
  art. 77.1 and 72. **Follows**: the sim changes lanes only on a road.
- **Rush-hour lanes and the hard shoulder.** 1975 art. 22decies; 2028 art.
  9 §4 and §5. **Not yet**; not planned.

### 3.5 Zipper merge

- 1975 art. 12bis; 2028 art. 12. In heavily slowed traffic, drivers in a
  lane that ends keep to it up to the narrowing and merge there, one from
  each lane in turn. Not at a motorway entry. New code: the same.
  **Follows**: `ZIP_SPEED`, `ZIP_AT`, `Traffic::zip_waits`;
  `in_a_jam_drivers_in_a_lane_that_ends_drive_to_its_end_before_moving_over`,
  `at_a_lane_drop_in_a_jam_the_two_lanes_take_turns`. See
  `road-rules.md` 2.11.

### 3.6 Overtaking

- **On the left.** 1975 art. 16.3; 2028 art. 17 §3. Pass a driver who has
  moved left to turn left on the right. **Follows** outside town in free
  flow (`Traffic::to_pass_on_the_left`;
  `outside_town_a_driver_does_not_pass_a_slower_car_on_its_right_in_free_flow`).
- **A faster lane is not overtaking** where lanes run free. 1975 art.
  16.2; 2028 art. 17 §2. **Follows**
  (`in_town_a_driver_may_pass_a_slower_car_on_its_right`).
- **Move back right after passing.** 1975 art. 16.6; 2028 art. 17 §6.
  **Follows** (3.4).
- **Do not speed up when overtaken.** 1975 art. 16.7; 2028 art. 17 §7.
  **Follows** in effect: IDM does not react to a car beside.
- **No overtaking at a junction with priority to the right, near a
  crossing, a hilltop or a bend with no view, on a level crossing, on a
  speed bump.** 1975 art. 17; 2028 art. 18. **Follows** by absence: no
  driver in the sim passes in the oncoming lane, and passing on roads
  with lanes each way is lane choice, not overtaking, in town. If
  overtaking on two-way roads ever comes, it needs these.
- **Trucks may not overtake in rain on wide roads.** 1975 art. 17.2.6°;
  2028 art. 18 §1, 7°. Not for the game (no weather).

### 3.7 Turning and U-turns

- **Turning right: keep to the edge, at moderate speed.** 1975 art. 19.2;
  2028 art. 19 §2. **Follows**: turn paths from the kerb lane, and drivers
  slow to each turn's `speed` (`Traffic::pace`;
  `drivers_slow_in_good_time_for_a_turn`).
- **Turning left: move left, give way to oncoming traffic.** 1975 art.
  19.3; 2028 art. 19 §3. **Follows**: `junction::gives_way`
  (`equal_roads_give_way_to_the_right_and_left_turns_to_oncoming`);
  **breaks** at drives (1.1).
- **Two opposing left turns.** No article says how they pass; both may
  turn together. **Follows**
  (`opposing_left_turners_wait_inside_nose_to_nose_and_turn_together`);
  `road-rules.md` 2.6.
- **A turning driver gives way to pedestrians and cyclists.** 1975 art.
  19.4 and 19.5; 2028 art. 19 §1. **Not yet** (2.2).
- **U-turns.** A manoeuvre: give way to all (1975 art. 12.4; 2028 art. 14
  §1, 3°). None on motorways or roads for motor vehicles (1975 art.
  21.4.2° and 22.2; 2028 art. 24 §4 and 25). Not across a solid line (1975
  art. 72.2). **Follows**: `junction::turns_back`,
  `Controls::right_of_way`; `a_u_turn_gives_way_to_everyone_it_crosses`,
  `a_motorway_has_no_u_turn`. At lights, one break (1.10). See
  `road-rules.md` 2.7.

### 3.8 Roundabouts

- **Entries give way to the ring.** 1975 art. 2.39 and 12.3.1 (by the B1
  that defines a roundabout); 2028 art. 11 §2, 3° (by the rule itself). So
  from 2028 a ring with no sign still has priority. **Follows**: the
  roundabout tool signs every entry; `roundabout_entries_yield_to_the_ring`.
- **Indicator only on the way out.** 1975 art. 19.2.1°; 2028 art. 27 §3.
  Not drawn.
- **Lanes on the ring.** 1975 art. 9.3.1 (free lane use inside); 2028 art.
  27 §1 and §2. **Follows** the 1975 code; from 2028, see 1.11. Tests
  `on_a_wide_ring_one_taking_the_first_way_out_keeps_to_the_outer_lane`
  and `on_a_wide_ring_one_going_further_moves_out_and_leaves_from_the_outer_lane`
  already go most of the way.

### 3.9 Traffic lights

- **Red, amber, green, arrows.** 1975 art. 61; 2028 art. 57. Red: do not
  pass the stop line. Steady amber: the same, unless too close to stop
  safely. Green arrow: that way only, giving way where it says. Amber
  always follows green; there is no red and amber together. **Follows**:
  `Traffic::stops_for_lights`, the phase plan in `controls.rs`
  (`lights_cycle_through_green_amber_and_red`,
  `a_driver_who_can_stop_for_red_with_hard_braking_does_so`,
  `a_driver_who_cannot_stop_for_amber_comfortably_goes_on`). One break:
  1.10.
- **No turn on red.** Only cyclists may, by B22 and B23. **Follows**.
- **Clearing a junction after the light turns.** 1975 art. 14.1; 2028
  art. 15. **Follows**: drivers waiting inside to turn left or make a
  U-turn (`a_left_turner_waits_inside_the_junction_and_clears_it_on_red`).
- **A left turn on a shared green gives way to oncoming traffic.** 1975
  art. 19.3.3°; 2028 art. 19 §3, 4°. **Follows**
  (`a_permitted_left_turn_waits_for_oncoming_traffic`).
- **Flashing amber.** 1975 art. 61 and 64; 2028 art. 57 and 62. Go with
  care; priority signs apply. **Not yet**: lights in the game never fail
  or go to flashing.
- **Lane signals over the road, bus lights, pedestrian lights.** 1975 art.
  62bis, 62ter and 61; 2028 art. 59, 60 and 61. **Not yet**.
- See `road-rules.md` 2.5 for the full story of amber, red and waiting
  inside.

### 3.10 Speed limits

| Where | 1975 (WAL) | 2028 (WAL) | 2028 (VL) | 2028 (BXL) | Game |
|---|---|---|---|---|---|
| Built-up area | 50 (art. 11.1) | 50 (art. 6 §1) | 50 (art. 9) | 30 (art. 7, 2°) | Avenue 50 |
| Zone 30, school surroundings | 30 (art. 22quater) | 30 by zone sign (2028 art. 71 §5) | the same | the same | Street 30 |
| Meeting zone (woonerf) | 20 (art. 22bis) | 20 (art. 6 §5) | walking pace (art. 11) | 20 (art. 7, 5°) | none |
| Outside, ordinary road | 90 (art. 11.2.2°) | 90 (art. 6 §2, 2°) | 70 (art. 8, 2°) | 70 (art. 7, 1°b) | Country road 90 |
| Motorway, divided 2x2 road | 120 (art. 11.2.1°) | 120 (art. 6 §2, 1°) | 120 (art. 8, 1°) | 120 (art. 7, 1°a) | Motorway 120 |
| Truck over 3.5 t, motorway | 90 (art. 11.2.1°a) | 90 (art. 7 §1, 1°) | 90 (art. 12 §1, 2°) | 90 | Breaks (1.3) |
| Truck over 7.5 t, other road outside | 60 (art. 11.3.2°) | 60 (art. 7 §1, 4°) | 70, the road's limit (art. 12 §1, 2° allows 90) | 60 (art. 8, 2°) | Breaks (1.3) |
| Bus, outside, ordinary road | 75 (art. 11.3.1°) | 75 (art. 7 §1, 3°) | 70, the road's limit | 70 (art. 8, 1°) | none |

- **The road kinds.** Street 30 drives as a zone 30; Avenue 50 is the
  default in town; Boulevard and the three-lane one-way at 70 are lawful
  with a C43; the ring of a roundabout at 30 likewise. **Follows**:
  `catalogue::ROADS`.
- **Drivers keep to the limit.** 1975 art. 10 and 11; 2028 art. 10 §1.
  **Follows**: drivers want the limit times their class's factor, never
  more (`Traffic::decide`). For trucks: 1.3.
- **Adapted speed: bends, turns, a lower limit ahead.** 1975 art.
  10.1.1°; 2028 art. 10 §1. **Follows** (`Traffic::pace`;
  `drivers_slow_in_good_time_for_a_bend_and_a_lower_limit`).
- **Stop for a foreseeable obstacle.** 1975 art. 10.1.3°; 2028 art. 10 §2.
  **Follows** in car following (IDM); **breaks** at junctions (1.7).
- **No needless slow driving or sudden braking.** 1975 art. 10.2; 2028
  art. 10 §4 and §5. **Follows** in effect: the demo test counts hard
  stops (`demo_town_traffic_flows_without_emergency_stops`).
- **Motorway least speed: 70 km/h.** 1975 art. 21.2; 2028 art. 24 §1, 2°
  (vehicles that cannot reach 70 are barred). **Follows**: every class
  can.

### 3.11 Following distance

- **A safe gap.** 1975 art. 10.1.2° ("sufficient"); 2028 art. 10 §3 (at
  least 2 s on roads above 50 km/h). **Follows** the 1975 code; breaks the
  new one (1.11).
- **Trucks: 50 m outside town, 15 m on bridges.** 1975 art. 18.1 and 18.2;
  WAL art. 14; VL keeps the bridge rule. **Breaks** (1.5).

### 3.12 Junctions you cannot leave

- 1975 art. 14.2; 2028 art. 15. Do not enter a junction, even on green,
  if you would be stopped in it. The same for level crossings and
  pedestrian crossings. **Follows**: `Traffic::room_to_leave`;
  `a_junction_whose_way_out_is_full_stays_clear_and_the_crossing_traffic_keeps_moving`.
  See `road-rules.md` 2.12.

### 3.13 Motorways and roads for motor vehicles

- **Who may use them.** 1975 art. 21.1 and 22.1; 2028 art. 24 §1 and 25.
  Only motor vehicles that reach 70 km/h. **Follows**: the game has no
  others.
- **Join and leave only where built for it.** 1975 art. 21.1; 2028 art. 24
  §1. **Breaks** (1.2, 1.8).
- **Joining traffic gives way.** 1975 by the B1 on the slip road; 2028
  art. 11 §2, 2°. **Follows**
  (`a_road_that_joins_a_motorway_gives_way_to_it`).
- **No U-turn, no reversing, no driving against the traffic, no stopping
  or parking.** 1975 art. 21.4; 2028 art. 24 §4 and art. 21. **Follows**
  for U-turns and direction; **breaks** for stopping (1.2).
- **Trucks and buses on three lanes or more.** 1975 art. 21.3 (two right
  lanes); 2028 art. 24 §3 (not the leftmost). **Follows** the 1975 code
  (`outside_town_trucks_keep_to_the_two_right_lanes`).
- **Speed.** 3.10.
- **Roads for motor vehicles (F9).** The same bans as a motorway (1975
  art. 22; 2028 art. 25). The game has none.

### 3.14 Stopping and parking, drives

- **Rules for stopping and parking.** 1975 art. 23 to 27; 2028 art. 20 to
  22. **Not yet** (2.2).
- **Into and out of a property.** 1975 art. 12.4; 2028 art. 14 §1, 4°.
  **Breaks** (1.1).
- **Letting a driver out.** No rule asks it; a driver may give up their
  right of way when it is safe. **Follows** (`Traffic::letting_out`).

### 3.15 Buses and trams

**Not yet**: see 2.2. Articles: 1975 art. 12.1, 15.4, 16.9, 39, 39bis,
62ter, 63, 72.5; 2028 art. 11 §3 (1° and 3°), 16 §4, 17 §8, 60, 69 (F17,
F18).

### 3.16 Priority vehicles

**Not yet**: see 2.2. Articles: 1975 art. 9.8, 37, 38; 2028 art. 11 §3,
2°, art. 13 and art. 32.

### 3.17 Pedestrians, cyclists, mopeds, motorcycles

**Not yet**: see 2.2. Articles: 1975 art. 19.4, 19.5, 40, 40bis, 40ter,
42, 43; 2028 art. 11 §3, 19 §1, 33 to 37. Motorcycles may ride between
queues in a jam at no more than 50 km/h and 20 km/h faster than the queue
(2028 art. 17 §2, 6°; WAL art. 7 §2; VL art. 13): only if motorcycles come.

### 3.18 Level crossings and tunnels

**Not yet**: see 2.2. Articles: 1975 art. 17.2.1°, 20, 24, 64; 2028 art.
18 §1, 1°, 21, 23 and 62.

### 3.19 Zones

**Not yet**, but for Street 30 as a zone 30: see 2.2. Articles: 1975 art.
2.32, 2.37, 22bis to 22undecies; 2028 art. 26, 28 to 31, 71; and the
regional speed articles in 3.10.

### 3.20 Trucks and heavy vehicles

- Speed: **breaks** (1.3). Spacing: **breaks** (1.5). Lanes on motorways:
  **follows** (3.13). Rain: not for the game.
- Loading, masses, dimensions, exceptional transport, dangerous goods:
  1975 art. 45 to 48bis; WAL ch. 4 and 8; VL ch. 4; BXL ch. 4. Not for the
  game, except signs that bar some trucks from a road (2.1, lorries).

### 3.21 Towing and trains of vehicles

1975 art. 49; 2028 art. 40. Not for the game: no vehicle tows another.

### 3.22 Lights, indicators, horn, weather

1975 art. 13, 29 to 33; 2028 art. 14 §2, 44 to 48. Nothing in the sim; see
2.2 for drawing indicators. Weather: not for the game.

### 3.23 Breakdowns, accidents, works

1975 art. 51, 52, 78; 2028 art. 52 and the works signs. The sim has no
breakdowns or crashes. A road closed for works is "a road closed for a
day" (2.1).

## 4. Not for the game

These articles are about things the game does not show. They need no
check:

- Police and signallers' orders: 1975 art. 3 and 4; 2028 art. 3 to 5.
- Drivers' fitness, licences, drink: 1975 art. 8; 2028 art. 8.
- Seats, seat belts, child seats, helmets: 1975 art. 35 and 36; 2028 art.
  41 to 43.
- Mirrors, aerodynamic devices, tail lifts: 1975 art. 34, 34bis, 47bis;
  2028 art. 49 to 51.
- Loading, dimensions, masses, exceptional and dangerous transport: 1975
  art. 45 to 48bis; regional codes.
- Groups, processions, military convoys, races, folklore vehicles: 1975
  art. 18.3, 18.4, 41, 43bis, 43ter, 50, 56bis; 2028 art. 38, 39, 53.
- Animals, carts, horse-drawn vehicles, towpaths: 1975 art. 10.3, 53 to
  56; 2028 art. 36.
- Equipment of vehicles, cycles and personal transport: 1975 art. 81 to
  83; 2028 art. 81 to 83.
- Ports, airports, thaw limits, tests: 1975 art. 57 to 59/1; 2028 art.
  54 and 55.
- Paid and time-limited parking, parking discs, wheel clamps: regional
  codes. Only if parking comes, and then only as a cost to the player.

## 5. Article numbers, old and new

For updating the names in comments and tests when the new code comes in.

| Rule | 1975 | 2028 |
|---|---|---|
| Definitions | 2 | 2 |
| Which rule wins | 6 | 6 |
| Place on the road, keep right, lanes | 9 | 9 |
| Rescue corridor | 9.8 | 13 |
| Speed | 10, 11 | 10, 24 §2, regional codes |
| Right of way | 12 | 11 |
| Zipper | 12bis | 12 |
| Manoeuvres | 12.4 | 14 |
| Signalling a manoeuvre | 13 | 14 §2 |
| Clearing a junction | 14 | 15 |
| Passing oncoming traffic | 15 | 16 |
| Overtaking | 16 | 17 |
| No overtaking | 17 | 18 |
| Gap between vehicles | 18 | 10 §3, regional codes |
| Turning | 19 | 19 |
| Level crossings | 20 | 23 |
| Motorways | 21 | 24 |
| Roads for motor vehicles | 22 | 25 |
| Meeting zones | 22bis | 26 |
| Roundabouts | 2.39, 12.3.1, 19.2 | 11 §2, 27 |
| Zones and special streets | 22ter to 22undecies | 28 to 31, 71 |
| Stopping and parking | 23 to 27 | 20 to 22 |
| Priority vehicles | 37, 38 | 11 §3, 32 |
| Buses leaving a stop | 39 | 11 §3, 3° |
| Pedestrians | 40, 42 | 33, 34 |
| Cyclists | 40ter, 43 | 35, 37 |
| Lights (signals) | 61 to 64 | 57 to 62 |
| Signs | 65 to 71 | 63 to 72 |
| Markings | 72 to 77 | 73 to 77 |
