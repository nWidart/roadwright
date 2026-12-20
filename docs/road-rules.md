# Belgian road rules in the simulation: research and plan

Written 2026-12-11. File names and line numbers below refer to the
source at the time of the research. The junction rules for moving traffic
now live in [world/give_way.rs](../sim/src/world/give_way.rs) and lane
changes in [world/changing_lanes.rs](../sim/src/world/changing_lanes.rs).

The owner wants the cars to follow Belgian road law by default, everywhere.
This doc gives each rule with its article and an official link, says what
the sim does today, names the gap, and proposes a change with the test
that would prove it. The plan at the end puts the changes in order.

Pedestrians and cyclists are not in the sim, so their rules are left out
except for a short note at the end.

Every step of the plan is now built. The "sim today" parts below tell how
the sim was before each step, unless they say a step is done. For the
whole code by topic, how the sim measures up to it now, and what is left
to do, see [`road-code.md`](road-code.md). The official texts are in
[`law/`](law/README.md).

## 1. Which code applies

The Royal Decree of 1 December 1975 (Code de la route, Wegcode) applies
today, and all article numbers below are from it.

The new Code de la voie publique (Code van de openbare weg, Royal Decree of
3 June 2024) is not in force yet. It was due on 1 September 2026, then
moved to 1 June 2027. On 9 December 2026 the ministers announced a further
move to 1 January 2028, which no decree carries yet. The new code numbers
its articles differently: priority is art. 11, zipper art. 12, manoeuvres
art. 14, clearing junctions art. 15, turning art. 19, roundabouts art. 27,
lights art. 57. When it comes into force, the article names in tests and
comments need updating, but the rules below barely change.

- 1975 code, consolidated:
  [codedelaroute.be](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu)
- New code:
  [codedelaroute.be](https://www.codedelaroute.be/fr/reglementation/2024005817~0mocswfbry)
- Dates:
  [mobilit.belgium.be](https://mobilit.belgium.be/fr/route/conduire/code-de-la-voie-publique),
  [wegcode.be news of 9 Dec 2026](https://www.wegcode.be/nl/nieuws/inwerkingtreding-code-van-de-openbare-weg-uitgesteld-naar-1-januari-2028~rwhv37f9tm)
- Where signs go (Ministerial Decree of 11 October 1976):
  [wallex.wallonie.be](https://wallex.wallonie.be/eli/arrete/1976/10/11/1976101105)

Below, "the code" means the 1975 code. Each link goes to its article on
codedelaroute.be. "Confirmed" means the article was read in the
consolidated text. "Not confirmed" means it was not found there.

## 2. The rules, rule by rule

### 2.1 Default right of way: priority to the right

**The law.**
[Art. 12.3.1](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#o8jnpzpdda)
(confirmed): every driver gives way to the one coming from their right.
This does not apply to a driver inside a roundabout, or to one coming from
the right the wrong way up a one-way road.

A driver gives way to everyone on the road they enter in two cases:

- they come out of a road with a B1 (yield) or B5 (stop) sign;
- they come out of an earth road or a footpath.

Other rules in the code:

- Art. 12.4: coming out of a private property or a parking place is a
  manoeuvre, and the driver gives way to everyone (see 2.7).
- Art. 12.5: a driver who must give way may go on only "without risk of
  an accident, given the position, speed and distance of the others".
  The code has no other definition of "give way". The common reading,
  that nobody may be made to brake or swerve, comes from the courts and
  is not confirmed in the code.
- [Art. 6](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#c5dt5pkwaz):
  police beat lights, lights beat signs, and signs beat the rules.
  Working lights cancel priority signs on the same road.

The rule has no exception for a T-junction, and none for the wider road.
[Art. 2.9](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#ugbqbbunmj)
defines a junction as any place where two or more public roads meet. So
with no sign, a driver coming out of the stem of a T from the right has
priority over the through road. This reading follows from the text; no
official FAQ was found that says it in so many words.

A driver from the right keeps priority even after they have stopped. The
code has no rule that the first to arrive goes first.

**The sim today.** `junction::gives_way`
([junction.rs:121](../sim/src/junction.rs)) checks these rules in order:

1. A driver who joins from a one-way slip road straight into a lane of a
   road gives way to traffic on that road (junction.rs:127-136).
2. The road with the lower speed limit gives way (junction.rs:137-143).
3. At a T, the road that ends gives way to the road that carries on
   (junction.rs:144-150).
4. Priority to the right (junction.rs:151-156).
5. Of two oncoming drivers, the one turning further left gives way
   (junction.rs:157-160).
6. A fixed order by lane settles the rest (junction.rs:161-162).

Signs come before all of these: `Controls::gives_way`
([controls.rs:513](../sim/src/controls.rs)) and `standing`
(controls.rs:500-507). In traffic, `must_give_way`
([world.rs:2141](../sim/src/world.rs)) adds two rules before the ones
above:

- A driver who is too close to stop comfortably goes first
  (world.rs:2222-2247).
- Between two drivers who are both holding back, the one who stopped
  first goes first (`gives_way_to`, world.rs:2302-2313).

Drivers coming out of a building's drive wait for a gap
(world.rs:2924 and the tests near it).

**The gaps.**

- The lower speed limit rule (2) has no basis in law.
- The T-junction rule (3) has no basis in law. It makes the through road
  behave as if the stem had a B1 sign.
- The "first to stop goes first" rule in `gives_way_to` is the North
  American four-way stop. Under 12.3.1, a driver on the left who has been
  waiting still gives way to one who arrives later from the right. That
  order is needed only to break a deadlock, such as four cars at a
  crossroads of equal roads.
- The "too close to stop" rule is fine. It models 12.5 from the other
  side: the driver who should give way does not go when going is unsafe.

**Proposed change.**

- Remove rules 2 and 3 from `junction::gives_way`. Priority then comes
  from signs and priority roads (2.2) only, and the rest is priority to
  the right.
- Keep rule 1 for now. On a motorway, joining traffic always gives way
  (see 2.10). On a town road the slip road should really carry a B1 sign:
  the road tool can put one there when it builds the slip road, as the
  roundabout tool does.
- In `gives_way_to`, use the order of stopping only when the rules go in
  a circle. That is, when every driver holding back gives way, by the
  rules, to another who is also holding back.

This must not ship before 2.2. Without priority roads, every main road in
an existing town would start giving way to side streets on its right.

**Tests.**

- `equal_roads_give_way_to_the_right_whatever_their_speed`: a crossroads
  of a 50 and a 30 road with no signs. The 50 road gives way to the 30
  road on its right.
- `at_a_t_junction_with_no_sign_the_stem_from_the_right_goes_first`.
- `a_driver_from_the_right_goes_first_though_one_on_the_left_stopped_earlier`:
  in the world, the driver on the left stands at the line waiting for
  crossing traffic. A driver from the right arrives later. When the way
  clears, the driver from the right goes first.
- `four_drivers_arriving_together_do_not_wait_for_ever`
  (world.rs:4089) must keep passing: the order of stopping still breaks
  that deadlock.
- Rename `slower_road_gives_way_whatever_the_side`
  (junction.rs:415) and
  `a_side_road_that_turns_into_a_road_is_no_slip_road_and_the_faster_road_goes_first`
  (junction.rs:481) to versions that use priority roads.

### 2.2 Priority roads (B9) and how the game could mark one

**The law.**
[Art. 67.3](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#lqk1sji5wn)
(confirmed) names the signs: B9 "priority road", B11 "end of priority
road", B15 "priority at the next junction", and B17 "junction with
priority to the right". The priority itself comes from art. 12.3.1(a):
the side roads carry B1 or B5.

The Ministerial Decree of 11 October 1976 (confirmed) says where the signs
go:

- Art. 8.5: B9 goes at the start of the priority road and is repeated
  after each junction. It is used only where the crossing roads carry B1
  or B5. It is never used inside a roundabout.
- Art. 8.6: where a road stops being a priority road, the rule at that
  junction must be shown by B1, B5 or B17.
- Art. 8.10: priority signs are used only where priority to the right
  would harm flow or safety.

The code puts no limit on a driver on a priority road. Art. 17.2.2°b
forbids overtaking at a junction only to the drivers who must give way.

**The sim today.** There is no priority road. The player can put a stop
or yield sign on each road into a junction
([controls.rs:243](../sim/src/controls.rs); UI in `app/src/junctions/junction.ts`).
The lower speed limit rule (2.1) plays the part of a priority road
without any sign.

**The gap.** Without a way to mark a whole road as the priority road, the
player would have to put a sign at every side road. That is too much work
once the speed rule goes.

**Proposed change.**

- Add a "priority road" mark to a road (a `Segment` flag), drawn with the
  B9 diamond. At each node, any road into the node without the mark
  counts as having a B1 sign, unless it has a B5 sign of its own. Work
  this out when asked, in `Controls::standing`, from the marks on the
  roads at the node. Do not store it per junction (AGENTS.md).
- Where two marked roads meet, the usual rules decide between them, as in
  real life where the priority road turns. The junction panel could warn
  the player about this.
- When a road is cut in two, both pieces keep the mark, as signs do now
  (`Controls::carry`, controls.rs:527).
- How the mark gets there is the owner's choice:
  - (a) the player sets it by hand with the road tool;
  - (b) the road tool marks a road as the priority road when it crosses
    slower roads, as a road authority would. The player can take the mark
    off.

  (b) keeps today's look in towns, and the rule in the sim stays pure.
  I recommend (b).
- When loading an old save, mark each road that the speed rule gave
  priority, so that existing towns flow as before.

**Tests.**

- `side_roads_give_way_to_a_priority_road`.
- `a_stop_sign_on_a_side_road_of_a_priority_road_still_asks_for_a_stop`.
- `two_priority_roads_that_meet_give_way_to_the_right`.
- `a_priority_road_cut_in_two_keeps_its_mark`.
- A save test: `an_old_save_marks_the_faster_road_as_priority_road`.

### 2.3 Stop (B5) and yield (B1)

**The law.**

- Art. 12.3.1(a) (confirmed): a driver coming out of a road with a B1 or
  B5 sign gives way to everyone on the road they enter.
- [Art. 76.1 and 76.2](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#9abqsaiamn)
  (confirmed): at B5, stop at the solid line. At B1, stop at the line of
  triangles if needed.
- Art. 6.3 (confirmed): working lights cancel these signs.

**The sim today.** This matches the law:

- signs come first (controls.rs:513-521);
- a stop sign makes the driver stand at the line first
  (world.rs:2174-2178);
- signs do not count at a node with lights (controls.rs:223-226).

**The gap.** None of substance. Between two roads that both carry a B1,
the sim falls back on the usual rules. The code does not say otherwise.

**Change.** None. Name the articles in the comments and tests that are
there.

### 2.4 Roundabouts

**The law.**

- Art. 2.39 (confirmed): a roundabout is a one-way road round a central
  island, marked with D5 signs, whose entries carry B1 or B5.
- Art. 12.3.1 (confirmed): a driver inside the roundabout keeps priority
  over the driver on their right. So the ring has priority only because
  the entries carry signs. A ring without B1 on its entries is no
  roundabout in law, and priority to the right applies there.
- [Art. 9.3.1](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#um51jthakn)
  (confirmed): inside the ring a driver need not keep right. They follow
  the lane markings and may use the lane best suited to their exit.
- [Art. 19.2](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#96so4qt3uv)
  (confirmed): no indicator when going in; an indicator when going out.
- Leaving from an inner lane: the 1975 code says nothing (confirmed). The
  new code's art. 27 §1 will settle it from 2028. A driver may use a lane
  other than the right one only if they do not take the first exit. They
  may not move into the right lane of the ring before they have passed
  the first exit.

**The sim today.**

- The ring is one lane, one way, anticlockwise (roundabout.rs:7-8,
  roundabout.rs:429), with a 30 km/h limit (roundabout.rs:48).
- The roundabout tool puts a yield sign on every entry
  ([wasm/src/junctions.rs:470-485](../wasm/src/junctions.rs)), so the ring
  has priority by the signs, as the law has it.
- If the player removes a sign, the ring gives way to that entry. Today
  the speed rule does this (ring 30, roads 50). After 2.1, priority to
  the right does the same, which is the lawful result.
- A driver who misses their exit goes round again (world.rs:1803-1813).
- The upgrade tool can make a ring of avenues: it stays one-way, with
  two lanes. Drivers leave the ring only from the lane by the kerb, which
  is the only lane that turns off by the lane rule (`lanes.rs`). They
  move to the lane that leads their way before each exit, as on any road
  in town, and that move is a lane change that gives way (12.4).

**The gap.** None under the 1975 code. Inside the ring it lets drivers
use the lane best suited to their exit (9.3.1), which the sim does. The
rule that nobody moves into the right lane before the first exit is in
art. 27 of the new code, which is not in force before 2028.

**Change.** Left out of step 11 (section 3), for the reasons above: the
two-lane ring already follows the code in force, and the ring is a town
road with free lane choice. When the new code comes in:

- drivers for the first exit keep to the right lane;
- the others may use any lane;
- nobody moves into the right lane before passing the first exit, as
  art. 27 of the new code says;
- a driver leaving from an inner lane gives way to one beside them
  (art. 12.4).

Test for later: `on_a_two_lane_ring_drivers_for_the_first_exit_keep_right`.

### 2.5 Traffic lights

**The law.**

- [Art. 61.1](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#mg2xcgfomk)
  (confirmed):
  - red: do not cross the stop line;
  - steady amber: the same, unless the driver is so close when it comes
    on that they cannot stop safely. Then they may cross only if they put
    no one in danger;
  - arrows apply to the directions they show;
  - a green arrow lit beside a red or amber light allows its direction,
    giving way to others.
- There is no general right turn on red for cars. Only the B22 and B23
  signs let cyclists turn right or go straight on red, giving way.
- [Art. 62](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#p9cuz77gbo)
  (confirmed): a lone green left arrow at the far side of the junction
  means oncoming traffic has red.
- [Art. 14.1](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#3mttvee6hj)
  (confirmed): a driver already inside a junction with lights may clear
  it when the light turns.
- Turning on green follows the usual turning rules: a left turn gives way
  to oncoming traffic (art. 19.3).

**The sim today.**

- One rule says who stops for their light (`stops_for_lights`,
  world.rs:2630). A driver stops for amber if they can do so at 3 m/s² or
  less (`STOP_FOR_LIGHTS`), and for red if they can with hard braking.
  This matches 61.1.2°.
- The same rule is used for the driver themselves (world.rs:2520), for
  the others they might give way to (world.rs:2563, 2735), for those a
  driver waiting inside the junction looks out for (world.rs:2991), and
  for whether a driver may move up into the junction (world.rs:2956). So
  a driver and those who wait for them always agree. A driver who will
  stop for their light is not going, and nobody waits for them. No turn
  on red: this matches the law.
- A left turn on a shared green gives way to oncoming traffic
  (controls.rs:440-456). This matches.
- A driver turning left, or making a U-turn, on a shared green moves up
  into the junction and waits there for a gap, then clears it when the
  light turns (art. 14.1; design note below). A driver who waits at the
  line stops for amber like anyone else.
- One exception does not match: a U-turner from a road with one lane each
  way has no room to wait inside (the oncoming lane comes within 1.25 m
  of the line, less than `LEAST_WAY_IN`). Standing at the line, they go
  on amber while the traffic they waited for stops. By 61.1.2° they
  should stop. Without this, a U-turner facing a steady stream would
  never get through, as they give way to everyone (art. 12.4).

**The gaps.**

- The U-turner at the line on a narrow road goes on amber, as above. To
  match the law they would need a place to wait in the junction, which
  would mean a wider turn path for U-turns.

**Proposed changes.**

- (Small) On red, allow braking up to `HARD_BRAKING`; keep 3 m/s² for
  amber. Test:
  `a_driver_who_can_stop_for_red_with_hard_braking_does_so`.
- (Larger) A driver turning left on a shared green moves up to a waiting
  place inside the junction, past the line, when the lane they leave by
  has room (14.2). From there they may clear the junction on amber or red
  (14.1). At most one or two cars wait there at a time. `go_on_amber`
  then goes. This touches the rule that "nobody stops inside a junction"
  (world.rs:48-50), so it needs its own design note first. Test:
  `a_left_turner_waits_inside_the_junction_and_clears_it_on_red`, and
  `a_driver_still_before_the_line_stops_for_amber`.

**Design note: waiting inside the junction (step 10, built).**

- *Who.* A driver turning left or making a U-turn at lights, on a green
  they share with traffic they give way to (a permitted green, not their
  own arrow). Only the first from their lane: one waits inside per lane,
  and the next waits at the line. Not at junctions without lights, and
  not on any other movement: for those the box rule (2.12) stays as it
  was.
- *When.* On that green, when they would otherwise hold back at the line
  for oncoming traffic, there is room on the lane they leave by (art.
  14.2), and nobody but those they give way to is in their way up to the
  waiting place. On amber only if they cannot stop comfortably (61.1.2°);
  a driver who can stop for amber stops at the line, even one who has
  waited there for a gap, unless they make a U-turn with no place to wait
  inside. The stand-in from step 3 (`go_on_amber`) is gone.
- *Where.* As far along their turn as keeps the middle of their front
  2.5 m from the path of every movement they give way to on that green
  (`WAITING_CLEARANCE`). It is worked out when asked, from the turn paths
  and the phases, never kept. Where that place is less than 2 m past the
  line (`LEAST_WAY_IN`), they wait at the line as before. At a plain
  crossroads of two-way streets it is about 4 m in, on the middle line of
  the road they cross. A U-turn from a road with two lanes each way waits
  about 5 m in. One from a road with one lane each way has no such place
  and waits at the line, and goes from there on amber (see above).
- *Waiting.* The waiter goes on when nobody they give way to is in the
  junction or could come before they are clear. Their own light no longer
  counts (14.1). Oncoming drivers on red do not come, nor do those who
  stop for amber, so a waiter facing a steady stream clears on amber or
  red, when the stream stops.
- *Who waits for whom.* Those the waiter gives way to pass in front of
  them, as if they were not there. Everyone else, above all cross traffic
  when its light turns green, counts the waiter as in the junction and
  waits until they are clear. On the lane the waiter leaves by, others
  count them as already there, so nobody takes the room the waiter needs
  and leaves them stuck in the junction.
- *A late gap.* A left turner who went in on a gap, and finds that one
  they give way to went in at the same moment, now stops at the waiting
  place rather than being stopped dead at the line. This is the last
  resort that keeps paths from crossing: it stops a driver at the
  furthest safe place they have, the waiting place if the junction is
  free up to there, else the line.
- *Caught by the light.* One moving up to the waiting place who is too
  near the line to stop when the light turns amber waits inside all the
  same, and goes on only when nobody they give way to could come. Before,
  they drove on through, and an oncoming driver too near to stop for
  amber was stopped dead at the line.

How it measured, against `main`, on a busy crossroads with lights and a
quarter of drivers turning left: the same throughput or better at every
load but one, where it was 0.3% less (up to 7% more cars through when
the junction is full), no hard stops, and no lock. The player's kept
towns have no lights, so they run exactly as before.

With U-turns waiting inside too, on the same crossroads over 1800 s with
one driver in five making a U-turn: as many cars through as `main` or
more at every load, up to 1.7 times as many with two lanes each way,
where on `main` U-turners stood at the line. Without U-turns the count is
the same as `main`, or up to 2.5% more. No hard stops; `main` had one
in each of two runs.

### 2.6 Turning left, and two opposing left turns

**The law.**
[Art. 19.3](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#96so4qt3uv)
(confirmed): the driver turning left:

- moves left on a two-way road without hindering oncoming drivers;
- gives way to oncoming drivers on the road they are leaving;
- turns at a moderate speed.

Two opposing left turns: no article says how they pass each other (not
confirmed).
[Art. 15.1](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#mg2amk0cfl)
says oncoming drivers pass each other keeping right. A press article
([RTBF](https://www.rtbf.be/article/securite-comment-se-croiser-dans-un-carrefour-10854733),
not official) reads this as: they pass driver's side to driver's side,
each going round the other, unless markings say otherwise. Either way they
may turn at the same time.

**The sim today.**

- The left turn gives way to oncoming traffic going straight on and to
  oncoming right turns (junction.rs:157-160; test at junction.rs:359-372).
  This matches.
- Opposing left turns do not conflict, so they go together
  (junction.rs:227-228). This matches the law, which lets them turn at the
  same time.
- The drawn paths pass each other side by side. Whether they should look
  like "in front of" or "round" each other is a drawing question only.

**The gap.** None that changes flow.

**Change.** None. The owner asked for whichever looks most natural and
logical. With step 10 the two wait inside the junction nose to nose, each
short of the other's oncoming lane, and turn together when the oncoming
traffic stops, passing in front of each other. That keeps the paths they
have, needs no rule for who goes first, and is how most junctions without
markings are driven. Going round each other would make the paths cross,
so one would have to wait for the other.

### 2.7 U-turns

**The law.**

- Art. 12.4 (confirmed): a U-turn is a manoeuvre, and the driver gives
  way to all other road users. Its list of manoeuvres also names lane
  changes, crossing the road, leaving or entering a parking place,
  coming out of a property, and reversing.
- [Art. 21.4.2°](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#koe1mmxrxy)
  and
  [art. 22.2](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#th29jmkqia)
  (confirmed): no U-turns on motorways and on "routes pour automobiles".
- Sign C33 forbids U-turns up to and including the next junction.
- Art. 72.2 (confirmed): a U-turn may not cross a solid line.

**The sim today.**

- Nobody turns round where the player did not ask for it (`lanes.rs`).
  By the lane rule a driver turns back along their road at a dead end,
  from every lane, and from the lane next to the middle where two streets
  or more meet, as at a crossroads or a T junction, or where the road only
  runs on, as where it was drawn in two clicks or where an avenue gains or
  drops a lane. Not where a slip road leaves or joins it, nor anywhere
  along the lane beside a slip road, from where it starts or ends to the
  slip road, even over several pieces of road, nor where a two-way road
  splits into two one-way roads. A junction of streets along that lane
  keeps its U-turn. A road that runs back beside the road in,
  within 30 degrees of the way a driver came, is no way to go. A road
  that heads back within 60 degrees is no way to go from one one-way road
  into another, as at a crossover, nor onto or off a slip road, as onto a
  slip road for the traffic the other way. Either stays only where it is
  the only way out, and never on a motorway. A turn back between two-way
  roads at more than 30 degrees, or from a one-way street across a road,
  stays a turn. The law allows a U-turn anywhere no sign or solid line
  forbids it; the game keeps to the places a player would expect one. The player can still join any lanes by hand
  in the junction panel. Tests in `lanes.rs`:
  `nobody_turns_round_where_a_slip_road_leaves_or_joins_a_two_way_road`,
  `at_a_crossover_of_two_one_way_roads_every_lane_goes_straight_on`,
  `drivers_still_turn_round_at_a_dead_end_and_where_two_streets_meet`,
  `a_street_that_runs_back_beside_the_road_in_is_no_way_to_go`,
  `nobody_turns_round_anywhere_along_the_lane_beside_a_slip_road`
  and the others beside them.
- A U-turning driver gives way to everyone who does not also turn back,
  first in `junction::gives_way` (junction.rs:122) and before any sign in
  `Controls::right_of_way` (controls.rs:573).
- At lights, a U-turn goes on the shared green of its road, giving way,
  and on the left turns' own phase where there is one, where nothing
  crosses it (`plan`, controls.rs:655). In phases set out by hand, a lane
  gets green or red for every way out of it at once, so the U-turn goes
  with the other turns from its lane.
- On a shared green, a U-turner waits inside the junction for a gap and
  clears it when the light turns, as a left turner does (2.5,
  `waiting_place`, world.rs:2913). From a road with one lane each way
  there is no room for that: they wait at the line and go on amber, while
  the traffic they waited for stops (`stops_for_lights`, world.rs:2630).
- (Step 11) A motorway is laid one carriageway at a time, each a one-way
  road, so it has no lane back to turn into. Where both carriageways end
  at one node, the lane rule never joins one to the other, as a road that
  heads back is no way to go on a motorway (`lanes.rs`). So
  nobody turns round on a motorway (21.4.2°), and no mark is needed. Tests:
  `a_motorway_has_no_u_turn` in `junction.rs` and
  `the_carriageways_of_a_motorway_that_end_together_are_not_joined` in
  `lanes.rs`. Only connections the
  player sets by hand in the junction panel could still join the two.

**The gap.** None known. Motorways need no "no U-turn" mark (see above).

**Tests.** `a_u_turn_gives_way_even_to_a_road_with_a_sign` and
`a_u_turn_goes_on_the_protected_green_of_the_left_turns_from_its_road`
(controls.rs), and `a_u_turner_at_lights_gets_through` (world.rs).

### 2.8 Keep right, and free lane choice in built-up areas

**The law.**
[Art. 9](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#um51jthakn)
(confirmed):

- 9.3.1: keep as close as possible to the right edge.
- 9.4: in built-up areas only, a driver may use the lane best suited to
  where they are going. This holds on a one-way road with lanes, and on a
  two-way road with two or more lanes each way.
- 9.5: in dense traffic, traffic may run in several queues: on one-way
  roads, on two-way roads with four or more lanes, and under lane
  signals.
- 9.2: on a road with two or three separate carriageways, do not use the
  left one.
- Art. 21.3: on motorways with three or more lanes, trucks over 3.5 t and
  buses keep to the two right lanes.

**The sim today.**

- MOBIL has a small keep-right bias, `keep_right: 0.2` m/s²
  ([mobil.rs:20](../sim/src/mobil.rs), mobil.rs:86-91).
- Drivers pick a lane that leads their way before a junction
  (world.rs:1925-1954).
- (Step 11) Each kind of road says where it runs, as an `Area` in
  [catalogue.rs](../sim/src/catalogue.rs): `Town`, `Country` or
  `Motorway`. The Highways tab holds the country road (90 km/h, one
  lane each way), expressways (90 km/h) and motorways (120 km/h). Each
  carriageway of an expressway or motorway is a separate one-way road
  with two or three lanes. The other tabs hold town roads.
- No two kinds of road with the same speed limit run in different areas,
  so `Segment::area` works the area out from the limit of a road. Nothing
  more is stored, the save format did not change, and a road keeps its
  area through every edit, as it keeps its limit.
- (Step 11) Outside town, MOBIL moves a driver right even for a small
  loss: a change to the right needs `back_right` = 0.3 m/s² less gain
  there, on top of `keep_right`. So a driver moves back right after
  passing (9.3.1, 16.6). It stays below twice the threshold, so that no
  gain is enough to move a driver both left and back right. Test:
  `outside_town_drivers_move_back_right_after_passing` in
  `world_country_tests.rs`, which also checks that in town the driver
  stays in the left lane, as now.
- (Step 11) Outside town, a truck does not move by choice into a lane
  beyond the two on the right (21.3). This also applies to the three-lane
  expressways and motorways in the road tool. Test:
  `outside_town_trucks_keep_to_the_two_right_lanes`.

**The gap.** Small. Every multi-lane road in the game (Avenue, Boulevard,
two- and three-lane one-ways) falls under 9.4 if the town counts as built
up. There, free lane choice is the law, and the light keep-right bias is
fine.

**Proposed change.**

- Say in the code that every road is in a built-up area.
- When the game gets roads outside town (a rural road or a motorway),
  give the road type an "outside built-up area" flag. On those roads:
  - use a much stronger keep-right bias;
  - no free lane choice;
  - trucks keep to the two right lanes on roads with three or more lanes.

Test for later: `outside_town_drivers_move_back_right_after_passing`.

### 2.9 Overtaking only on the left, and dense traffic

**The law.**
[Art. 16](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#cmkztstawj)
(confirmed):

- 16.3: overtake on the left. Overtake on the right a driver who has
  signalled a left turn and moved left.
- 16.2: where 9.4 or 9.5 applies (built-up areas, dense traffic) or
  signs F13/F15 do, one lane going faster than another is not
  overtaking.
- 16.6: move back right after overtaking.
- 16.7: a driver being overtaken must not speed up.

[Art. 17](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#6hxotehopv)
(confirmed) forbids overtaking at junctions where priority to the right
applies, among other places.

**The sim today.**

- Car following (`idm.rs`) looks only at the vehicle ahead in the same
  lane. A driver in the right lane drives past a slower one on the left.
- MOBIL (mobil.rs:72-94) moves a driver right as readily as left, less
  the bias. So drivers do overtake on the right.
- (Step 11) Outside town this is the European rule of MOBIL. A driver
  follows the driver just ahead in the lane on their left as a leader,
  braking no harder than is comfortable, when that one goes slower than
  them but faster than `DENSE_TRAFFIC` (60 km/h)
  (`Traffic::to_pass_on_the_left` in `world.rs`). Below 60 km/h traffic
  is dense, and lanes run free (9.5, 16.2). Tests in
  `world_country_tests.rs`:
  `outside_town_a_driver_does_not_pass_a_slower_car_on_its_right_in_free_flow`,
  `outside_town_a_driver_may_pass_a_slower_queue_on_its_right_at_20_kmh`
  and `in_town_a_driver_may_pass_a_slower_car_on_its_right`.

**The gap.** In town (9.4 and 16.2) this is lawful. On a road outside a
built-up area in free-flowing traffic it is not.

**Proposed change.** Only with the "outside built-up area" flag of 2.8.
Use the European rule from MOBIL (Kesting, Treiber and Helbing, 2007):

- Above a set speed (about 60 km/h), a driver in a lane does not go
  faster than the leader in the lane to their left. Their acceleration is
  capped by the IDM acceleration behind that leader.
- Below that speed, traffic counts as dense (9.5 and 16.2), and lanes
  run free.

Test: `outside_town_a_driver_does_not_pass_a_slower_car_on_its_right_in_free_flow`,
and the same test in a queue at 20 km/h, where they may.

### 2.10 Lane changes, pre-selection arrows, and solid lines

**The law.**

- Art. 12.4 (confirmed): a lane change is a manoeuvre, and the driver
  gives way to the drivers in the other lane. A zipper merge (2.11) is
  not a manoeuvre.
- [Art. 13](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#4ptofkeiqv)
  (confirmed): signal in good time.
- [Art. 72.2 and 72.3](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#uubflmlajy)
  (confirmed): a solid line may never be crossed. A dashed line may be
  crossed to change lane, overtake, turn left or make a U-turn.
- [Art. 77.1](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#ccbtfct3ms)
  (confirmed): lane arrows are binding. "At the junction, drivers must
  follow the direction, or one of the directions, shown on the lane they
  are in."
- Joining a motorway: the joining driver always gives way, and the zipper
  does not apply
  ([mobilit.belgium.be FAQ](https://mobilit.belgium.be/fr/route/conduire/code-de-la-route-violations-et-sanctions/regles-de-circulation)).
  In the 1975 code this comes from the B1 sign on the slip road; the new
  code says it in its art. 11 §2.

**The sim today.**

- Routes follow the arrows (route.rs:21-22, lanes.rs:27-33). Drivers
  move to a lane that leads their way and stay in it for the last 150 m
  (`PLAN_AHEAD`, world.rs:148; world.rs:1983-1988).
- No lane changes near the ends of a lane (world.rs:1967-1975). This
  matches 77.1.
- A driver who reaches the end of a lane that does not lead their way
  waits at the line to move over (world.rs:1802-1803, 1839-1854). They
  give up after 20 s (`GIVE_UP`, world.rs:165). Only on a road with
  right of way do they follow the lane and go another way
  (world.rs:1804-1813).
- A lane change is safe if the new follower brakes no harder than
  `safe_braking` = 4 m/s² (mobil.rs:28, mobil.rs:73-79).
- Solid lines are painted only where lanes part or meet at a fork
  ([wasm/src/forks.rs:314](../wasm/src/forks.rs)). The sim does not read
  any marking.
- (Step 11) A driver from another road gives way to one on a motorway,
  whatever the sides they come from: the second rule of
  `junction::gives_way`, after the U-turn. This holds where a slip road
  joins at a fork, where the road authority puts no sign, and at a T
  with no sign. The road authority (`authority.rs`) also puts a yield
  sign on a slower road that meets a motorway at a T, as at any T onto a
  faster road. Tests: `a_road_that_joins_a_motorway_gives_way_to_it` in
  `junction.rs` and `a_road_that_joins_a_motorway_gets_a_yield_sign` in
  `authority.rs`.

**The gaps.**

- A driver waiting at the end of the wrong lane to cut across breaks
  77.1. The law has them follow their lane's arrow and find a new way.
  This is what the owner saw on screen: cars waiting in the wrong lane.
- A free lane change that makes the new follower brake at 4 m/s² does not
  give way under 12.4. That much braking is a near miss.
- Nothing stops a lane change across a solid line. In practice, though,
  the only solid lines are at forks, where changing is already blocked
  near the lane ends.

**Proposed changes.**

- (Small, high value) Wrong lane at the junction: once a driver is too
  near the end to move over, they always take a way their lane leads and
  find a new route from there. Today this happens only on a road with
  right of way. Extend `goes_round` (world.rs:1808-1813) to every road.
  Keep the wait only for a lane that leads nowhere at all (a dead end).
  Tests:
  - `a_driver_in_the_wrong_lane_follows_its_arrow_and_finds_a_new_way`;
  - `nobody_waits_at_the_line_in_a_lane_that_leads_somewhere`.
- (Small) Split the braking limit for lane changes. A free change needs
  the new follower to brake no more than about 1 m/s², so that it gives
  way. A change the driver must make, to reach their lane, may keep
  `safe_braking`, as now. Add a `give_way_braking` field to
  `MobilParams`. Test in mobil.rs:
  `a_free_lane_change_does_not_make_the_driver_behind_brake_more_than_gently`.
- (Small, after the first) Paint a solid line between lanes with
  different arrows over the last stretch before a junction, as Belgian
  roads do. Make the sim refuse lane changes across it. Work the length
  out from the lane, not from a stored value. Test:
  `no_lane_change_across_the_solid_line_before_a_junction`.

### 2.11 Zipper merge where a lane ends

**The law.**
[Art. 12bis](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#u9awbgqjkf)
(confirmed):

- When traffic is heavily slowed, drivers in a lane that ends may move
  into the next lane "only just before the narrowing".
- Drivers in the free lane let one in, in turn, just before the
  narrowing. If lanes end on both sides, they let in one from the right,
  then one from the left.

The rule needs no sign, holds on any road with two or more lanes one way,
and does not apply to joining a motorway (mobilit.belgium.be FAQ, above).
In free-flowing traffic the code says nothing special: moving over early
is a normal lane change that gives way (12.4). The date it came in
(1 March 2014, by press reports) is not confirmed in the code.

**The sim today.**

- A lane that does not go on leads nowhere (lanes.rs:8-11), so its
  drivers must move over (`Urge::Must`, world.rs:1983-1984).
- They do so as soon as there is a gap, anywhere along the lane. They do
  not wait for the end.
- Drivers in the next lane leave a gap for anyone within `LET_IN` = 100 m
  of the end (world.rs:162, `letting_in` at world.rs:2048-2081). Of two
  level with each other, the first to arrive lets the other in.
- Nothing makes them take turns one by one at the end.

**The gap.** In slow traffic, drivers merge early and the free lane slows
along 100 m. The law asks for both lanes to fill up to the end, then one
from each lane in turn at the narrowing. This shows on screen at every
lane drop in a jam.

**Proposed change.**

- In `way_over` / `lane_change`, treat a lane that ends (not a lane that
  turns the wrong way) on its own: `Urge::Stay` while the lane beside is
  slow (say below 30 km/h), until the driver is within a car length or
  two of the end. Then `Urge::Must`. In free flow, keep today's early
  merge.
- In `letting_in`, when traffic is slow, only the driver in the free lane
  level with the end of the lane leaves the gap. They do so only if the
  driver ahead of them in their lane did not just let someone in. Keep a
  one-step memory per lane end of who went last, worked out from the
  queue order, not stored per junction.
- Treat a zipper change as no manoeuvre (12.4): the driver let in has the
  right to the gap and does not need the 12.4 gentle-braking limit from
  2.10.
- Slip roads that join a motorway keep their give-way rule, when that
  road type exists.

**Tests.**

- `in_a_jam_drivers_in_a_lane_that_ends_drive_to_its_end_before_moving_over`.
- `at_a_lane_drop_in_a_jam_the_two_lanes_take_turns`: with both lanes
  queued, merges alternate lanes, and none happens more than about 10 m
  before the end.
- `in_free_flow_drivers_still_move_over_early`.
- A throughput check on the demo map: flow through a lane drop in a jam
  is no lower than today.

### 2.12 Do not enter a junction you cannot leave

**The law.**
[Art. 14.2](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#3mttvee6hj)
(confirmed): even on green, a driver may not enter a junction if traffic is
such that they would probably be stopped inside it, blocking cross
traffic. The same rule holds for level crossings (art. 20.4) and
pedestrian crossings (art. 40.5).

**The sim today.** This matches. The one exception, by law, is the left
turner who waits inside a junction with lights (2.5, step 10). A driver
does not enter until the lane they leave by has room (`room_to_leave`,
world.rs:2315-2398; used at world.rs:2184-2186). A driver too close to
stop goes on, and this is counted (`enters_without_room`,
world.rs:1824).

**The gap.** None.

**Change.** None. Name art. 14.2 in the comment at world.rs:2315.

### 2.13 Speed limits

**The law.**
[Art. 11](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#pcwb5s3qpd)
(confirmed, current regional versions):

| Region | Built-up area | Outside, default | Motorway and divided 2x2 |
|---|---|---|---|
| Flanders | 50 | 70 (90 only where signed) | 120 |
| Wallonia | 50 | 90 | 120 |
| Brussels | 30 | 70 | 120 |

- Zone 30 with signs F4a/F4b:
  [art. 22quater](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#ehc0piwand)
  (confirmed).
- Trucks over 3.5 t and buses: 90 on motorways.
- The dates of the regional changes (Flanders 70 in 2017, Brussels 30 in
  2021) are from press reports and not confirmed in the code.

**The sim today.** The limit comes from the road type
(catalogue.rs:431-447): Street 30, Avenue 50, Boulevard 70, one-ways
30/50/70, slip road 50, roundabout ring 30 (roundabout.rs:48). Drivers
want the limit, times their vehicle's factor (world.rs:1859-1863,
world.rs:1770-1772). The limit also sets priority (2.1).

(Step 11) Out of town: the country road has 90 km/h, the default outside
a built-up area in Wallonia, and the motorway 120 km/h. Trucks drive at
0.78 times the limit, about 94 km/h on a motorway, close to their limit
of 90.

**The gap.** The limits are all lawful in a built-up area: Street as a
zone 30, Avenue at the default 50, and Boulevard at 70 with a C43 sign.
The real gap is that the limit decides priority. Removing that is 2.1.

**Change.** None to the limits. When roads outside town come, use 70
(Flanders) or 90 (Wallonia) outside town and 120 on a motorway. A
"region" setting is not worth adding unless the owner wants Brussels-style
30 towns.

### 2.14 Note: pedestrians and cyclists

Not modelled. For later:

- [Art. 40.4.2](https://www.codedelaroute.be/fr/reglementation/1975120109~hra8v386pu#camovihlqs):
  drivers give way to pedestrians on a crossing or about to step onto it,
  where there are no lights.
- Art. 19.4 and 19.5: a turning driver gives way to cyclists going
  straight on and to pedestrians crossing the road they turn into.
- Art. 12.4bis: a driver crossing a footway or cycle track, as out of a
  drive, gives way to the people on it.

## 3. Plan

The order puts first what players see most and what changes least. Each
step is one branch, with its tests written first. Each test or comment
names its article.

1. **Wrong lane: follow the arrow and find a new way** (2.10, art. 77.1).
   Small, in `world.rs`. It fixes what the owner saw: cars standing in the
   wrong lane at the line.
2. **U-turns give way to everyone** (2.7, art. 12.4). Tiny, in
   `junction.rs`.
3. **Brake hard for red** (2.5, art. 61.1). Tiny, in `world.rs`.
4. **Free lane changes give way** (2.10, art. 12.4). Small, in `mobil.rs`
   and `world.rs`. Makes lane changes look calmer.
5. **Priority to the right holds after stopping** (2.1, art. 12.3.1). Use
   the order of stopping only to break a deadlock. Medium, in `world.rs`.
   Needs the deadlock test to stay green.
6. **Priority roads (B9)** (2.2). Medium: a `Segment` flag, its standing
   in `controls.rs`, save and undo, the road tool's mark (owner to choose
   between hand marking and auto marking), and the drawing of the
   diamond. Includes the old-save migration.
7. **Drop the speed and T-junction rules** (2.1, art. 12.3.1). Small in
   code, big on screen. Ship it only after step 6, so towns keep flowing.
   Re-tune and re-check the demo map and the browser check screenshots.
8. **Zipper merge in jams** (2.11, art. 12bis). Medium to large, in
   `world.rs`. Very visible at every lane drop in a jam.
9. **Solid lines before junctions** (2.10, art. 72.2). Small to medium:
   painting in `wasm`, a lane-change check in the sim. After step 1.
10. **Left turners wait inside the junction at lights** (2.5, art. 14.1
    and 61.1). Large: it changes the "nobody stops in a junction" rule.
    Write a short design note first.
11. **Later, with new road types**: the "outside built-up area" flag, a
    strong keep-right bias and no overtaking on the right in free flow
    (2.8, 2.9); motorways with 120, no U-turns, and slip roads that give
    way (2.7, 2.10, 2.13); rings with more lanes (2.4, new code art. 27).
    Done, but for the rings with more lanes: see 2.4 for why.

Nothing to change for stop and yield signs (2.3), opposing left turns
(2.6), the box junction rule (2.12) and the speed limits (2.13), apart
from naming the articles.

## 4. Open questions for the owner

- Priority roads: should the road tool mark them itself when a road
  crosses slower ones (recommended), or should the player always mark them
  by hand?
- Belgian towns have many T-junctions with priority to the right, and
  they slow the main road. Is that the look the owner wants, or should
  the road tool also put a B1 on the stem when it builds a T onto a
  faster road?
- Two opposing left turns: settled in step 10. They keep the current
  paths, which pass in front of each other (2.6).
