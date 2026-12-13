# What happens after the town gets moving?

Research and design proposal, 12 December 2026. The observations below
describe Roadwright at `efa3c3e`, before factories needed supplies.

**What changed since the research.** Food and copper factories and steel
mills now [use delivered materials](../README.md#keeping-factories-supplied)
in every town. Workers can now [take a bus](../README.md#running-buses)
to work and back. The planner uses ordered stops as in
[Transport Fever 2](https://wiki.transportfever2.com/gamemanual/linesvehicles.html)
and roadside placement as in
[Cities: Skylines II](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/public-cargo-transportation).
Roadwright fills in the return journey automatically.
Players can now [paint towns and districts](../README.md#towns-and-districts).
The [Transport Fever 2 town guide](https://www.wiki.transportfever2.com/gamemanual/towns.html)
inspired the focus on reachable destinations. Roadwright tracks job
assignments and actual shop visits across borders separately. The shortcut
scenario below is still an idea to playtest.

**Give players a reason to care who takes each road.** A bypass is
interesting when you can watch the lorries move onto it, see the street
outside someone's home grow quiet, and then discover that the morning
queue has moved to the far end of the bypass.

Start with one small town where this can happen. If it works, let players
choose which problems to take on in the towns they already love.

## Where there is room

I ran `cargo run --locked -p sim --example levels -- 12` and checked the
[level rules](../sim/src/progress.rs) and [missions](../sim/src/town/missions.rs).

- Levels 1–4 ask a different transport question each time. Can someone
  commute across blocks? Can half the workers arrive on time? Can the shops
  get supplies? Can the player fix the worst junction?
- At Level 5 the last road unlocks arrive, motorways and raised roads.
  The special questions end. Players still place buildings, get trips
  running and meet citywide flow and satisfaction targets. The same level
  gives the same batch across maps. The three [scenarios](scenarios.md)
  change the opening and rejoin normal progression after Level 1.
- Level 5 gives an iron mine and a steel mill. The first large shop, the
  only [building that accepts steel](../sim/src/catalogue.rs), comes at
  Level 6 under default tuning. A goal to sell steel at Level 5 would
  strand the player. Check the actual town before offering a project.

There is a second opening in [freight](../sim/src/town/logistics.rs).
Staffing, a willing customer, a route and loading time govern dispatch.
Deliveries count towards satisfaction, but a factory does not spend raw
materials to make a load.

I checked that with two temporary native simulations. Each had one 300 m
street at 10 m/s, five small homes, one factory and one shop. I settled
enough workers to fill the jobs and ran 240 simulated seconds from dawn.
The copper factory delivered three loads to a medium shop without a mine.
The food factory delivered three to a small shop without a farm or harbour.
Each factory was the town's only producer. This checks the rule in small
constructed towns. It tells us nothing about how often players encounter it.

## First playtest — The factory shortcut

> We need copper goods at the shops. The quickest way from the mine to the
> factory goes past our front doors. Can you keep the deliveries coming
> and give us our street back?

Start with a working town. Put a mine on one side of a river and a copper
factory and medium shops on the other. The short crossing leads straight
through a row of homes. There is room upstream for a bypass. Office
workers cross the approach to the bypass on their way to work.

**Let the player watch one loaded truck.** Click the letter to see the
street, the last actual ore trip, and the factory's remaining stock. Mark
the junction where the truck lost the most time. Click the shop to trace
its last delivery back to the factory.

Use the factory rule and try two extra goals in this scenario.

1. The factory can store two loads of ore. One arrival permits one load
   of copper goods. Consume the ore when the loaded van actually leaves.
   A blocked driveway must not waste it. The shop counts a delivery only
   when the van arrives.
2. Show yesterday's ore truck count beside the starting count. For the
   trial, halve the traffic past the homes while getting at least two
   loads of ore to the factory and two loads of finished goods to the
   shops in the same full day. That rules out coasting on yesterday's
   stock. Measure crossings past the homes so splitting a road does not
   erase the count. The homes must remain occupied and reachable both ways.
3. Show the effect on the office commute alongside the result. Name one
   worker whose trip changed. Keep unmeasured trips pending. Let players
   decide whether the result is worth keeping.

These are starting numbers. First run the untouched town for several days.
It should reliably deliver goods and miss the quiet-street goal. Give the
player a recorded baseline so they can build right away. An example result
might read “Ore trucks past the homes 1 of 4. Ore received 3. Shop
deliveries 2. Six office workers took longer. Show their junction.”

Possible solutions include building a longer, faster freight crossing,
or changing the approaches and one-way streets so trucks take an existing
outer route while residents can still get home. Include a slower outer
road in the starting layout to make that second solution possible. Widening
the shortcut should improve deliveries while keeping the street busy.

**The test of depth** is whether two players make different sensible
edits, see what each cost somebody else, and want to try a second design.
Compare an untouched run, widening alone, the bypass and the one-way
layout from the same save. Check the return journeys. Check that trucks
still have a reason to travel after the initial stock runs out. If waiting,
demolishing the customer or cutting off workers wins, revise the rules.

## How to turn one puzzle into a longer game

### Where does a town end?

For now, one saved map is one town. A supplier needs a route to a
customer. A future bus rider needs a way to a stop, a useful service
and a way home. Neither decision needs a municipal boundary.

If players build several settlements on one map, let them name a centre
and paint an optional district around it. Each building belongs to the
district containing the middle of its plot. Leave unpainted land
unassigned. Show trips within and between districts, including how many
workers cross the river each morning. Keep that information separate
from which roads and services people can use.

For example, two villages can share a mill and a bus route. Opening a
bridge should change commutes without merging their names. Removing
the bridge should show lost access without erasing either village.
Separate town governments would only be worth introducing if the player
has a reason to run separate budgets or make agreements between them.

### 1. Let the town make offers

From Level 5, show two proposals in the existing mission card when there
are suitable sites. Each names a place, the trips it would add, who
would benefit and what the player gets. Allow one active project, with
the option to pass or retry. Keep normal progression available.

- **A second shift at the works.** More jobs on an existing industrial
  site. The new shift overlaps the evening commute. Get people in while
  keeping the factory supplied.
- **A market by the river.** More shoppers at an existing commercial
  block at midday. Get the deliveries in before the crowd and clear the
  street before the evening rush.

Let the player keep the expansion after a successful trial. It becomes a
regular source of jobs or trade and changes which trips the next road
must carry. Show the choice on the map before acceptance. A player who
declines both can carry on building. This also lets a freight town and
an office town develop differently on the same seed.

[Against the Storm's event redesign](https://eremitegames.com/explorers-choice-update/)
ties each reward to a different way of solving a problem.
[Trafficity](https://store.steampowered.com/app/5185750/Trafficity/)
already uses batches of buildings and traffic targets. Choosing how a
town grows gives Roadwright a different reason to play another map.

### 2. Make a few missed loads matter

Copper factories have one possible input. Food factories can use
either fish or grain. A direct farm delivery to a
small shop already competes with the factory for grain. Give processing
a benefit, such as getting more shop deliveries out of the same grain.
Now a short rural route and a central processing hub can both make sense.

Keep the stock visible at the building. When a van is missing, show
whether the factory is waiting for ore, workers, a customer or a gap
on the road. Show actual deliveries separately from possible supplier
links. Keep ordinary income available during a shortage so the player
can afford a fix.

[Transport Fever 2](https://wiki.transportfever2.com/gamemanual/industriescargos.html)
shows both the input stock and the output of an industry. The useful
part for Roadwright is being able to follow a shortage back to one road.
There is no need to set prices or manage individual shipments.

### 3. Give streets a purpose

Let the player select a residential street and see how many drivers
started or ended nearby and how many used it as a shortcut. Offer a
local-access rule that permits deliveries and visits to that street.
Preview any buildings whose only legal way in or out would break.
Show the new shortcut drivers found the next day.

If every street gets marked local, the rule is too easy. Watch what
happens to travel times, access to shops and freight on the remaining
main roads before adding any arbitrary limit on signs.

[A/B Street's neighbourhood tool](https://a-b-street.github.io/docs/software/ltn/index.html)
maps shortcuts and the effect of closing them. Its
[comparison method](https://a-b-street.github.io/docs/tech/trafficsim/travel_demand.html)
holds trips fixed. Roadwright's residents change habits and jobs. Extend
the [existing comparison](../sim/src/town.rs#L1290) of repeat commuters
to show the streets that gained and lost traffic. Report new and missing
trips separately so a lost job never looks like a faster commute.

**A smaller experiment with the same idea.** Let players try a change
for one morning on a copy of their town. Follow the same three residents
on the original and the edited map. Offer to keep the edit or go back.
Then check the next few mornings to see whether people stick to their
usual routes. The current [route choice](../sim/src/town/memory.rs#L94)
uses live delays and switches for [savings over 2%](../sim/src/town.rs#L225).
Measure how often habits actually persist before designing a challenge
that depends on drivers being slow to change.

### 4. Give the same road two rush hours

Let players link two or three lights and choose the direction that gets
a run of greens. Try separate morning and evening plans. Draw where
the last group of cars actually met a red and show how long side streets
waited. A player can then make one direction faster at a visible cost.

Roadwright already gives [factories and offices different shifts](../sim/src/town/growth.rs#L350).
Its [matched signal test](signals.md) shows that the same longer green
can help or hurt depending on when the cars arrive. One game hour lasts
ten simulation seconds. Start with broad periods and finish each cycle
safely before changing plans. Test whether a whole rush lasts long enough
for coordination to matter before building a detailed timetable editor.

Later, let players host a match or market with a known arrival peak and
a much sharper departure peak. [Cities: Skylines](https://www.paradoxinteractive.com/games/cities-skylines/add-ons/cities-skylines-stadiums-european-club)
uses a stadium to bring traffic and ticket revenue together. Start with
residents visiting an existing destination. The old gate controls in
[the plan](../plan.md) are no longer in the browser game.

### 5. Try one bus before building a transit system

Pick a busy pair of destinations from real commutes. Let the player run a
direct shift shuttle from a housing block to a factory. Give it seats, a
departure time and a return trip. A worker who boards leaves their car at
home. A full or unreliable shuttle should make the next day's choice harder.

The interesting decision comes when a crowded bus is stuck behind cars.
Would giving it a lane get more people to work on time? Count people
arriving, riders left behind and delays to everyone else. A bus that runs
empty should be visible too.

[Traffic Architect](https://store.steampowered.com/app/5028050/)
connects bus lanes to actual travel demand. [Cities: Skylines II](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/traffic-ai)
describes the many costs that can affect a traveller's choice. Keep the
first trial small. A full network needs walking access, transfers,
capacity, return trips and a clear way to explain each choice.

## What to try next

1. Run a shift shuttle on a road that workers and delivery trucks share.
   Compare how many workers arrive on time and how many loads reach
   the shops with and without the bus. Check the trip home too.
2. Test the factory shortcut with a fixed layout and a letter. Let
   players compare the effects of a bypass and a bus on the same road.
3. Offer projects in ordinary towns if the trade-offs work. If trucks
   keep cutting through homes, try local access. If the same junction
   fails in opposite directions, try coordinated lights.

Keep the road editor immediate and undoable. Avoid surprise closures,
recurring bills and extra currencies in this experiment. The
[Trafficity review notes](trafficity-lessons.md) flag opaque scoring and
slow progress. Every new goal should point to a real trip the player can
watch and a result they can check after the edit.
